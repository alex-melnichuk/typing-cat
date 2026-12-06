//! Murchyk — a desktop cat that types along with you.
//!
//! This crate is the main (tray) process: it owns the settings, tray menu, settings window,
//! global input and fullscreen detection, and drives the cat renderer child process.

pub mod cat;
mod catproc;
mod fullscreen;
mod i18n;
mod input;
#[cfg(target_os = "linux")]
mod layout;
mod music;
#[cfg(target_os = "linux")]
mod shell_helper;
mod settings;

use serde_json::json;
use settings::Settings;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, Wry};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/// Cat window size at scale 1.0 (logical pixels).
const BASE_W: f64 = 300.0;
const BASE_H: f64 = 312.0;

struct AppState {
    settings: Mutex<Settings>,
    /// the cat is hidden because a fullscreen app is active
    hidden_by_fullscreen: AtomicBool,
    /// the position changed and needs to be saved
    dirty: AtomicBool,
    /// the cat is currently shown
    shown: AtomicBool,
}

fn current(app: &AppHandle) -> Settings {
    app.state::<AppState>().settings.lock().unwrap().clone()
}

/* ---------- Window commands ---------- */

#[tauri::command]
fn get_settings(app: AppHandle) -> Settings {
    current(&app)
}

#[tauri::command]
fn set_settings(app: AppHandle, patch: serde_json::Value) -> Result<Settings, String> {
    update(&app, patch)
}

#[tauri::command]
fn open_settings(app: AppHandle) {
    show_settings(&app);
}

#[tauri::command]
fn reset_position(app: AppHandle) {
    if let Some((x, y)) = place_default(&app) {
        set_position(&app, x, y);
    }
}

/// An action for the cat triggered from the settings window: "sleep", "lick", etc.
#[tauri::command]
fn cat_action(action: String) {
    catproc::send(&json!({ "t": "action", "name": action }));
}

/// Apps that play sound (for the "react to these apps" list in the settings).
#[tauri::command]
async fn audio_apps() -> serde_json::Value {
    let apps = tauri::async_runtime::spawn_blocking(music::audio_apps).await.unwrap_or_default();
    json!({ "supported": music::apps_supported(), "apps": apps })
}

/// Diagnostics (only with MURCHYK_DEBUG): prints messages from the cat window to the console.
#[tauri::command]
fn debug_log(msg: String) {
    if std::env::var_os("MURCHYK_DEBUG").is_some() {
        eprintln!("cat: {msg}");
    }
}

#[tauri::command]
fn input_backend() -> &'static str {
    input::backend()
}

/// Linux: adds the user to the `input` group (asks for a password) so the cat can see the keyboard
/// and mouse in every app, including under Wayland. Takes effect after logging in again.
#[tauri::command]
#[allow(unused_variables)]
fn grant_input_access(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        if !user_in_input_group() {
            let user = std::env::var("USER").map_err(|e| e.to_string())?;
            let status = std::process::Command::new("pkexec")
                .args(["gpasswd", "-a", &user, "input"])
                .status()
                .map_err(|e| e.to_string())?;
            if !status.success() {
                return Err(format!("pkexec: {status}"));
            }
        }
        restart_with_input_group(&app);
        return Ok(());
    }
    #[allow(unreachable_code)]
    Err("unsupported".into())
}

/// State of the GNOME extension that provides the exact cursor position and fullscreen state: "unsupported" | "missing" | "installed" | "active".
#[tauri::command]
fn shell_helper_status() -> &'static str {
    #[cfg(target_os = "linux")]
    return shell_helper::status();
    #[allow(unreachable_code)]
    "unsupported"
}

#[tauri::command]
fn install_shell_helper() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    return shell_helper::install();
    #[allow(unreachable_code)]
    Err("unsupported".into())
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    quit(&app);
}

/* ---------- Applying settings ---------- */

fn update(app: &AppHandle, patch: serde_json::Value) -> Result<Settings, String> {
    let state = app.state::<AppState>();
    let (old, new) = {
        let mut s = state.settings.lock().unwrap();
        let old = s.clone();
        let mut v = serde_json::to_value(&*s).map_err(|e| e.to_string())?;
        settings::merge(&mut v, patch);
        *s = serde_json::from_value::<Settings>(v).map_err(|e| e.to_string())?.normalized();
        (old, s.clone())
    };
    apply(app, Some(&old), &new);
    new.save(app);
    let _ = app.emit("settings", &new);
    catproc::send(&json!({ "t": "settings", "s": &new }));
    Ok(new)
}

fn apply(app: &AppHandle, old: Option<&Settings>, s: &Settings) {
    let changed = |f: &dyn Fn(&Settings) -> bool| old.map_or(true, |o| f(o) != f(s));
    let differs = |a: f64, b: f64| (a - b).abs() > 1e-6;

    // Scale: the cat grows/shrinks in place (keeping its bottom center fixed). The cat process resizes
    // its own window when it receives the new settings; here we only compute the new position.
    if let Some(o) = old.filter(|o| differs(o.scale, s.scale)) {
        let k = catproc::rect().map(|r| r.k).or_else(|| app.primary_monitor().ok().flatten().map(|m| m.scale_factor())).unwrap_or(1.0);
        if let (Some(x), Some(y)) = (o.x, o.y) {
            let dw = (BASE_W * (o.scale - s.scale) * k).round() as i32;
            let dh = (BASE_H * (o.scale - s.scale) * k).round() as i32;
            set_position(app, x + dw / 2, y + dh);
        }
    }
    if changed(&|x| x.autostart) {
        let al = app.autolaunch();
        if al.is_enabled().unwrap_or(false) != s.autostart {
            let _ = if s.autostart { al.enable() } else { al.disable() };
        }
    }
    update_visibility(app, s);
    refresh_tray(app, s);
}

/// Moves the cat to (x, y) (physical pixels) and remembers the position.
fn set_position(app: &AppHandle, x: i32, y: i32) {
    catproc::send(&json!({ "t": "pos", "x": x, "y": y }));
    let state = app.state::<AppState>();
    let mut cur = state.settings.lock().unwrap();
    (cur.x, cur.y) = (Some(x), Some(y));
    state.dirty.store(true, Ordering::Relaxed);
}

fn update_visibility(app: &AppHandle, s: &Settings) {
    let state = app.state::<AppState>();
    let hide = !s.visible || state.hidden_by_fullscreen.load(Ordering::Relaxed);
    let was = state.shown.swap(!hide, Ordering::Relaxed);
    if !hide && !was {
        // restore the saved position (the window manager may have moved the hidden window)
        if let (Some(x), Some(y)) = (s.x, s.y) {
            catproc::send(&json!({ "t": "pos", "x": x, "y": y }));
        }
    }
    // a hidden cat window is not drawn at all
    catproc::send(&json!({ "t": "visible", "on": !hide }));
}

/// The full state sent to a freshly started cat process.
fn send_full_state(app: &AppHandle) {
    let s = current(app);
    catproc::send(&json!({ "t": "backend", "name": input::backend() }));
    catproc::send(&json!({ "t": "settings", "s": &s }));
    if let (Some(x), Some(y)) = (s.x, s.y) {
        catproc::send(&json!({ "t": "pos", "x": x, "y": y }));
    }
    let state = app.state::<AppState>();
    let hide = !s.visible || state.hidden_by_fullscreen.load(Ordering::Relaxed);
    state.shown.store(!hide, Ordering::Relaxed);
    catproc::send(&json!({ "t": "visible", "on": !hide }));
    let (on, level) = *music::LAST.lock().unwrap();
    catproc::send(&json!({ "t": "music", "on": on, "level": level }));
}

/// Handles a message from the cat process (called on a background thread).
fn on_cat_msg(app: &AppHandle, m: serde_json::Value) {
    match m["t"].as_str().unwrap_or("") {
        "ready" => send_full_state(app),
        "rect" => {
            let r = catproc::Rect {
                x: m["x"].as_i64().unwrap_or(0) as i32,
                y: m["y"].as_i64().unwrap_or(0) as i32,
                w: m["w"].as_u64().unwrap_or(0) as u32,
                h: m["h"].as_u64().unwrap_or(0) as u32,
                k: m["k"].as_f64().unwrap_or(1.0),
            };
            *catproc::RECT.lock().unwrap() = Some(r);
            remember_position(app, r.x, r.y);
        }
        "openSettings" => {
            let a = app.clone();
            let _ = app.run_on_main_thread(move || show_settings(&a));
        }
        "scale" => {
            let (a, v) = (app.clone(), m["v"].as_f64().unwrap_or(1.0));
            let _ = app.run_on_main_thread(move || { let _ = update(&a, json!({ "scale": v })); });
        }
        "hide" => {
            let a = app.clone();
            let _ = app.run_on_main_thread(move || { let _ = update(&a, json!({ "visible": false })); });
        }
        _ => {}
    }
}

/// Whether the cat window at (x, y) is mostly on some monitor (and not stuck at the 0,0 corner).
fn on_screen(app: &AppHandle, x: i32, y: i32, s: &Settings) -> bool {
    if (x, y) == (0, 0) {
        return false;
    }
    let (w, h) = ((BASE_W * s.scale) as i32, (BASE_H * s.scale) as i32);
    let (cx, cy) = (x + w / 2, y + h / 2);
    app.available_monitors().map_or(true, |ms| {
        ms.iter().any(|m| {
            let (p, sz) = (m.position(), m.size());
            cx >= p.x && cy >= p.y && cx < p.x + sz.width as i32 && cy < p.y + sz.height as i32
        })
    })
}

/// The bottom-right corner of the primary monitor (or the first one if there is no primary).
fn place_default(app: &AppHandle) -> Option<(i32, i32)> {
    let mon = app.primary_monitor().ok().flatten().or_else(|| app.available_monitors().ok().and_then(|m| m.into_iter().next()));
    let Some(m) = mon else {
        eprintln!("murchyk: no monitors found");
        return None;
    };
    let scale = app.state::<AppState>().settings.lock().unwrap().scale;
    let (mp, ms, k) = (m.position(), m.size(), m.scale_factor());
    let (ww, wh) = ((BASE_W * scale * k) as i32, (BASE_H * scale * k) as i32);
    let x = mp.x + ms.width as i32 - ww - (40.0 * k) as i32;
    let y = mp.y + ms.height as i32 - wh - (70.0 * k) as i32;
    if std::env::var_os("MURCHYK_DEBUG").is_some() {
        eprintln!("place_default: monitor {:?} {:?} -> ({x}, {y})", mp, ms);
    }
    Some((x, y))
}

fn remember_position(app: &AppHandle, x: i32, y: i32) {
    let state = app.state::<AppState>();
    if !state.shown.load(Ordering::Relaxed) {
        return;
    }
    let mut s = state.settings.lock().unwrap();
    if s.x != Some(x) || s.y != Some(y) {
        s.x = Some(x);
        s.y = Some(y);
        state.dirty.store(true, Ordering::Relaxed);
    }
}

fn quit(app: &AppHandle) {
    catproc::stop();
    current(app).save(app);
    app.exit(0);
}

/* ---------- Settings window ---------- */

fn show_settings(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let title = i18n::tray(&current(app).language).settings_title;
    let _ = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("settings.html".into()))
        .title(title)
        .inner_size(480.0, 720.0)
        .min_inner_size(420.0, 480.0)
        .center()
        .build();
}

/* ---------- Tray ---------- */

fn build_menu(app: &AppHandle, s: &Settings) -> tauri::Result<Menu<Wry>> {
    let t = i18n::tray(&s.language);
    let toggle = MenuItem::with_id(app, "toggle", if s.visible { t.hide } else { t.show }, true, None::<&str>)?;
    let through = CheckMenuItem::with_id(app, "click_through", t.click_through, true, s.click_through, None::<&str>)?;
    let on_top = CheckMenuItem::with_id(app, "on_top", t.on_top, true, s.layer == "top", None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", t.settings, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", t.quit, true, None::<&str>)?;
    Menu::with_items(app, &[&toggle, &through, &on_top, &PredefinedMenuItem::separator(app)?, &settings, &quit])
}

fn refresh_tray(app: &AppHandle, s: &Settings) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("main"), build_menu(app, s)) {
        let _ = tray.set_menu(Some(menu));
        let _ = tray.set_tooltip(Some(i18n::tray(&s.language).settings_title.split(" — ").next().unwrap_or("Murchyk")));
    }
}

fn create_tray(app: &AppHandle, s: &Settings) -> tauri::Result<()> {
    let mut b = TrayIconBuilder::with_id("main")
        .menu(&build_menu(app, s)?)
        .show_menu_on_left_click(false)
        .tooltip("Murchyk")
        .on_menu_event(|app, e| {
            let s = current(app);
            match e.id().as_ref() {
                "toggle" => { let _ = update(app, json!({ "visible": !s.visible })); }
                "click_through" => { let _ = update(app, json!({ "clickThrough": !s.click_through })); }
                "on_top" => { let _ = update(app, json!({ "layer": if s.layer == "top" { "desktop" } else { "top" } })); }
                "settings" => show_settings(app),
                "quit" => quit(app),
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_settings(tray.app_handle());
            }
        });
    // a white silhouette like neighboring tray icons; on macOS a template image (adapts to the menu bar)
    b = b.icon_templated(tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?);
    b.build(app)?;
    Ok(())
}

/* ---------- Background threads ---------- */

/// Combined bounds of all monitors (physical pixels): (x0, y0, x1, y1).
fn desktop_bounds(app: &AppHandle) -> Option<(f64, f64, f64, f64)> {
    let mons = app.available_monitors().ok()?;
    let mut b: Option<(f64, f64, f64, f64)> = None;
    for m in mons {
        let (p, s) = (m.position(), m.size());
        let r = (p.x as f64, p.y as f64, p.x as f64 + s.width as f64, p.y as f64 + s.height as f64);
        b = Some(match b { None => r, Some(o) => (o.0.min(r.0), o.1.min(r.1), o.2.max(r.2), o.3.max(r.3)) });
    }
    b
}

/// Tracks the cursor relative to the cat window: the cat follows it with its eyes and head, and
/// the opacity changes while hovering over the cat.
///
/// Under Wayland the real cursor position is only known over X windows (and over the cat itself).
/// Elsewhere we keep a "virtual cursor": the last real position plus mouse motion from /dev/input,
/// clamped to the screens. As soon as the real position changes we resync to it. Hover (opacity)
/// uses only the real position.
fn start_cursor_watch(app: AppHandle) {
    /// raw mouse motion is smaller than on-screen motion (the system adds acceleration) — a rough correction
    const GAIN: f64 = 1.6;
    std::thread::spawn(move || {
        let mut real = (f64::NAN, f64::NAN);
        let mut virt = (f64::NAN, f64::NAN);
        let mut bounds = desktop_bounds(&app);
        let mut tick: u32 = 0;
        #[cfg(target_os = "linux")]
        let mut helper = shell_helper::Helper::new();
        // ratio between GNOME logical coordinates and X coordinates (fractional scaling)
        let mut k = 1.0_f64;
        let mut last_sent = (f64::NAN, f64::NAN);
        // poll 30 times/s while the cursor moves; 5 times/s once it has been still for over 1 s (saves CPU)
        let mut still: u32 = 0;
        loop {
            std::thread::sleep(Duration::from_millis(if still > 30 { 200 } else { 33 }));
            still = still.saturating_add(1);
            if input::PENDING_MOVE.lock().map_or(false, |m| m.0 != 0.0 || m.1 != 0.0) {
                still = 0; // motion arrived from /dev/input — switch back to fast polling right away
            }
            tick = tick.wrapping_add(1);
            if tick % 90 == 0 {
                bounds = desktop_bounds(&app).or(bounds); // monitors may have changed
            }
            // the cat is hidden — nobody to track for
            if !app.state::<AppState>().shown.load(Ordering::Relaxed) {
                still = 31;
                continue;
            }
            let Some(r) = catproc::rect() else { continue };
            let Ok(c) = app.cursor_position() else { continue };
            if r.w == 0 || r.h == 0 {
                continue;
            }
            let (p, sz) = (tauri::PhysicalPosition::new(r.x, r.y), tauri::PhysicalSize::new(r.w, r.h));
            let (dx, dy) = std::mem::take(&mut *input::PENDING_MOVE.lock().unwrap());
            let is_real = (c.x, c.y) != real;
            #[cfg(target_os = "linux")]
            let shell = helper.pointer();
            #[cfg(not(target_os = "linux"))]
            let shell: Option<(f64, f64)> = None;
            if let Some((sx, sy)) = shell {
                // the GNOME extension knows the real cursor position over any window
                if is_real && sx > 50.0 && sy > 50.0 {
                    let r = (c.x / sx + c.y / sy) / 2.0;
                    if (0.5..=4.0).contains(&r) {
                        k = r;
                    }
                }
                real = (c.x, c.y);
                virt = (sx * k, sy * k);
                if virt == last_sent {
                    continue;
                }
                last_sent = virt;
                still = 0;
                let nx = (virt.0 - p.x as f64) / sz.width as f64 * 2.0 - 1.0;
                let ny = (virt.1 - p.y as f64) / sz.height as f64 * 2.0 - 1.0;
                let inside = nx.abs() <= 1.0 && ny.abs() <= 1.0;
                catproc::send(&json!({ "t": "cursor", "x": nx, "y": ny, "inside": inside, "exact": true, "sx": virt.0, "sy": virt.1 }));
                continue;
            }
            if is_real {
                real = (c.x, c.y);
                virt = real;
            } else if dx != 0.0 || dy != 0.0 {
                if virt.0.is_nan() {
                    virt = real;
                }
                virt.0 += dx * GAIN;
                virt.1 += dy * GAIN;
                if let Some((x0, y0, x1, y1)) = bounds {
                    virt = (virt.0.clamp(x0, x1 - 1.0), virt.1.clamp(y0, y1 - 1.0));
                }
            } else {
                continue;
            }
            still = 0;
            let nx = (virt.0 - p.x as f64) / sz.width as f64 * 2.0 - 1.0;
            let ny = (virt.1 - p.y as f64) / sz.height as f64 * 2.0 - 1.0;
            let inside = is_real && nx.abs() <= 1.0 && ny.abs() <= 1.0;
            catproc::send(&json!({ "t": "cursor", "x": nx, "y": ny, "inside": inside, "sx": virt.0, "sy": virt.1 }));
        }
    });
}

/// Music: headphones while something plays, swaying when it is loud. Only while the cat is shown.
fn start_music_watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut det = music::Detector::new();
        let mut sent: Option<(bool, f32)> = None;
        loop {
            let s = current(&app);
            let active = s.music && app.state::<AppState>().shown.load(Ordering::Relaxed);
            let mode = if s.music_mode == "apps" { music::Mode::Apps(s.music_apps.clone()) } else { music::Mode::Global };
            let now = if active {
                det.sample(&mode)
            } else {
                det.reset();
                (false, 0.0)
            };
            if sent.map_or(true, |(on, lv)| on != now.0 || (lv - now.1).abs() > 0.02) {
                if std::env::var_os("MURCHYK_DEBUG").is_some() {
                    eprintln!("music: playing={} level={} active={active} shown={}", now.0, now.1, app.state::<AppState>().shown.load(Ordering::Relaxed));
                }
                *music::LAST.lock().unwrap() = now;
                catproc::send(&json!({ "t": "music", "on": now.0, "level": now.1 }));
                sent = Some(now);
            }
            std::thread::sleep(if active { music::Detector::INTERVAL } else { Duration::from_secs(1) });
        }
    });
}

/// Hides the cat while a fullscreen app is active; saves the position.
fn start_housekeeping(app: AppHandle) {
    std::thread::spawn(move || {
        let mut detector = fullscreen::Detector::new();
        #[cfg(target_os = "linux")]
        let mut helper = shell_helper::Helper::new();
        loop {
            std::thread::sleep(Duration::from_millis(800));
            let s = current(&app);
            let state = app.state::<AppState>();
            // on GNOME (Wayland) only the shell knows about fullscreen windows — ask the extension
            #[cfg(target_os = "linux")]
            let shell_fs = if s.avoid_fullscreen { helper.fullscreen() } else { None };
            #[cfg(not(target_os = "linux"))]
            let shell_fs: Option<bool> = None;
            let fs = s.avoid_fullscreen && shell_fs.unwrap_or_else(|| detector.foreground_is_fullscreen());
            if state.hidden_by_fullscreen.swap(fs, Ordering::Relaxed) != fs {
                let app2 = app.clone();
                let _ = app.run_on_main_thread(move || update_visibility(&app2, &current(&app2)));
            }
            if state.dirty.swap(false, Ordering::Relaxed) {
                s.save(&app);
            }
        }
    });
}

/* ---------- Input device access (Linux) ---------- */

/// Whether we can read /dev/input (then the cat sees the keyboard and mouse in every app).
#[cfg(target_os = "linux")]
fn input_devices_readable() -> bool {
    std::fs::read_dir("/dev/input").map_or(false, |dir| {
        dir.flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("event"))
            .any(|e| std::fs::File::open(e.path()).is_ok())
    })
}

/// Whether the user is listed in the `input` group (/etc/group), even if the current session doesn't have it yet.
#[cfg(target_os = "linux")]
fn user_in_input_group() -> bool {
    let user = std::env::var("USER").unwrap_or_default();
    std::fs::read_to_string("/etc/group").map_or(false, |g| {
        g.lines().any(|l| {
            let f: Vec<&str> = l.split(':').collect();
            f.len() >= 4 && f[0] == "input" && f[3].split(',').any(|m| m == user)
        })
    })
}

#[cfg(target_os = "linux")]
fn sg_command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let quote = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    let mut cmd = quote(&exe.to_string_lossy());
    for a in std::env::args().skip(1) {
        cmd.push(' ');
        cmd.push_str(&quote(&a));
    }
    Some(cmd)
}

/// A new group only takes effect after logging in again. To avoid that, we re-exec ourselves
/// via `sg input`, which grants a group the user already belongs to immediately.
#[cfg(target_os = "linux")]
pub fn reexec_with_input_group() {
    use std::os::unix::process::CommandExt;
    if std::env::var_os("MURCHYK_SG").is_some() || input_devices_readable() || !user_in_input_group() {
        return;
    }
    if let Some(cmd) = sg_command() {
        let err = std::process::Command::new("sg").args(["input", "-c", &cmd]).env("MURCHYK_SG", "1").exec();
        eprintln!("murchyk: sg input: {err}");
    }
}

/// After "Grant access": quit and start again with the `input` group.
#[cfg(target_os = "linux")]
fn restart_with_input_group(app: &AppHandle) {
    if let Some(cmd) = sg_command() {
        let script = format!("sleep 1; exec sg input -c {}", format!("'{}'", cmd.replace('\'', "'\\''")));
        if std::process::Command::new("sh").args(["-c", &script]).env("MURCHYK_SG", "1").spawn().is_ok() {
            quit(app);
        }
    }
}

/* ---------- Startup ---------- */

pub fn run() {
    let mut builder = tauri::Builder::default();
    // MURCHYK_CONFIG_DIR — a separate settings directory (for testing alongside an installed copy)
    if std::env::var_os("MURCHYK_CONFIG_DIR").is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_settings(app)));
    }
    builder
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--autostart"])))
        .invoke_handler(tauri::generate_handler![
            get_settings, set_settings, open_settings, reset_position, cat_action, audio_apps, input_backend, grant_input_access, debug_log, shell_helper_status, install_shell_helper, quit_app
        ])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let handle = app.handle().clone();
            let (s, first_run) = Settings::load(&handle);
            app.manage(AppState {
                settings: Mutex::new(s.clone()),
                hidden_by_fullscreen: AtomicBool::new(false),
                dirty: AtomicBool::new(false),
                shown: AtomicBool::new(false),
            });

            create_tray(&handle, &s)?;
            match (s.x, s.y) {
                (Some(x), Some(y)) if on_screen(&handle, x, y, &s) => {}
                _ => {
                    if let Some((x, y)) = place_default(&handle) {
                        set_position(&handle, x, y);
                    }
                }
            }
            apply(&handle, None, &current(&handle));
            // the cat is a separate process with a native window; it gets the full state once it is ready
            catproc::spawn(handle.clone(), on_cat_msg);
            input::start(handle.clone());
            start_cursor_watch(handle.clone());
            start_housekeeping(handle.clone());
            start_music_watch(handle.clone());
            if std::env::var_os("MURCHYK_DEBUG").is_some() {
                let h = handle.clone();
                std::thread::spawn(move || loop {
                    std::thread::sleep(Duration::from_millis(1500));
                    eprintln!("scale={} rect={:?} input={}", current(&h).scale, catproc::rect(), input::backend());
                });
            }
            if first_run {
                s.save(&handle);
                show_settings(&handle);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to start Murchyk")
        .run(|_app, e| {
            // the app lives in the tray even when all windows are closed
            match e {
                tauri::RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
                tauri::RunEvent::Exit => catproc::stop(),
                _ => {}
            }
        });
}
