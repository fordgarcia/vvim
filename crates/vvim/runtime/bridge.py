# SPDX-License-Identifier: GPL-3.0-or-later
"""VVIM's kernel bridge: runs one Jupyter kernel with jupyter_client and speaks JSON
lines with VVIM's notebook on stdin/stdout, so VVIM needs no ZeroMQ.

argv: kernel name, working directory.
in:  {"op": "execute", "id": N, "code": "..."} | {"op": "interrupt"} | {"op": "restart"} | {"op": "shutdown"}
     {"op": "complete", "id": N, "code": "...", "pos": chars} | {"op": "variables", "id": N}
out: {"ev": "ready", "display": ...} | {"ev": "status", "state": ...} | {"ev": "count", "id", "count"}
     {"ev": "output", "id", "output": <nbformat output>} | {"ev": "clear", "id"} | {"ev": "done", "id", "ns"?}
     {"ev": "restarted"} | {"ev": "fatal", "message": ...}
     {"ev": "complete", "id", "items": [[text, type]], "start", "end"} | {"ev": "variables", "id", "rows": [[name, type, size, value]]}
"ns": the run's length by the kernel's own clock (execute_input to idle).
"""
import ast
import json
import os
import queue
import signal
import sys
import threading


def out(**message):
    sys.stdout.write(json.dumps(message) + "\n")
    sys.stdout.flush()


try:
    from jupyter_client import KernelManager
except ImportError as e:
    out(ev="fatal", message=f"jupyter_client is not installed for {sys.executable} ({e}); pip install jupyter_client ipykernel")
    sys.exit(1)

kernel_name = sys.argv[1] if len(sys.argv) > 1 else "python3"
cwd = sys.argv[2] if len(sys.argv) > 2 else None
try:
    km = KernelManager(kernel_name=kernel_name)
    km.start_kernel(cwd=cwd)
    kc = km.client()
    kc.start_channels()
    kc.wait_for_ready(timeout=60)
except Exception as e:
    out(ev="fatal", message=f"cannot start the {kernel_name} kernel: {e}")
    sys.exit(1)


def stop(*_):
    # VVIM closed the notebook (or quit): take the kernel with us. os._exit: a normal
    # exit waits on the channels' ZeroMQ sockets and never ends.
    try:
        kc.stop_channels()
        km.shutdown_kernel(now=True)
    finally:
        os._exit(0)


signal.signal(signal.SIGTERM, stop)
spec = km.kernel_spec
out(ev="ready", display=getattr(spec, "display_name", kernel_name))

commands = queue.Queue()


def read_commands():
    for line in sys.stdin:
        try:
            commands.put(json.loads(line))
        except ValueError:
            pass
    commands.put({"op": "shutdown"})


threading.Thread(target=read_commands, daemon=True).start()
pending = {}
began = {}  # msg_id -> the kernel's execute_input date
replies = {}  # shell msg_id -> (what was asked, its id)

# Defined in the kernel with a "_" name (hidden from the list), run silently, no history.
VARIABLES = """
def _vvim_variables():
    import json, reprlib
    short = reprlib.Repr()
    short.maxstring = short.maxother = 160
    rows = []
    for name, value in list(globals().items()):
        kind = type(value).__name__
        if name.startswith("_") or name in ("In", "Out", "get_ipython", "exit", "quit", "open") or kind in ("module", "function", "builtin_function_or_method", "type", "method"):
            continue
        try:
            shape = getattr(value, "shape", None)
            size = "×".join(map(str, shape)) if isinstance(shape, tuple) else str(len(value)) if hasattr(value, "__len__") and not isinstance(value, (str, bytes)) else ""
        except Exception:
            size = ""
        try:
            text = " ".join(short.repr(value).split())
        except Exception as e:
            text = f"<{type(e).__name__}>"
        rows.append([name, kind, size, text])
    return json.dumps(rows)
"""


# Debugging cells: debugpy listens in the kernel (once), and each cell's code goes to the
# file ipykernel compiles it as, so breakpoints set on that file hit when the cell runs
# (JupyterLab's dumpCell does the same).
DEBUG = """
def _vvim_debug(codes):
    import builtins, json, os, debugpy
    from ipykernel.compiler import get_file_name
    port = getattr(builtins, "_vvim_debug_port", None)
    if port is None:
        # Not following subprocesses: each `!` line would wait on the debugger.
        debugpy.configure(subProcess=False)
        port = debugpy.listen(("127.0.0.1", 0))[1]
        builtins._vvim_debug_port = port
    paths = []
    for code in codes:
        path = get_file_name(code)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(code)
        paths.append(path)
    return json.dumps([port, paths])
"""


def answer(what, ask, content):
    if what == "debug":
        found = content.get("user_expressions", {}).get("v", {})
        try:
            port, paths = json.loads(ast.literal_eval(found["data"]["text/plain"]))
            out(ev="debug", id=ask, port=port, paths=paths)
        except (KeyError, ValueError, SyntaxError):
            out(ev="debug", id=ask, error=f"{found.get('ename', 'error')}: {found.get('evalue', 'the kernel gave no answer')}")
        return
    if what == "complete":
        found = content.get("metadata", {}).get("_jupyter_types_experimental") or [{"text": m} for m in content.get("matches", [])]
        out(ev="complete", id=ask, items=[[m.get("text", ""), m.get("type", "")] for m in found], start=content.get("cursor_start", 0), end=content.get("cursor_end", 0))
    elif what == "variables":
        found = content.get("user_expressions", {}).get("v", {})
        try:
            rows = json.loads(ast.literal_eval(found["data"]["text/plain"]))
        except (KeyError, ValueError, SyntaxError):
            rows = []
        out(ev="variables", id=ask, rows=rows)


def output(kind, content):
    if kind == "stream":
        return {"output_type": "stream", "name": content["name"], "text": content["text"]}
    if kind == "error":
        return {"output_type": "error", "ename": content["ename"], "evalue": content["evalue"], "traceback": content["traceback"]}
    result = {"output_type": kind, "data": content.get("data", {}), "metadata": content.get("metadata", {})}
    if kind == "execute_result":
        result["execution_count"] = content.get("execution_count")
    return result


while True:
    try:
        while True:
            command = commands.get_nowait()
            op = command.get("op")
            if op == "execute":
                pending[kc.execute(command["code"], store_history=True)] = command["id"]
            elif op == "interrupt":
                km.interrupt_kernel()
            elif op == "restart":
                km.restart_kernel()
                pending.clear()
                began.clear()
                replies.clear()
                out(ev="restarted")
            elif op == "complete":
                replies[kc.complete(command["code"], command["pos"])] = ("complete", command["id"])
            elif op == "variables":
                replies[kc.execute(VARIABLES, silent=True, store_history=False, user_expressions={"v": "_vvim_variables()"})] = ("variables", command["id"])
            elif op == "debug":
                replies[kc.execute(DEBUG, silent=True, store_history=False, user_expressions={"v": "_vvim_debug(%r)" % (command["codes"],)})] = ("debug", command["id"])
            elif op == "shutdown":
                stop()
    except queue.Empty:
        pass
    # Replies on the shell channel: only the ones asked for here (completion, variables).
    while True:
        try:
            reply = kc.get_shell_msg(timeout=0)
        except queue.Empty:
            break
        asked = replies.pop(reply["parent_header"].get("msg_id"), None)
        if asked:
            answer(asked[0], asked[1], reply["content"])
    try:
        message = kc.get_iopub_msg(timeout=0.05)
    except queue.Empty:
        if not km.is_alive():
            out(ev="fatal", message="the kernel died")
            sys.exit(1)
        continue
    kind, content = message["msg_type"], message["content"]
    cell = pending.get(message["parent_header"].get("msg_id"))
    if kind == "status":
        out(ev="status", state=content["execution_state"])
        if content["execution_state"] == "idle" and cell is not None:
            msg_id = message["parent_header"]["msg_id"]
            pending.pop(msg_id, None)
            try:
                d = message["header"]["date"] - began.pop(msg_id)
                out(ev="done", id=cell, ns=max(0, ((d.days * 86400 + d.seconds) * 10**6 + d.microseconds) * 1000))
            except (KeyError, TypeError):
                out(ev="done", id=cell)
    elif cell is None:
        continue
    elif kind == "execute_input":
        began[message["parent_header"]["msg_id"]] = message["header"].get("date")
        out(ev="count", id=cell, count=content.get("execution_count"))
    elif kind in ("stream", "display_data", "execute_result", "error"):
        out(ev="output", id=cell, output=output(kind, content))
    elif kind == "clear_output":
        out(ev="clear", id=cell)
