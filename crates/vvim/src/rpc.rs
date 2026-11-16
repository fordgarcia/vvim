// SPDX-License-Identifier: GPL-3.0-or-later
//! msgpack-rpc with the embedded Neovim: requests out through its stdin, everything
//! Neovim sends read on a thread and handed to the GTK main loop in order.

use gtk4::glib;
use rmpv::Value;
use std::collections::HashMap;
use std::io::{BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

pub enum Incoming {
    Notification(String, Vec<Value>),
    Response(u64, Result<Value, Value>),
    /// Neovim's stdout closed: it quit.
    Exit,
}

pub type Reply = Box<dyn FnOnce(Result<Value, Value>)>;

pub struct Rpc {
    child: Child,
    stdin: ChildStdin,
    next: u64,
    pub pending: HashMap<u64, Reply>,
}

impl Rpc {
    /// Starts `nvim --embed args…` with config `NVIM_APPNAME=appname`; `deliver` runs on
    /// the main loop for each message.
    pub fn spawn(nvim: &std::path::Path, args: &[String], appname: &str, deliver: fn(Incoming)) -> std::io::Result<Rpc> {
        let mut child = Command::new(nvim).arg("--embed").args(args).env("NVIM_APPNAME", appname).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let stdin = child.stdin.take().expect("piped stdin");
        let stdout = child.stdout.take().expect("piped stdout");
        let (tx, rx) = mpsc::channel::<Incoming>();
        let rx = Arc::new(Mutex::new(rx));
        let scheduled = Arc::new(AtomicBool::new(false));
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let wake = |rx: &Arc<Mutex<mpsc::Receiver<Incoming>>>, scheduled: &Arc<AtomicBool>| {
                // One idle callback drains everything queued so far.
                if !scheduled.swap(true, Ordering::AcqRel) {
                    let (rx, scheduled) = (rx.clone(), scheduled.clone());
                    glib::idle_add_once(move || {
                        scheduled.store(false, Ordering::Release);
                        let messages: Vec<Incoming> = rx.lock().map(|rx| rx.try_iter().collect()).unwrap_or_default();
                        drain(messages, deliver);
                    });
                }
            };
            while let Ok(msg) = rmpv::decode::read_value(&mut reader) {
                if let Some(incoming) = parse(msg) {
                    if tx.send(incoming).is_err() {
                        return;
                    }
                    wake(&rx, &scheduled);
                }
            }
            let _ = tx.send(Incoming::Exit);
            wake(&rx, &scheduled);
        });
        Ok(Rpc { child, stdin, next: 0, pending: HashMap::new() })
    }

    fn write(&mut self, msg: &Value) {
        let mut buf = Vec::new();
        rmpv::encode::write_value(&mut buf, msg).expect("encoding to a Vec cannot fail");
        if let Err(e) = self.stdin.write_all(&buf).and_then(|_| self.stdin.flush()) {
            eprintln!("vvim: nvim stdin: {e}");
        }
    }

    pub fn request(&mut self, method: &str, params: Vec<Value>, reply: Option<Reply>) {
        self.next += 1;
        if let Some(reply) = reply {
            self.pending.insert(self.next, reply);
        }
        self.write(&Value::Array(vec![0.into(), self.next.into(), method.into(), Value::Array(params)]));
    }

    pub fn call(&mut self, method: &str, params: Vec<Value>) {
        self.request(method, params, None);
    }

    pub fn command(&mut self, cmd: &str) {
        self.call("nvim_command", vec![cmd.into()]);
    }
}

impl Rpc {
    pub fn running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for Rpc {
    /// Neovim closes its output before it deletes swap files: let it finish, then make sure.
    fn drop(&mut self) {
        for _ in 0..200 {
            if !self.running() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn drain(messages: Vec<Incoming>, deliver: fn(Incoming)) {
    for m in messages {
        deliver(m);
    }
}

fn parse(msg: Value) -> Option<Incoming> {
    let Value::Array(mut m) = msg else { return None };
    match m.first().and_then(Value::as_u64)? {
        1 if m.len() == 4 => {
            let result = m.pop()?;
            let error = m.pop()?;
            let id = m[1].as_u64()?;
            Some(Incoming::Response(id, if error.is_nil() { Ok(result) } else { Err(error) }))
        }
        2 if m.len() == 3 => {
            let params = match m.pop()? {
                Value::Array(p) => p,
                other => vec![other],
            };
            Some(Incoming::Notification(m[1].as_str()?.to_string(), params))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responses_and_notifications_parse() {
        let ok = Value::Array(vec![1.into(), 7.into(), Value::Nil, "x".into()]);
        assert!(matches!(parse(ok), Some(Incoming::Response(7, Ok(v))) if v.as_str() == Some("x")));
        let err = Value::Array(vec![1.into(), 8.into(), "boom".into(), Value::Nil]);
        assert!(matches!(parse(err), Some(Incoming::Response(8, Err(_)))));
        let note = Value::Array(vec![2.into(), "redraw".into(), Value::Array(vec![1.into()])]);
        assert!(matches!(parse(note), Some(Incoming::Notification(name, p)) if name == "redraw" && p.len() == 1));
        assert!(parse(Value::from(3)).is_none());
    }
}
