//! The cat process: spawning it, talking to it, and restarting it if it crashes.
//! The cat is drawn by a separate process (`murchyk --cat-renderer`, see the `cat` module), with no WebView.
//! Commands are sent as JSON lines over its stdin; replies come back over its stdout.

use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::AppHandle;

static STDIN: Mutex<Option<ChildStdin>> = Mutex::new(None);
static CHILD: Mutex<Option<Child>> = Mutex::new(None);
/// Set when the app is quitting — don't restart the cat.
pub static QUITTING: AtomicBool = AtomicBool::new(false);

/// The cat window: position (physical pixels), size, and display scale factor.
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub k: f64,
}
pub static RECT: Mutex<Option<Rect>> = Mutex::new(None);

pub fn rect() -> Option<Rect> {
    *RECT.lock().unwrap()
}

/// Sends a command to the cat. If the process isn't ready yet the command is dropped — it
/// receives the full state once it starts anyway.
pub fn send(v: &Value) {
    if let Some(s) = STDIN.lock().unwrap().as_mut() {
        let _ = writeln!(s, "{v}").and_then(|_| s.flush());
    }
}

/// Spawns the cat process. `on_msg` is called for every message from it (on a background
/// thread); if the process exits, it is restarted after one second.
pub fn spawn(app: AppHandle, on_msg: fn(&AppHandle, Value)) {
    std::thread::spawn(move || {
        let mut fails = 0u32;
        while !QUITTING.load(Ordering::Relaxed) {
            let started = Instant::now();
            let Ok(exe) = std::env::current_exe() else { return };
            let child = Command::new(exe)
                .arg("--cat-renderer")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn();
            let mut child = match child {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("murchyk: failed to start the cat process: {e}");
                    return;
                }
            };
            let out = child.stdout.take().unwrap();
            *STDIN.lock().unwrap() = child.stdin.take();
            *CHILD.lock().unwrap() = Some(child);
            for line in BufReader::new(out).lines() {
                let Ok(line) = line else { break };
                if let Ok(v) = serde_json::from_str::<Value>(&line) {
                    on_msg(&app, v);
                }
            }
            *STDIN.lock().unwrap() = None;
            *RECT.lock().unwrap() = None;
            if let Some(mut c) = CHILD.lock().unwrap().take() {
                let _ = c.wait();
            }
            if QUITTING.load(Ordering::Relaxed) {
                return;
            }
            // it keeps crashing right after start — don't retry forever
            fails = if started.elapsed() < Duration::from_secs(5) { fails + 1 } else { 0 };
            if fails >= 5 {
                eprintln!("murchyk: the cat process keeps failing to start, giving up");
                return;
            }
            eprintln!("murchyk: the cat process exited, restarting");
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

/// Shuts down the cat process (on app exit).
pub fn stop() {
    QUITTING.store(true, Ordering::Relaxed);
    *STDIN.lock().unwrap() = None; // the cat sees EOF on stdin and exits on its own
    if let Some(mut c) = CHILD.lock().unwrap().take() {
        for _ in 0..20 {
            if matches!(c.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let _ = c.kill();
    }
}
