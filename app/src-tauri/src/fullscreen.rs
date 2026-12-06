//! Detects whether the active application is fullscreen (so the cat doesn't cover it).
//! Windows uses WinAPI, Linux uses X11 (_NET_WM_STATE_FULLSCREEN); not detected on macOS.

pub struct Detector {
    #[cfg(target_os = "linux")]
    x11: Option<linux::X11>,
}

impl Detector {
    pub fn new() -> Self {
        Self {
            #[cfg(target_os = "linux")]
            x11: linux::X11::connect(),
        }
    }

    pub fn foreground_is_fullscreen(&mut self) -> bool {
        #[cfg(target_os = "linux")]
        {
            return self.x11.as_ref().map_or(false, |x| x.active_is_fullscreen());
        }
        #[cfg(windows)]
        {
            return windows_impl::foreground_is_fullscreen();
        }
        #[allow(unreachable_code)]
        false
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, Window};
    use x11rb::rust_connection::RustConnection;

    pub struct X11 {
        conn: RustConnection,
        root: Window,
        active: u32,
        state: u32,
        fullscreen: u32,
    }

    impl X11 {
        pub fn connect() -> Option<Self> {
            let (conn, screen) = x11rb::connect(None).ok()?;
            let root = conn.setup().roots.get(screen)?.root;
            let atom = |name: &[u8]| conn.intern_atom(false, name).ok()?.reply().ok().map(|r| r.atom);
            let active = atom(b"_NET_ACTIVE_WINDOW")?;
            let state = atom(b"_NET_WM_STATE")?;
            let fullscreen = atom(b"_NET_WM_STATE_FULLSCREEN")?;
            Some(Self { conn, root, active, state, fullscreen })
        }

        pub fn active_is_fullscreen(&self) -> bool {
            let win = self
                .conn
                .get_property(false, self.root, self.active, AtomEnum::WINDOW, 0, 1)
                .ok()
                .and_then(|c| c.reply().ok())
                .and_then(|r| r.value32().and_then(|mut v| v.next()));
            let Some(win) = win.filter(|w| *w != 0) else { return false };
            self.conn
                .get_property(false, win, self.state, AtomEnum::ATOM, 0, 64)
                .ok()
                .and_then(|c| c.reply().ok())
                .and_then(|r| r.value32().map(|mut v| v.any(|a| a == self.fullscreen)))
                .unwrap_or(false)
        }
    }
}

#[cfg(windows)]
mod windows_impl {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetDesktopWindow, GetForegroundWindow, GetShellWindow, GetWindowRect};

    pub fn foreground_is_fullscreen() -> bool {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() || hwnd == GetShellWindow() || hwnd == GetDesktopWindow() {
                return false;
            }
            // the Windows desktop also covers the whole screen — skip it
            let mut class = [0u16; 64];
            let n = GetClassNameW(hwnd, &mut class);
            let name = String::from_utf16_lossy(&class[..n.max(0) as usize]);
            if name == "WorkerW" || name == "Progman" {
                return false;
            }
            let mut r = RECT::default();
            if GetWindowRect(hwnd, &mut r).is_err() {
                return false;
            }
            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(mon, &mut mi).as_bool() {
                return false;
            }
            let m = mi.rcMonitor;
            r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
        }
    }
}
