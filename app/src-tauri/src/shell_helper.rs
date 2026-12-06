//! Linux / GNOME: exact cursor position and fullscreen state via a GNOME Shell extension
//! (gnome-extension/). Under Wayland only the shell knows where the cursor is over other apps' windows.

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};
use zbus::blocking::Connection;

pub const UUID: &str = "murchyk-pointer@murchyk.ua";
const NAME: &str = "ua.murchyk.Pointer";
const PATH: &str = "/ua/murchyk/Pointer";
const METADATA: &str = include_str!("../gnome-extension/metadata.json");
const EXTENSION_JS: &str = include_str!("../gnome-extension/extension.js");

pub fn is_gnome() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").map_or(false, |d| d.to_uppercase().contains("GNOME"))
}

/// D-Bus client for the extension; if it isn't available, retries at most once every 5 s.
pub struct Helper {
    conn: Option<Connection>,
    retry_at: Instant,
}

impl Helper {
    pub fn new() -> Self {
        Self { conn: None, retry_at: Instant::now() }
    }

    fn call<T: serde::de::DeserializeOwned + zbus::zvariant::Type>(&mut self, method: &str) -> Option<T> {
        if !is_gnome() {
            return None;
        }
        if self.conn.is_none() {
            if Instant::now() < self.retry_at {
                return None;
            }
            self.conn = Connection::session().ok();
        }
        let res = self
            .conn
            .as_ref()?
            .call_method(Some(NAME), PATH, Some(NAME), method, &())
            .ok()
            .and_then(|m| m.body().deserialize::<T>().ok());
        if res.is_none() {
            self.retry_at = Instant::now() + Duration::from_secs(5);
            self.conn = None;
        }
        res
    }

    /// Cursor position in GNOME logical coordinates.
    pub fn pointer(&mut self) -> Option<(f64, f64)> {
        self.call::<(i32, i32)>("Get").map(|(x, y)| (x as f64, y as f64))
    }

    pub fn fullscreen(&mut self) -> Option<bool> {
        self.call::<bool>("Fullscreen")
    }
}

fn ext_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("gnome-shell/extensions").join(UUID))
}

/// "unsupported" (not GNOME), "missing", "installed" (needs re-login), "active".
pub fn status() -> &'static str {
    if !is_gnome() {
        return "unsupported";
    }
    if Helper::new().pointer().is_some() {
        return "active";
    }
    if ext_dir().map_or(false, |d| d.join("extension.js").exists()) {
        "installed"
    } else {
        "missing"
    }
}

/// Copies the extension into the user's directory and enables it (takes effect after re-login).
pub fn install() -> Result<(), String> {
    let dir = ext_dir().ok_or("no HOME")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("metadata.json"), METADATA).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("extension.js"), EXTENSION_JS).map_err(|e| e.to_string())?;

    // add to enabled-extensions directly (`gnome-extensions enable` doesn't see a new extension until re-login)
    let out = Command::new("gsettings").args(["get", "org.gnome.shell", "enabled-extensions"]).output().map_err(|e| e.to_string())?;
    let cur = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !cur.contains(UUID) {
        let list = match cur.trim_start_matches("@as").trim() {
            "[]" | "" => format!("['{UUID}']"),
            l => format!("{}, '{UUID}']", l.trim_end_matches(']')),
        };
        let ok = Command::new("gsettings").args(["set", "org.gnome.shell", "enabled-extensions", &list]).status().map_err(|e| e.to_string())?;
        if !ok.success() {
            return Err("gsettings".into());
        }
    }
    let _ = Command::new("gnome-extensions").args(["enable", UUID]).status();
    Ok(())
}

#[cfg(test)]
mod live {
    /// Test against a temporary stand-in for the extension: cargo test helper_ -- --ignored --nocapture
    #[test]
    #[ignore]
    fn helper_reads_mock() {
        let mut h = super::Helper::new();
        println!("pointer={:?} fullscreen={:?} status={}", h.pointer(), h.fullscreen(), super::status());
    }
}
