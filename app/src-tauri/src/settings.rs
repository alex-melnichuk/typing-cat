//! App settings, stored in settings.json in the config directory.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

pub const LANGUAGES: [&str; 5] = ["uk", "ru", "en", "pl", "de"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct CustomCoat {
    pub fur: String,
    pub patch: String,
    pub eye: String,
}

impl Default for CustomCoat {
    fn default() -> Self {
        Self { fur: "#8e6bb0".into(), patch: "#f4e9fa".into(), eye: "#8bd36b".into() }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Coat color id from cat-engine.js ("tuxedo", "orange", … or "custom").
    pub coat: String,
    pub custom: CustomCoat,
    /// Cat window scale (1.0 = 300×312 logical pixels).
    pub scale: f64,
    /// Opacity normally and while the cursor hovers over the cat (0…1).
    pub opacity: f64,
    pub hover_opacity: f64,
    /// Clicks pass through the cat (it ignores the mouse over itself).
    pub click_through: bool,
    /// "top" — above all windows, "desktop" — on the desktop only (below windows).
    pub layer: String,
    /// Hide the cat while a fullscreen app is active.
    pub avoid_fullscreen: bool,
    pub autostart: bool,
    pub language: String,
    pub visible: bool,
    /// Outline around the cat, keyboard and mouse.
    pub outline: bool,
    pub outline_color: String,
    pub outline_width: f64,
    /// Headphones while music plays; swaying when it is loud (see music.rs).
    pub music: bool,
    /// "global" — any sound (sways from 50 % loudness); "apps" — only `music_apps`, at any volume.
    pub music_mode: String,
    /// Apps to react to in the "apps" mode (process names in lower case, see music.rs).
    pub music_apps: Vec<String>,
    /// Headphone model id from ui/phones-data.js.
    pub phones: String,
    /// Window position (physical pixels); None — place in the bottom-right corner.
    pub x: Option<i32>,
    pub y: Option<i32>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            coat: "tuxedo".into(),
            custom: CustomCoat::default(),
            scale: 1.0,
            opacity: 1.0,
            hover_opacity: 0.6,
            click_through: false,
            layer: "top".into(),
            avoid_fullscreen: true,
            autostart: false,
            language: system_language(),
            visible: true,
            outline: false,
            outline_color: "#22231f".into(),
            outline_width: 1.5,
            music: true,
            music_mode: "global".into(),
            music_apps: vec![],
            phones: "studio".into(),
            x: None,
            y: None,
        }
    }
}

/// The system language if it is supported; English otherwise.
pub fn system_language() -> String {
    let loc = sys_locale::get_locale().unwrap_or_default().to_lowercase();
    let code = loc.split(|c| c == '-' || c == '_').next().unwrap_or("");
    if LANGUAGES.contains(&code) { code.into() } else { "en".into() }
}

impl Settings {
    /// Clamps values to their allowed ranges.
    pub fn normalized(mut self) -> Self {
        let fix = |v: f64, lo: f64, hi: f64, d: f64| if v.is_finite() { v.clamp(lo, hi) } else { d };
        self.scale = fix(self.scale, 0.2, 3.0, 1.0);
        self.opacity = fix(self.opacity, 0.1, 1.0, 1.0);
        self.hover_opacity = fix(self.hover_opacity, 0.05, 1.0, 0.6);
        self.outline_width = fix(self.outline_width, 0.5, 4.0, 1.5);
        if self.music_mode != "apps" {
            self.music_mode = "global".into();
        }
        if self.layer != "desktop" {
            self.layer = "top".into();
        }
        if !LANGUAGES.contains(&self.language.as_str()) {
            self.language = "en".into();
        }
        self
    }

    fn path(app: &AppHandle) -> Option<PathBuf> {
        if let Some(dir) = std::env::var_os("MURCHYK_CONFIG_DIR") {
            return Some(PathBuf::from(dir).join("settings.json"));
        }
        app.path().app_config_dir().ok().map(|d| d.join("settings.json"))
    }

    /// Loads settings; the second element tells whether this is the first run.
    pub fn load(app: &AppHandle) -> (Self, bool) {
        let Some(path) = Self::path(app) else { return (Self::default(), true) };
        match std::fs::read_to_string(&path) {
            Ok(text) => (serde_json::from_str::<Settings>(&text).unwrap_or_default().normalized(), false),
            Err(_) => (Self::default(), true),
        }
    }

    pub fn save(&self, app: &AppHandle) {
        let Some(path) = Self::path(app) else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
    }
}

/// Applies a partial update (a JSON object) on top of the settings.
pub fn merge(base: &mut serde_json::Value, patch: serde_json::Value) {
    match (base, patch) {
        (serde_json::Value::Object(b), serde_json::Value::Object(p)) => {
            for (k, v) in p {
                merge(b.entry(k).or_insert(serde_json::Value::Null), v);
            }
        }
        (b, p) => *b = p,
    }
}
