//! Linux: which character a key produces in the current keyboard layout (so the cat shows «Ф», not «A»).
//!
//! Per-layout characters come from XKB (X11/XWayland). The active layout also comes from XKB,
//! and on GNOME additionally from its settings (mru-sources): XWayland only learns about a
//! layout switch while an X window has focus, whereas GNOME always updates mru-sources.

use std::process::Command;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xkb::{self, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;

/// Active layout according to GNOME (index in the sources list); -1 if unknown.
static GNOME_GROUP: AtomicI32 = AtomicI32::new(-1);
static XKB: Mutex<Option<Option<Xkb>>> = Mutex::new(None);

struct KeySyms {
    groups: u8,
    width: u8,
    syms: Vec<u32>,
}

struct Xkb {
    conn: RustConnection,
    min: u8,
    keys: Vec<KeySyms>,
    loaded: Instant,
}

/// Starts watching the GNOME layout setting (if running on GNOME).
pub fn start() {
    let gnome = std::env::var("XDG_CURRENT_DESKTOP").map_or(false, |d| d.to_uppercase().contains("GNOME"));
    if !gnome {
        return;
    }
    std::thread::spawn(|| loop {
        GNOME_GROUP.store(gnome_group().unwrap_or(-1), Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(400));
    });
}

fn gsettings(key: &str) -> Option<String> {
    let out = Command::new("gsettings").args(["get", "org.gnome.desktop.input-sources", key]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Parses "[('xkb', 'us'), ('xkb', 'ua')]" into ["xkb:us", "xkb:ua"].
fn parse_sources(s: &str) -> Vec<String> {
    s.split("('")
        .skip(1)
        .filter_map(|part| {
            let mut it = part.split('\'');
            let kind = it.next()?;
            let id = it.nth(1)?;
            Some(format!("{kind}:{id}"))
        })
        .collect()
}

fn gnome_group() -> Option<i32> {
    let sources: Vec<String> = parse_sources(&gsettings("sources")?).into_iter().filter(|s| s.starts_with("xkb:")).collect();
    let current = parse_sources(&gsettings("mru-sources")?).into_iter().find(|s| s.starts_with("xkb:"))?;
    sources.iter().position(|s| *s == current).map(|i| i as i32)
}

/// The character for a Linux key code (input-event-codes.h) in the current layout.
pub fn text(linux_code: u16) -> Option<String> {
    let mut guard = XKB.lock().ok()?;
    if guard.is_none() {
        *guard = Some(Xkb::connect());
    }
    guard.as_mut()?.as_mut()?.text(linux_code as u32 + 8)
}

impl Xkb {
    fn connect() -> Option<Self> {
        let (conn, _) = x11rb::connect(None).ok()?;
        if !conn.xkb_use_extension(1, 0).ok()?.reply().ok()?.supported {
            return None;
        }
        let mut x = Xkb { conn, min: 8, keys: Vec::new(), loaded: Instant::now() };
        x.load()?;
        Some(x)
    }

    fn load(&mut self) -> Option<()> {
        let (min, max) = (self.conn.setup().min_keycode, self.conn.setup().max_keycode);
        let reply = self
            .conn
            .xkb_get_map(
                xkb::ID::USE_CORE_KBD.into(),
                xkb::MapPart::KEY_SYMS,
                xkb::MapPart::from(0u16),
                0, 0,
                min, max - min + 1,
                0, 0, 0, 0,
                xkb::VMod::from(0u16),
                0, 0, 0, 0, 0, 0,
            )
            .ok()?
            .reply()
            .ok()?;
        self.keys = reply
            .map
            .syms_rtrn?
            .into_iter()
            .map(|k| KeySyms { groups: k.group_info & 0x0f, width: k.width, syms: k.syms })
            .collect();
        self.min = min;
        self.loaded = Instant::now();
        Some(())
    }

    fn text(&mut self, keycode: u32) -> Option<String> {
        if self.loaded.elapsed() > Duration::from_secs(10) {
            let _ = self.load(); // layouts may have been added or changed
        }
        let state = self.conn.xkb_get_state(xkb::ID::USE_CORE_KBD.into()).ok()?.reply().ok()?;
        let gnome = GNOME_GROUP.load(Ordering::Relaxed);
        let group = if gnome >= 0 { gnome as usize } else { u8::from(state.group) as usize };
        let shift = u16::from(state.mods) & 1 != 0;

        let key = self.keys.get(keycode.checked_sub(self.min as u32)? as usize)?;
        if key.groups == 0 || key.width == 0 {
            return None;
        }
        let (g, w) = (group % key.groups as usize, key.width as usize);
        let mut sym = if shift && w > 1 { key.syms.get(g * w + 1).copied().unwrap_or(0) } else { 0 };
        if sym == 0 {
            sym = *key.syms.get(g * w)?;
        }
        keysym_char(sym).map(String::from)
    }
}

/// X11 keysym → character (Latin, Latin-2 for Polish, Cyrillic, Unicode keysyms).
fn keysym_char(sym: u32) -> Option<char> {
    const CYR_LOWER: &str = "юабцдефгхийклмнопярстужвьызшэщчъ";
    const CYR_UPPER: &str = "ЮАБЦДЕФГХИЙКЛМНОПЯРСТУЖВЬЫЗШЭЩЧЪ";
    let c = match sym {
        0x21..=0x7e | 0xa1..=0xff => char::from_u32(sym)?,
        0x0100_0000..=0x0110_ffff => char::from_u32(sym - 0x0100_0000)?,
        0x6c0..=0x6df => CYR_LOWER.chars().nth((sym - 0x6c0) as usize)?,
        0x6e0..=0x6ff => CYR_UPPER.chars().nth((sym - 0x6e0) as usize)?,
        0x6a1..=0x6bf => {
            const T: [u32; 31] = [
                0x452, 0x453, 0x451, 0x454, 0x455, 0x456, 0x457, 0x458, 0x459, 0x45a, 0x45b, 0x45c, 0x491, 0x45e, 0x45f, 0x2116,
                0x402, 0x403, 0x401, 0x404, 0x405, 0x406, 0x407, 0x408, 0x409, 0x40a, 0x40b, 0x40c, 0x490, 0x40e, 0x40f,
            ];
            char::from_u32(T[(sym - 0x6a1) as usize])?
        }
        0x1a1..=0x1ff => {
            const T: &[(u32, char)] = &[
                (0x1a1, 'Ą'), (0x1a3, 'Ł'), (0x1a5, 'Ľ'), (0x1a6, 'Ś'), (0x1a9, 'Š'), (0x1aa, 'Ş'), (0x1ab, 'Ť'), (0x1ac, 'Ź'),
                (0x1ae, 'Ž'), (0x1af, 'Ż'), (0x1b1, 'ą'), (0x1b3, 'ł'), (0x1b5, 'ľ'), (0x1b6, 'ś'), (0x1b9, 'š'), (0x1ba, 'ş'),
                (0x1bb, 'ť'), (0x1bc, 'ź'), (0x1be, 'ž'), (0x1bf, 'ż'), (0x1c0, 'Ŕ'), (0x1c3, 'Ă'), (0x1c5, 'Ĺ'), (0x1c6, 'Ć'),
                (0x1c8, 'Č'), (0x1ca, 'Ę'), (0x1cc, 'Ě'), (0x1cf, 'Ď'), (0x1d0, 'Đ'), (0x1d1, 'Ń'), (0x1d2, 'Ň'), (0x1d5, 'Ő'),
                (0x1d8, 'Ř'), (0x1d9, 'Ů'), (0x1db, 'Ű'), (0x1de, 'Ţ'), (0x1e0, 'ŕ'), (0x1e3, 'ă'), (0x1e5, 'ĺ'), (0x1e6, 'ć'),
                (0x1e8, 'č'), (0x1ea, 'ę'), (0x1ec, 'ě'), (0x1ef, 'ď'), (0x1f0, 'đ'), (0x1f1, 'ń'), (0x1f2, 'ň'), (0x1f5, 'ő'),
                (0x1f8, 'ř'), (0x1f9, 'ů'), (0x1fb, 'ű'), (0x1fe, 'ţ'),
            ];
            T.iter().find(|(k, _)| *k == sym)?.1
        }
        _ => return None,
    };
    (!c.is_control() && !c.is_whitespace()).then_some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keysyms() {
        assert_eq!(keysym_char(0x61), Some('a'));
        assert_eq!(keysym_char(0x6c6), Some('ф'));
        assert_eq!(keysym_char(0x6a6), Some('і'));
        assert_eq!(keysym_char(0x6ad), Some('ґ'));
        assert_eq!(keysym_char(0x6b7), Some('Ї'));
        assert_eq!(keysym_char(0x1b3), Some('ł'));
        assert_eq!(keysym_char(0xfc), Some('ü'));
        assert_eq!(keysym_char(0x1000454), Some('є'));
        assert_eq!(keysym_char(0x20), None);
    }

    #[test]
    fn sources() {
        assert_eq!(parse_sources("[('xkb', 'us'), ('xkb', 'ua')]\n"), vec!["xkb:us", "xkb:ua"]);
        assert_eq!(parse_sources("@a(ss) []"), Vec::<String>::new());
    }
}

#[cfg(test)]
mod live {
    /// Manual test against a live X server: cargo test live_ -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_key_a() {
        super::start();
        std::thread::sleep(std::time::Duration::from_millis(600));
        println!("GNOME group = {}", super::GNOME_GROUP.load(std::sync::atomic::Ordering::Relaxed));
        for (name, code) in [("A", 30u16), ("S", 31), ("Q", 16), ("1", 2), ("`", 41)] {
            println!("{name} -> {:?}", super::text(code));
        }
    }
}
