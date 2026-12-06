//! Global input: key presses, mouse buttons and the scroll wheel system-wide, so the cat
//! types along with you in any app. Nothing is recorded or sent anywhere — events are only
//! forwarded to the cat window.
//!
//! Linux: /dev/input first (works under Wayland too, but needs access via the `input` group),
//! otherwise X11 (rdev). Windows: rdev. macOS: our own CGEventTap (rdev crashes on macOS 14+
//! because it calls the TIS API off the main thread); requires the "Input Monitoring" permission.

use serde::Serialize;
use std::sync::{Mutex, OnceLock};
use tauri::AppHandle;

#[derive(Serialize, Clone)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum InputEv {
    Key { code: &'static str, down: bool, text: Option<String> },
    Button { down: bool },
    Wheel { dir: i32 },
}

static BACKEND: OnceLock<&'static str> = OnceLock::new();
/// Accumulated mouse motion from /dev/input (the cursor poller uses it to drive the "virtual cursor").
pub static PENDING_MOVE: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0));

/// "evdev", "rdev", "macos" or "none".
pub fn backend() -> &'static str {
    BACKEND.get().copied().unwrap_or("none")
}

pub fn emit(_app: &AppHandle, ev: InputEv) {
    crate::catproc::send(&serde_json::json!({ "t": "input", "ev": ev }));
}

pub fn start(app: AppHandle) {
    #[cfg(target_os = "linux")]
    crate::layout::start();
    #[cfg(target_os = "linux")]
    if evdev_backend::start(app.clone()) {
        let _ = BACKEND.set("evdev");
        return;
    }
    #[cfg(target_os = "macos")]
    {
        let _ = BACKEND.set("macos");
        mac_backend::start(app);
    }
    #[cfg(not(target_os = "macos"))]
    rdev_start(app);
}

#[cfg(not(target_os = "macos"))]
fn rdev_start(app: AppHandle) {
    let _ = BACKEND.set("rdev");
    std::thread::spawn(move || {
        let res = rdev::listen(move |e| {
            use rdev::EventType::*;
            let ev = match e.event_type {
                KeyPress(k) => {
                    let code = rdev_code(k);
                    InputEv::Key { code, down: true, text: typed_text(code, e.name) }
                }
                KeyRelease(k) => InputEv::Key { code: rdev_code(k), down: false, text: None },
                ButtonPress(rdev::Button::Left) => InputEv::Button { down: true },
                ButtonRelease(rdev::Button::Left) => InputEv::Button { down: false },
                Wheel { delta_y, .. } if delta_y != 0 => InputEv::Wheel { dir: -delta_y.signum() as i32 },
                _ => return,
            };
            emit(&app, ev);
        });
        if res.is_err() {
            eprintln!("murchyk: global input unavailable: {res:?}");
        }
    });
}

/// The typed character: on Linux taken from XKB using the active layout (rdev can't see it),
/// on Windows and macOS whatever the system reports.
#[allow(unused_variables, dead_code)]
fn typed_text(code: &str, name: Option<String>) -> Option<String> {
    #[cfg(target_os = "linux")]
    if let Some(t) = linux_from_web(code).and_then(crate::layout::text) {
        return Some(t);
    }
    name.filter(|t| t.chars().count() == 1 && !t.chars().any(|c| c.is_control() || c.is_whitespace()))
}

#[cfg(target_os = "linux")]
fn linux_from_web(code: &str) -> Option<u16> {
    (1..=127u16).find(|c| linux_code(*c) == Some(code))
}

/// rdev::Key → KeyboardEvent.code
#[cfg(not(target_os = "macos"))]
fn rdev_code(k: rdev::Key) -> &'static str {
    use rdev::Key::*;
    match k {
        Alt => "AltLeft", AltGr => "AltRight", Backspace => "Backspace", CapsLock => "CapsLock",
        ControlLeft => "ControlLeft", ControlRight => "ControlRight", Delete => "Delete", DownArrow => "ArrowDown",
        End => "End", Escape => "Escape", F1 => "F1", F2 => "F2", F3 => "F3", F4 => "F4", F5 => "F5", F6 => "F6",
        F7 => "F7", F8 => "F8", F9 => "F9", F10 => "F10", F11 => "F11", F12 => "F12", Home => "Home",
        LeftArrow => "ArrowLeft", MetaLeft => "MetaLeft", MetaRight => "MetaRight", PageDown => "PageDown", PageUp => "PageUp",
        Return => "Enter", RightArrow => "ArrowRight", ShiftLeft => "ShiftLeft", ShiftRight => "ShiftRight", Space => "Space",
        Tab => "Tab", UpArrow => "ArrowUp", PrintScreen => "PrintScreen", ScrollLock => "ScrollLock", Pause => "Pause",
        NumLock => "NumLock", BackQuote => "Backquote", Num1 => "Digit1", Num2 => "Digit2", Num3 => "Digit3", Num4 => "Digit4",
        Num5 => "Digit5", Num6 => "Digit6", Num7 => "Digit7", Num8 => "Digit8", Num9 => "Digit9", Num0 => "Digit0",
        Minus => "Minus", Equal => "Equal", KeyQ => "KeyQ", KeyW => "KeyW", KeyE => "KeyE", KeyR => "KeyR", KeyT => "KeyT",
        KeyY => "KeyY", KeyU => "KeyU", KeyI => "KeyI", KeyO => "KeyO", KeyP => "KeyP", LeftBracket => "BracketLeft",
        RightBracket => "BracketRight", KeyA => "KeyA", KeyS => "KeyS", KeyD => "KeyD", KeyF => "KeyF", KeyG => "KeyG",
        KeyH => "KeyH", KeyJ => "KeyJ", KeyK => "KeyK", KeyL => "KeyL", SemiColon => "Semicolon", Quote => "Quote",
        BackSlash => "Backslash", IntlBackslash => "IntlBackslash", KeyZ => "KeyZ", KeyX => "KeyX", KeyC => "KeyC",
        KeyV => "KeyV", KeyB => "KeyB", KeyN => "KeyN", KeyM => "KeyM", Comma => "Comma", Dot => "Period", Slash => "Slash",
        Insert => "Insert", KpReturn => "NumpadEnter", KpMinus => "NumpadSubtract", KpPlus => "NumpadAdd",
        KpMultiply => "NumpadMultiply", KpDivide => "NumpadDivide", Kp0 => "Numpad0", Kp1 => "Numpad1", Kp2 => "Numpad2",
        Kp3 => "Numpad3", Kp4 => "Numpad4", Kp5 => "Numpad5", Kp6 => "Numpad6", Kp7 => "Numpad7", Kp8 => "Numpad8",
        Kp9 => "Numpad9", KpDelete => "NumpadDecimal", Function => "Fn",
        _ => "Unidentified",
    }
}

/// macOS: listens to events via a CGEventTap (listen-only, events are not modified).
#[cfg(target_os = "macos")]
mod mac_backend {
    use super::{emit, typed_text, InputEv};
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicPtr, Ordering};
    use std::sync::OnceLock;
    use tauri::AppHandle;

    type CFMachPortRef = *mut c_void;
    type CFRunLoopSourceRef = *mut c_void;
    type CFRunLoopRef = *mut c_void;
    type CGEventRef = *mut c_void;
    type CGEventTapProxy = *mut c_void;
    type TapCallback = extern "C" fn(CGEventTapProxy, u32, CGEventRef, *mut c_void) -> CGEventRef;

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventTapCreate(tap: u32, place: u32, options: u32, mask: u64, cb: TapCallback, info: *mut c_void) -> CFMachPortRef;
        fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
        fn CGEventGetIntegerValueField(event: CGEventRef, field: u32) -> i64;
        fn CGEventGetFlags(event: CGEventRef) -> u64;
        fn CGEventKeyboardGetUnicodeString(event: CGEventRef, max: usize, actual: *mut usize, buf: *mut u16);
        fn CGPreflightListenEventAccess() -> bool;
        fn CGRequestListenEventAccess() -> bool;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFRunLoopCommonModes: *const c_void;
        fn CFMachPortCreateRunLoopSource(alloc: *const c_void, port: CFMachPortRef, order: isize) -> CFRunLoopSourceRef;
        fn CFRunLoopGetCurrent() -> CFRunLoopRef;
        fn CFRunLoopAddSource(rl: CFRunLoopRef, source: CFRunLoopSourceRef, mode: *const c_void);
        fn CFRunLoopRun();
    }

    const LEFT_DOWN: u32 = 1;
    const LEFT_UP: u32 = 2;
    const KEY_DOWN: u32 = 10;
    const KEY_UP: u32 = 11;
    const FLAGS_CHANGED: u32 = 12;
    const SCROLL: u32 = 22;
    const TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
    const TAP_DISABLED_BY_USER: u32 = 0xFFFF_FFFF;
    const FIELD_KEYCODE: u32 = 9;
    const FIELD_SCROLL_Y: u32 = 11;

    static APP: OnceLock<AppHandle> = OnceLock::new();
    static TAP: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

    pub fn start(app: AppHandle) {
        let _ = APP.set(app);
        std::thread::spawn(|| unsafe {
            if !CGPreflightListenEventAccess() {
                CGRequestListenEventAccess(); // system prompt for "Input Monitoring"
            }
            let mask: u64 = [LEFT_DOWN, LEFT_UP, KEY_DOWN, KEY_UP, FLAGS_CHANGED, SCROLL].iter().map(|t| 1u64 << t).sum();
            // permission may be granted later — keep retrying until it works
            let tap = loop {
                // kCGSessionEventTap, kCGHeadInsertEventTap, kCGEventTapOptionListenOnly
                let t = CGEventTapCreate(1, 0, 1, mask, callback, std::ptr::null_mut());
                if !t.is_null() {
                    break t;
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            };
            TAP.store(tap, Ordering::Relaxed);
            let src = CFMachPortCreateRunLoopSource(std::ptr::null(), tap, 0);
            CFRunLoopAddSource(CFRunLoopGetCurrent(), src, kCFRunLoopCommonModes);
            CGEventTapEnable(tap, true);
            CFRunLoopRun();
        });
    }

    extern "C" fn callback(_proxy: CGEventTapProxy, ty: u32, event: CGEventRef, _info: *mut c_void) -> CGEventRef {
        unsafe {
            if ty == TAP_DISABLED_BY_TIMEOUT || ty == TAP_DISABLED_BY_USER {
                let tap = TAP.load(Ordering::Relaxed);
                if !tap.is_null() {
                    CGEventTapEnable(tap, true);
                }
                return event;
            }
            let Some(app) = APP.get() else { return event };
            let key = || CGEventGetIntegerValueField(event, FIELD_KEYCODE) as u16;
            match ty {
                KEY_DOWN => {
                    let code = mac_code(key());
                    let mut buf = [0u16; 8];
                    let mut n = 0usize;
                    CGEventKeyboardGetUnicodeString(event, buf.len(), &mut n, buf.as_mut_ptr());
                    let name = (n > 0).then(|| String::from_utf16_lossy(&buf[..n.min(buf.len())]));
                    emit(app, InputEv::Key { code, down: true, text: typed_text(code, name) });
                }
                KEY_UP => emit(app, InputEv::Key { code: mac_code(key()), down: false, text: None }),
                FLAGS_CHANGED => {
                    let k = key();
                    let code = mac_code(k);
                    let flags = CGEventGetFlags(event);
                    if k == 57 {
                        // Caps Lock: a single event per press — treat it as both press and release
                        emit(app, InputEv::Key { code, down: true, text: None });
                        emit(app, InputEv::Key { code, down: false, text: None });
                    } else if let Some(m) = modifier_mask(k) {
                        emit(app, InputEv::Key { code, down: flags & m != 0, text: None });
                    }
                }
                LEFT_DOWN => emit(app, InputEv::Button { down: true }),
                LEFT_UP => emit(app, InputEv::Button { down: false }),
                SCROLL => {
                    let dy = CGEventGetIntegerValueField(event, FIELD_SCROLL_Y);
                    if dy != 0 {
                        emit(app, InputEv::Wheel { dir: -dy.signum() as i32 });
                    }
                }
                _ => {}
            }
        }
        event
    }

    /// Device-dependent flag bit (distinguishes the left and right key).
    fn modifier_mask(k: u16) -> Option<u64> {
        Some(match k {
            56 => 0x2, 60 => 0x4,        // Shift
            59 => 0x1, 62 => 0x2000,     // Control
            58 => 0x20, 61 => 0x40,      // Option
            55 => 0x8, 54 => 0x10,       // Command
            63 => 0x80_0000,             // Fn
            _ => return None,
        })
    }

    /// macOS virtual key code (kVK_*) → KeyboardEvent.code
    fn mac_code(k: u16) -> &'static str {
        match k {
            0 => "KeyA", 1 => "KeyS", 2 => "KeyD", 3 => "KeyF", 4 => "KeyH", 5 => "KeyG", 6 => "KeyZ", 7 => "KeyX",
            8 => "KeyC", 9 => "KeyV", 10 => "IntlBackslash", 11 => "KeyB", 12 => "KeyQ", 13 => "KeyW", 14 => "KeyE",
            15 => "KeyR", 16 => "KeyY", 17 => "KeyT", 18 => "Digit1", 19 => "Digit2", 20 => "Digit3", 21 => "Digit4",
            22 => "Digit6", 23 => "Digit5", 24 => "Equal", 25 => "Digit9", 26 => "Digit7", 27 => "Minus", 28 => "Digit8",
            29 => "Digit0", 30 => "BracketRight", 31 => "KeyO", 32 => "KeyU", 33 => "BracketLeft", 34 => "KeyI",
            35 => "KeyP", 36 => "Enter", 37 => "KeyL", 38 => "KeyJ", 39 => "Quote", 40 => "KeyK", 41 => "Semicolon",
            42 => "Backslash", 43 => "Comma", 44 => "Slash", 45 => "KeyN", 46 => "KeyM", 47 => "Period", 48 => "Tab",
            49 => "Space", 50 => "Backquote", 51 => "Backspace", 53 => "Escape", 54 => "MetaRight", 55 => "MetaLeft",
            56 => "ShiftLeft", 57 => "CapsLock", 58 => "AltLeft", 59 => "ControlLeft", 60 => "ShiftRight",
            61 => "AltRight", 62 => "ControlRight", 63 => "Fn", 64 => "F17", 65 => "NumpadDecimal", 67 => "NumpadMultiply",
            69 => "NumpadAdd", 71 => "NumLock", 75 => "NumpadDivide", 76 => "NumpadEnter", 78 => "NumpadSubtract",
            79 => "F18", 80 => "F19", 81 => "NumpadEqual", 82 => "Numpad0", 83 => "Numpad1", 84 => "Numpad2",
            85 => "Numpad3", 86 => "Numpad4", 87 => "Numpad5", 88 => "Numpad6", 89 => "Numpad7", 90 => "F20",
            91 => "Numpad8", 92 => "Numpad9", 96 => "F5", 97 => "F6", 98 => "F7", 99 => "F3", 100 => "F8", 101 => "F9",
            103 => "F11", 105 => "F13", 106 => "F16", 107 => "F14", 109 => "F10", 111 => "F12", 113 => "F15",
            114 => "Insert", 115 => "Home", 116 => "PageUp", 117 => "Delete", 118 => "F4", 119 => "End", 120 => "F2",
            121 => "PageDown", 122 => "F1", 123 => "ArrowLeft", 124 => "ArrowRight", 125 => "ArrowDown", 126 => "ArrowUp",
            _ => "Unidentified",
        }
    }
}

#[cfg(target_os = "linux")]
mod evdev_backend {
    use super::{emit, linux_code, InputEv, PENDING_MOVE};
    use evdev::{Device, EventType, Key, RelativeAxisType};
    use tauri::AppHandle;

    /// Opens keyboards and mice from /dev/input. Returns false if there is no access.
    pub fn start(app: AppHandle) -> bool {
        let mut opened = 0;
        for (_path, dev) in evdev::enumerate() {
            let keyboard = dev.supported_keys().map_or(false, |k| k.contains(Key::KEY_A));
            let mouse = dev.supported_relative_axes().map_or(false, |r| r.contains(RelativeAxisType::REL_X));
            if !keyboard && !mouse {
                continue;
            }
            opened += 1;
            let app = app.clone();
            std::thread::spawn(move || listen(dev, app));
        }
        opened > 0
    }

    fn listen(mut dev: Device, app: AppHandle) {
        loop {
            let Ok(events) = dev.fetch_events() else { return };
            for ev in events {
                if ev.event_type() == EventType::KEY {
                    let down = match ev.value() { 1 => true, 0 => false, _ => continue };   // 2 = autorepeat
                    match ev.code() {
                        0x110 => emit(&app, InputEv::Button { down }),                     // BTN_LEFT
                        c => if let Some(code) = linux_code(c) {
                            let text = if down { crate::layout::text(c) } else { None };
                            emit(&app, InputEv::Key { code, down, text })
                        },
                    }
                } else if ev.event_type() == EventType::RELATIVE {
                    match ev.code() {
                        0 | 1 => {                                                             // REL_X, REL_Y
                            let mut m = PENDING_MOVE.lock().unwrap();
                            if ev.code() == 0 { m.0 += ev.value() as f64 } else { m.1 += ev.value() as f64 }
                        }
                        8 if ev.value() != 0 => emit(&app, InputEv::Wheel { dir: -ev.value().signum() }), // REL_WHEEL
                        _ => {}
                    }
                }
            }
        }
    }

}

#[cfg(target_os = "linux")]
/// Linux key code (input-event-codes.h) → KeyboardEvent.code
pub fn linux_code(c: u16) -> Option<&'static str> {
    const DIGITS: [&str; 10] = ["Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9", "Digit0"];
    const QROW: [&str; 10] = ["KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI", "KeyO", "KeyP"];
    const AROW: [&str; 9] = ["KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL"];
    const ZROW: [&str; 7] = ["KeyZ", "KeyX", "KeyC", "KeyV", "KeyB", "KeyN", "KeyM"];
    const FKEYS: [&str; 10] = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10"];
    Some(match c {
        1 => "Escape",
        2..=11 => DIGITS[(c - 2) as usize],
        12 => "Minus", 13 => "Equal", 14 => "Backspace", 15 => "Tab",
        16..=25 => QROW[(c - 16) as usize],
        26 => "BracketLeft", 27 => "BracketRight", 28 => "Enter", 29 => "ControlLeft",
        30..=38 => AROW[(c - 30) as usize],
        39 => "Semicolon", 40 => "Quote", 41 => "Backquote", 42 => "ShiftLeft", 43 => "Backslash",
        44..=50 => ZROW[(c - 44) as usize],
        51 => "Comma", 52 => "Period", 53 => "Slash", 54 => "ShiftRight", 55 => "NumpadMultiply",
        56 => "AltLeft", 57 => "Space", 58 => "CapsLock",
        59..=68 => FKEYS[(c - 59) as usize],
        86 => "IntlBackslash", 87 => "F11", 88 => "F12", 96 => "NumpadEnter", 97 => "ControlRight",
        100 => "AltRight", 102 => "Home", 103 => "ArrowUp", 104 => "PageUp", 105 => "ArrowLeft", 106 => "ArrowRight",
        107 => "End", 108 => "ArrowDown", 109 => "PageDown", 110 => "Insert", 111 => "Delete",
        125 => "MetaLeft", 126 => "MetaRight", 127 => "ContextMenu",
        _ => return None,
    })
}

