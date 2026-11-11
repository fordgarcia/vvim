# SPDX-License-Identifier: GPL-3.0-or-later
"""VVIM's kernel bridge: runs one Jupyter kernel with jupyter_client and speaks JSON
lines with VVIM's notebook on stdin/stdout, so VVIM needs no ZeroMQ.

argv: kernel name, working directory.
in:  {"op": "execute", "id": N, "code": "..."} | {"op": "interrupt"} | {"op": "restart"} | {"op": "shutdown"}
out: {"ev": "ready", "display": ...} | {"ev": "status", "state": ...} | {"ev": "count", "id", "count"}
     {"ev": "output", "id", "output": <nbformat output>} | {"ev": "clear", "id"} | {"ev": "done", "id", "ns"?}
     {"ev": "restarted"} | {"ev": "fatal", "message": ...}
"ns": the run's length by the kernel's own clock (execute_input to idle).
"""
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
                out(ev="restarted")
            elif op == "shutdown":
                stop()
    except queue.Empty:
        pass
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
