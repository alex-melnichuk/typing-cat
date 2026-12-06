//! The cat process: a native window (winit + OpenGL) instead of a WebView.
//! The main process (Tauri: tray, settings, global input) launches this same executable
//! with `--cat-renderer` and talks to it in JSON lines: commands via stdin, replies via stdout.
//! `--cat-snapshot script.json outdir` is a test mode: renders frames from a script into PNGs without showing a window.

mod coats;
mod engine;
mod geom;
mod gl;
mod overlay;
mod phones;
mod scene;

use engine::Cat;
use glutin::config::{Config, ConfigTemplateBuilder, GlConfig};
use glutin::context::{ContextApi, ContextAttributesBuilder, GlProfile, NotCurrentGlContext, PossiblyCurrentContext, Version};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::surface::{GlSurface, Surface, SwapInterval, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use raw_window_handle::HasWindowHandle;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::num::NonZeroU32;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{CursorIcon, Window, WindowId, WindowLevel};

const BASE_W: f64 = 300.0;
const BASE_H: f64 = 312.0;
const SLEEP_MS: f64 = 5.0 * 60.0 * 1000.0;
const ZOOM: f32 = 0.82;
/// "hovered" = the cursor is over the cat and moved less than 2 s ago (see cat.html)
const HOVER_HOLD: f64 = 2000.0;

fn send(v: Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

fn debug() -> bool {
    std::env::var_os("MURCHYK_DEBUG").is_some()
}

enum UserEvent {
    Msg(Value),
    Quit,
}

struct GlState {
    window: Window,
    surface: Surface<WindowSurface>,
    context: PossiblyCurrentContext,
    gl: gl::Gl,
}

/// Settings that affect the cat window.
#[derive(Default, Clone, PartialEq)]
struct Look {
    coat: String,
    custom: (String, String, String),
    scale: f64,
    opacity: f32,
    hover_opacity: f32,
    click_through: bool,
    layer: String,
    outline: bool,
    outline_color: String,
    outline_width: f32,
    phones: String,
}

impl Look {
    fn from(s: &Value) -> Self {
        let st = |k: &str, d: &str| s.get(k).and_then(|v| v.as_str()).unwrap_or(d).to_string();
        let f = |k: &str, d: f64| s.get(k).and_then(|v| v.as_f64()).unwrap_or(d);
        let c = s.get("custom").cloned().unwrap_or(Value::Null);
        let cs = |k: &str, d: &str| c.get(k).and_then(|v| v.as_str()).unwrap_or(d).to_string();
        Look {
            coat: st("coat", "tuxedo"),
            custom: (cs("fur", "#8e6bb0"), cs("patch", "#f4e9fa"), cs("eye", "#8bd36b")),
            scale: f("scale", 1.0),
            opacity: f("opacity", 1.0) as f32,
            hover_opacity: f("hoverOpacity", 0.6) as f32,
            click_through: s.get("clickThrough").and_then(|v| v.as_bool()).unwrap_or(false),
            layer: st("layer", "top"),
            outline: s.get("outline").and_then(|v| v.as_bool()).unwrap_or(false),
            outline_color: st("outlineColor", "#22231f"),
            outline_width: f("outlineWidth", 1.5) as f32,
            phones: st("phones", "studio"),
        }
    }
}

struct App {
    start: Instant,
    gs: Option<GlState>,
    cat: Cat,
    look: Option<Look>,
    pending: Vec<Value>,
    visible: bool,
    shown_once: bool,
    pos: Option<(i32, i32)>,
    /// target frame rate: 0 = every display frame
    fps: u32,
    next_frame: Instant,
    // hover and transparency
    inside: bool,
    moved_at: f64,
    exact: bool,
    backend: String,
    hover: bool,
    op_from: f32,
    op_to: f32,
    op_at: f64,
    last_cur: Option<(f64, f64)>,
    dom_pos: Option<(f64, f64)>,
    cursor: (f32, f32),
    ctrl: bool,
    /// left button pressed on an empty spot: start dragging as soon as the cursor moves
    drag_from: Option<(f32, f32)>,
    /// when the window was shown (the window manager may place it wherever it likes)
    shown_at: Option<Instant>,
}

impl App {
    fn new() -> Self {
        let start = Instant::now();
        let t = 1000.0;
        Self {
            start,
            gs: None,
            cat: Cat::new(t, SLEEP_MS, ZOOM, seed()),
            look: None,
            pending: vec![],
            visible: false,
            shown_once: false,
            pos: None,
            fps: 0,
            next_frame: start,
            inside: false,
            moved_at: 0.0,
            exact: false,
            backend: "none".into(),
            hover: false,
            op_from: 1.0,
            op_to: 1.0,
            op_at: -1e9,
            last_cur: None,
            dom_pos: None,
            cursor: (0.0, 0.0),
            ctrl: false,
            drag_from: None,
            shown_at: None,
        }
    }

    fn now(&self) -> f64 {
        1000.0 + self.start.elapsed().as_secs_f64() * 1000.0
    }

    fn opacity(&self, t: f64) -> f32 {
        let k = overlay::ease(((t - self.op_at) / 180.0).clamp(0.0, 1.0) as f32);
        self.op_from + (self.op_to - self.op_from) * k
    }
    fn target_opacity(&self) -> f32 {
        self.look.as_ref().map_or(1.0, |l| if self.hover { l.hover_opacity } else { l.opacity })
    }
    fn update_opacity(&mut self) {
        let t = self.now();
        let to = self.target_opacity();
        if (to - self.op_to).abs() > 1e-4 {
            self.op_from = self.opacity(t);
            self.op_to = to;
            self.op_at = t;
            self.kick();
        }
    }
    fn refresh_hover(&mut self) {
        let fresh = self.exact || self.backend == "evdev" || self.now() - self.moved_at < HOVER_HOLD;
        let h = self.inside && fresh;
        if h != self.hover {
            self.hover = h;
            self.update_opacity();
        }
    }
    fn touch(&mut self, v: bool) {
        self.inside = v;
        self.moved_at = self.now();
        self.refresh_hover();
    }

    /// Input during low-power mode: redraw immediately.
    fn kick(&mut self) {
        self.next_frame = Instant::now();
        if let Some(gs) = &self.gs {
            if self.visible {
                gs.window.request_redraw();
            }
        }
    }

    fn report_rect(&self) {
        let Some(gs) = &self.gs else { return };
        if !self.visible {
            return;
        }
        if let Ok(p) = gs.window.outer_position() {
            let s = gs.window.inner_size();
            send(json!({ "t": "rect", "x": p.x, "y": p.y, "w": s.width, "h": s.height, "k": gs.window.scale_factor() }));
        }
    }

    fn apply_look(&mut self, l: Look) {
        let old = self.look.clone();
        let changed = |f: &dyn Fn(&Look) -> bool| old.as_ref().map_or(true, |o| f(o));
        if changed(&|o| o.coat != l.coat || o.custom != l.custom) {
            let c = if l.coat == "custom" {
                coats::custom(&l.custom.0, &l.custom.1, &l.custom.2)
            } else {
                coats::coats().into_iter().find(|c| c.id == l.coat).unwrap_or_else(|| coats::coats().remove(0))
            };
            self.cat.set_coat(c);
        }
        if changed(&|o| o.phones != l.phones) {
            self.cat.set_phones(&l.phones);
        }
        self.cat.outline_on = l.outline;
        self.cat.outline_color = scene::hex(&l.outline_color);
        self.cat.outline_width = l.outline_width.clamp(0.5, 6.0);
        if let Some(gs) = &self.gs {
            if changed(&|o| (o.scale - l.scale).abs() > 1e-6) {
                let size = LogicalSize::new(BASE_W * l.scale, BASE_H * l.scale);
                gs.window.set_min_inner_size(Some(size));
                gs.window.set_max_inner_size(Some(size));
                let _ = gs.window.request_inner_size(size);
            }
            if changed(&|o| o.click_through != l.click_through) {
                let _ = gs.window.set_cursor_hittest(!l.click_through);
            }
            if changed(&|o| o.layer != l.layer) {
                gs.window.set_window_level(if l.layer == "desktop" { WindowLevel::AlwaysOnBottom } else { WindowLevel::AlwaysOnTop });
            }
        }
        self.look = Some(l);
        self.update_opacity();
        self.kick();
    }

    fn set_visible(&mut self, on: bool) {
        self.visible = on;
        let Some(gs) = &self.gs else { return };
        if on {
            if let Some((x, y)) = self.pos {
                // Mutter centers a new window unless its position is marked as user-specified
                #[cfg(target_os = "linux")]
                x11_user_position(&gs.window, x, y);
                gs.window.set_outer_position(PhysicalPosition::new(x, y));
            }
            gs.window.set_visible(true);
            // Mutter ignores a position set before the window is shown and places it itself, so set it again afterwards
            if let Some((x, y)) = self.pos {
                gs.window.set_outer_position(PhysicalPosition::new(x, y));
            }
            self.shown_at = Some(Instant::now());
            if let Some(l) = &self.look {
                // some window managers reset "always on top" after showing, so restore it
                gs.window.set_window_level(if l.layer == "desktop" { WindowLevel::AlwaysOnBottom } else { WindowLevel::AlwaysOnTop });
                let _ = gs.window.set_cursor_hittest(!l.click_through);
            }
            #[cfg(target_os = "linux")]
            x11_extras(&gs.window);
            self.shown_once = true;
            let t = self.now();
            self.cat.reset_clock(t);
            self.report_rect();
            self.kick();
        } else {
            gs.window.set_visible(false);
        }
    }

    fn handle(&mut self, m: Value) {
        if self.gs.is_none() {
            self.pending.push(m);
            return;
        }
        let t = self.now();
        match m.get("t").and_then(|v| v.as_str()).unwrap_or("") {
            "settings" => {
                if let Some(s) = m.get("s") {
                    self.apply_look(Look::from(s));
                }
            }
            "visible" => self.set_visible(m.get("on").and_then(|v| v.as_bool()).unwrap_or(true)),
            "pos" => {
                let (x, y) = (m["x"].as_i64().unwrap_or(0) as i32, m["y"].as_i64().unwrap_or(0) as i32);
                self.pos = Some((x, y));
                if let Some(gs) = &self.gs {
                    gs.window.set_outer_position(PhysicalPosition::new(x, y));
                }
            }
            "cursor" => {
                let (x, y) = (m["x"].as_f64().unwrap_or(0.0), m["y"].as_f64().unwrap_or(0.0));
                self.cat.pointer(Some((x as f32, y as f32)), t);
                let (sx, sy) = (m["sx"].as_f64().unwrap_or(0.0), m["sy"].as_f64().unwrap_or(0.0));
                if let Some((lx, ly)) = self.last_cur {
                    self.cat.mouse_moved((sx - lx) as f32, (sy - ly) as f32, t);
                }
                self.last_cur = Some((sx, sy));
                self.exact = m["exact"].as_bool().unwrap_or(false);
                self.touch(m["inside"].as_bool().unwrap_or(false));
                self.kick();
            }
            "input" => {
                let ev = &m["ev"];
                match ev["kind"].as_str().unwrap_or("") {
                    "key" => {
                        let code = ev["code"].as_str().unwrap_or("");
                        if ev["down"].as_bool().unwrap_or(false) {
                            self.cat.key_down(code, ev["text"].as_str().filter(|s| !s.is_empty()), t);
                        } else {
                            self.cat.key_up(code, t);
                        }
                    }
                    "button" => self.cat.mouse_button(ev["down"].as_bool().unwrap_or(false), t),
                    "wheel" => self.cat.wheel(ev["dir"].as_i64().unwrap_or(0) as i32, t),
                    _ => {}
                }
                self.kick();
            }
            "action" => {
                match m["name"].as_str().unwrap_or("") {
                    "sleep" => self.cat.sleep(t),
                    a => self.cat.act(a, t),
                }
                self.kick();
            }
            "music" => {
                if std::env::var_os("MURCHYK_DEBUG").is_some() {
                    eprintln!("cat: music {m}");
                }
                self.cat.music(m["on"].as_bool().unwrap_or(false), m["level"].as_f64().unwrap_or(0.0) as f32);
                self.kick();
            }
            "backend" => {
                self.backend = m["name"].as_str().unwrap_or("none").to_string();
                self.refresh_hover();
            }
            _ => {}
        }
    }

    fn create_window(&mut self, el: &ActiveEventLoop) -> Result<(), Box<dyn std::error::Error>> {
        let scale = self.look.as_ref().map_or(1.0, |l| l.scale);
        let size = LogicalSize::new(BASE_W * scale, BASE_H * scale);
        #[allow(unused_mut)]
        let mut attrs = Window::default_attributes()
            .with_title("Murchyk")
            .with_transparent(true)
            .with_decorations(false)
            .with_resizable(false)
            .with_visible(false)
            .with_active(false)
            .with_inner_size(size)
            .with_min_inner_size(size)
            .with_max_inner_size(size)
            .with_window_level(WindowLevel::AlwaysOnTop);
        #[cfg(target_os = "linux")]
        {
            use winit::platform::x11::WindowAttributesExtX11;
            attrs = attrs.with_name("murchyk", "Murchyk");
        }
        #[cfg(windows)]
        {
            use winit::platform::windows::WindowAttributesExtWindows;
            attrs = attrs.with_skip_taskbar(true);
        }
        let pick = |configs: Box<dyn Iterator<Item = Config> + '_>| {
            configs
                .max_by_key(|c| (c.supports_transparency().unwrap_or(false) as u8, (c.num_samples() == 4) as u8, c.num_samples().min(4)))
                .expect("no OpenGL config available")
        };
        // all configs with alpha and depth; the best is transparent with 4× MSAA
        #[allow(unused_mut)]
        let mut template = ConfigTemplateBuilder::new().with_alpha_size(8).with_depth_size(24);
        // macOS (CGL): a transparent background is enabled only by this flag (kCGLCPSurfaceOpacity = 0);
        // on Linux it filters out every MSAA config, so there `pick` chooses a transparent one
        #[cfg(target_os = "macos")]
        {
            template = template.with_transparency(true);
        }
        let (window, config) = DisplayBuilder::new().with_preference(glutin_winit::ApiPreference::PreferEgl).with_window_attributes(Some(attrs)).build(el, template, pick)?;
        let window = window.ok_or("no window")?;
        let raw = window.window_handle().ok().map(|h| h.as_raw());
        let display = config.display();
        let core = ContextAttributesBuilder::new().with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3)))).with_profile(GlProfile::Core).build(raw);
        let es = ContextAttributesBuilder::new().with_context_api(ContextApi::Gles(Some(Version::new(3, 0)))).build(raw);
        let (ctx, is_es) = match unsafe { display.create_context(&config, &core) } {
            Ok(c) => (c, false),
            Err(_) => (unsafe { display.create_context(&config, &es)? }, true),
        };
        let sattrs = window.build_surface_attributes(Default::default())?;
        let surface = unsafe { display.create_window_surface(&config, &sattrs)? };
        let context = ctx.make_current(&surface)?;
        let _ = surface.set_swap_interval(&context, SwapInterval::Wait(NonZeroU32::new(1).unwrap()));
        let glc = unsafe { glow::Context::from_loader_function_cstr(|s| display.get_proc_address(s)) };
        if debug() {
            eprintln!("cat: GL config samples={} transparency={:?} es={is_es}", config.num_samples(), config.supports_transparency());
        }
        window.set_cursor(CursorIcon::Grab);
        #[cfg(target_os = "linux")]
        x11_no_focus(&window);
        self.gs = Some(GlState { window, surface, context, gl: gl::Gl::new(glc, is_es) });
        Ok(())
    }

    fn draw(&mut self) {
        if !self.visible {
            return;
        }
        let t = self.now();
        self.refresh_hover();
        let Some(gs) = &mut self.gs else { return };
        // the window manager may move the window after it is shown without sending Moved, so we watch it ourselves
        if let (Some(at), Some((x, y))) = (self.shown_at, self.pos) {
            if at.elapsed() < Duration::from_millis(1500) {
                if let Ok(p) = gs.window.outer_position() {
                    if (p.x, p.y) != (x, y) {
                        gs.window.set_outer_position(PhysicalPosition::new(x, y));
                    }
                }
            }
        }
        let size = gs.window.inner_size();
        let dpr = gs.window.scale_factor() as f32;
        self.cat.w = size.width as f32 / dpr;
        self.cat.h = size.height as f32 / dpr;
        let fps = self.cat.frame(t);
        let op = {
            let k = overlay::ease(((t - self.op_at) / 180.0).clamp(0.0, 1.0) as f32);
            self.op_from + (self.op_to - self.op_from) * k
        };
        gs.gl.render(&mut self.cat, size.width as i32, size.height as i32, dpr, op);
        let _ = gs.surface.swap_buffers(&gs.context);
        let fading = t - self.op_at < 200.0;
        let fps = if fading { 0 } else { fps };
        if fps == 0 {
            gs.window.request_redraw();
        }
        let spent = ((self.now() - t) / 1000.0).min(0.05);
        self.fps = fps;
        self.next_frame = if fps == 0 { Instant::now() } else { Instant::now() + Duration::from_secs_f64((1.0 / fps as f64 - spent).max(0.0)) };
    }
}

fn seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}

/// X11: the cat window never takes focus (neither when first shown nor after a fullscreen app).
#[cfg(target_os = "linux")]
fn x11_no_focus(w: &Window) {
    use raw_window_handle::RawWindowHandle;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, PropMode};
    use x11rb::wrapper::ConnectionExt as _;
    let id = match w.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Xlib(h)) => h.window as u32,
        Ok(RawWindowHandle::Xcb(h)) => h.window.get(),
        _ => return,
    };
    let Ok((conn, _)) = x11rb::connect(None) else { return };
    let atom = |n: &str| conn.intern_atom(false, n.as_bytes()).ok().and_then(|c| c.reply().ok()).map(|r| r.atom).unwrap_or(0);
    // WM_HINTS: flags = InputHint, input = False
    let hints: [u32; 9] = [1, 0, 0, 0, 0, 0, 0, 0, 0];
    let _ = conn.change_property32(PropMode::REPLACE, id, AtomEnum::WM_HINTS, AtomEnum::WM_HINTS, &hints);
    // _NET_WM_USER_TIME = 0: do not activate on show
    let _ = conn.change_property32(PropMode::REPLACE, id, atom("_NET_WM_USER_TIME"), AtomEnum::CARDINAL, &[0]);
    let _ = conn.flush();
}

/// X11: mark the position as user-specified (USPosition) so the window manager
/// places the window exactly there instead of by its own rule (Mutter: centered).
#[cfg(target_os = "linux")]
fn x11_user_position(w: &Window, x: i32, y: i32) {
    use raw_window_handle::RawWindowHandle;
    use x11rb::connection::Connection;
    use x11rb::properties::{WmSizeHints, WmSizeHintsSpecification};
    let id = match w.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Xlib(h)) => h.window as u32,
        Ok(RawWindowHandle::Xcb(h)) => h.window.get(),
        _ => return,
    };
    let Ok((conn, _)) = x11rb::connect(None) else { return };
    let mut hints = WmSizeHints::get_normal_hints(&conn, id).ok().and_then(|c| c.reply().ok()).flatten().unwrap_or_default();
    hints.position = Some((WmSizeHintsSpecification::UserSpecified, x, y));
    let _ = hints.set_normal_hints(&conn, id);
    let _ = conn.flush();
}

/// X11: hide from the taskbar and window switcher, and show on all workspaces.
#[cfg(target_os = "linux")]
fn x11_extras(w: &Window) {
    use raw_window_handle::RawWindowHandle;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask};
    let id = match w.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Xlib(h)) => h.window as u32,
        Ok(RawWindowHandle::Xcb(h)) => h.window.get(),
        _ => return,
    };
    let Ok((conn, screen)) = x11rb::connect(None) else { return };
    let root = conn.setup().roots[screen].root;
    let atom = |n: &str| conn.intern_atom(false, n.as_bytes()).ok().and_then(|c| c.reply().ok()).map(|r| r.atom).unwrap_or(0);
    let state = atom("_NET_WM_STATE");
    for (a, b) in [("_NET_WM_STATE_SKIP_TASKBAR", "_NET_WM_STATE_SKIP_PAGER"), ("_NET_WM_STATE_STICKY", "")] {
        let (a, b) = (atom(a), if b.is_empty() { 0 } else { atom(b) });
        let ev = ClientMessageEvent::new(32, id, state, [1, a, b, 1, 0]);
        let _ = conn.send_event(false, root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, ev);
    }
    // on all workspaces
    let desk = atom("_NET_WM_DESKTOP");
    let ev = ClientMessageEvent::new(32, id, desk, [0xFFFF_FFFF, 1, 0, 0, 0]);
    let _ = conn.send_event(false, root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, ev);
    let _ = AtomEnum::ATOM;
    let _ = conn.flush();
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gs.is_some() {
            return;
        }
        if let Err(e) = self.create_window(el) {
            eprintln!("murchyk-cat: failed to create OpenGL window: {e}");
            el.exit();
            return;
        }
        let pending = std::mem::take(&mut self.pending);
        for m in pending {
            self.handle(m);
        }
        send(json!({ "t": "ready" }));
    }

    fn new_events(&mut self, _el: &ActiveEventLoop, cause: StartCause) {
        if let StartCause::ResumeTimeReached { .. } = cause {
            if let Some(gs) = &self.gs {
                if self.visible {
                    gs.window.request_redraw();
                }
            }
        }
    }

    fn user_event(&mut self, el: &ActiveEventLoop, e: UserEvent) {
        match e {
            UserEvent::Msg(m) => self.handle(m),
            UserEvent::Quit => el.exit(),
        }
    }

    fn window_event(&mut self, _el: &ActiveEventLoop, _id: WindowId, e: WindowEvent) {
        let t = self.now();
        match e {
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::Resized(s) => {
                if let Some(gs) = &self.gs {
                    if let (Some(w), Some(h)) = (NonZeroU32::new(s.width), NonZeroU32::new(s.height)) {
                        gs.surface.resize(&gs.context, w, h);
                    }
                }
                self.report_rect();
                self.kick();
            }
            WindowEvent::Moved(p) => {
                // right after showing, the window manager may have moved the window, so put it back
                if let (Some(at), Some((x, y)), Some(gs)) = (self.shown_at, self.pos, &self.gs) {
                    if at.elapsed() < Duration::from_millis(1500) && (p.x, p.y) != (x, y) {
                        gs.window.set_outer_position(PhysicalPosition::new(x, y));
                        return;
                    }
                }
                self.pos = Some((p.x, p.y));
                self.report_rect();
            }
            WindowEvent::CloseRequested => send(json!({ "t": "hide" })),
            WindowEvent::ModifiersChanged(m) => self.ctrl = m.state().control_key(),
            WindowEvent::Focused(false) => {
                self.drag_from = None;
                self.cat.release_virtual(t);
                self.cat.pet(false, t);
            }
            WindowEvent::CursorMoved { position, .. } => {
                let Some(gs) = &self.gs else { return };
                let k = gs.window.scale_factor();
                self.cursor = ((position.x / k) as f32, (position.y / k) as f32);
                // drag only once the held button has moved: if dragging starts on a short
                // click, under XWayland/GNOME the window "sticks" to the cursor until the next click
                if let Some((fx, fy)) = self.drag_from {
                    if (self.cursor.0 - fx).hypot(self.cursor.1 - fy) > 4.0 {
                        self.drag_from = None;
                        self.shown_at = None;
                        let _ = gs.window.drag_window();
                    }
                }
                // treat it as movement only when the cursor's screen coordinates changed
                let wp = gs.window.inner_position().map(|p| (p.x as f64, p.y as f64)).unwrap_or((0.0, 0.0));
                let sp = (wp.0 + position.x, wp.1 + position.y);
                if self.dom_pos != Some(sp) {
                    self.dom_pos = Some(sp);
                    self.touch(true);
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.drag_from = None;
                self.touch(false);
            }
            WindowEvent::MouseInput { state, button, .. } => match (button, state) {
                (MouseButton::Left, ElementState::Pressed) => {
                    let (x, y) = self.cursor;
                    if self.cat.hit_test(x, y) == Some("head") {
                        self.cat.pet(true, t);
                    } else if !self.cat.press_at(x, y, t) {
                        self.drag_from = Some((x, y));
                    }
                    self.kick();
                }
                (MouseButton::Left, ElementState::Released) => {
                    self.drag_from = None;
                    self.cat.release_virtual(t);
                    self.cat.pet(false, t);
                    self.kick();
                }
                (MouseButton::Right, ElementState::Pressed) => send(json!({ "t": "openSettings" })),
                _ => {}
            },
            WindowEvent::MouseWheel { delta, .. } => {
                if !self.ctrl {
                    return;
                }
                let Some(l) = &self.look else { return };
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y as f64,
                    MouseScrollDelta::PixelDelta(p) => p.y,
                };
                if dy == 0.0 {
                    return;
                }
                let s = (l.scale * if dy > 0.0 { 1.1 } else { 1.0 / 1.1 }).clamp(0.2, 3.0);
                send(json!({ "t": "scale", "v": (s * 100.0).round() / 100.0 }));
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if !self.visible {
            el.set_control_flow(ControlFlow::Wait);
        } else if self.fps == 0 {
            el.set_control_flow(ControlFlow::Wait); // frames are driven by request_redraw + vsync
        } else {
            el.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
        }
    }
}

/// Entry point of the cat process (`murchyk --cat-renderer`).
pub fn run_renderer() {
    #[allow(unused_mut)]
    let mut b = EventLoop::<UserEvent>::with_user_event();
    #[cfg(target_os = "linux")]
    if std::env::var_os("MURCHYK_WAYLAND").is_none() {
        use winit::platform::x11::EventLoopBuilderExtX11;
        b.with_x11();
    }
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        b.with_activation_policy(ActivationPolicy::Accessory);
    }
    let el = match b.build() {
        Ok(el) => el,
        Err(e) => {
            eprintln!("murchyk-cat: {e}");
            std::process::exit(1);
        }
    };
    let proxy: EventLoopProxy<UserEvent> = el.create_proxy();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                if proxy.send_event(UserEvent::Msg(v)).is_err() {
                    return;
                }
            }
        }
        // the main process has exited, so the cat exits too
        let _ = proxy.send_event(UserEvent::Quit);
    });
    let mut app = App::new();
    let _ = el.run_app(&mut app);
}

/* ---------- Snapshot mode: render frames from a script into PNGs ---------- */

struct Snap {
    script: Value,
    outdir: std::path::PathBuf,
    done: bool,
}

impl ApplicationHandler for Snap {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.done {
            return;
        }
        self.done = true;
        let s = &self.script;
        let (w, h) = (s["w"].as_f64().unwrap_or(300.0), s["h"].as_f64().unwrap_or(312.0));
        let dpr = s["dpr"].as_f64().unwrap_or(1.0) as f32;
        let mut app = App::new();
        app.cat = Cat::new(1000.0, s["sleepMs"].as_f64().unwrap_or(25000.0), s["zoom"].as_f64().unwrap_or(1.0) as f32, s["seed"].as_u64().unwrap_or(1));
        if let Err(e) = app.create_window(el) {
            eprintln!("snapshot: {e}");
            el.exit();
            return;
        }
        let gs = app.gs.as_mut().unwrap();
        let _ = gs.window.request_inner_size(PhysicalSize::new(1, 1));
        let (pw, ph) = ((w * dpr as f64).round() as i32, (h * dpr as f64).round() as i32);
        gs.gl.set_offscreen(pw, ph);
        let cat = &mut app.cat;
        cat.w = w as f32;
        cat.h = h as f32;
        let step = s["frameMs"].as_f64().unwrap_or(16.0);
        let mut t = 1000.0;
        for st in s["steps"].as_array().cloned().unwrap_or_default() {
            let at = 1000.0 + st["at"].as_f64().unwrap_or(0.0);
            while t + step <= at + 1e-9 {
                t += step;
                cat.frame(t);
            }
            for c in st["calls"].as_array().cloned().unwrap_or_default() {
                let c = c.as_array().cloned().unwrap_or_default();
                let n = c.first().and_then(|v| v.as_str()).unwrap_or("");
                let a = |i: usize| c.get(i).cloned().unwrap_or(Value::Null);
                match n {
                    "keyDown" => cat.key_down(a(1).as_str().unwrap_or(""), a(2).as_str(), t),
                    "keyUp" => cat.key_up(a(1).as_str().unwrap_or(""), t),
                    "pointer" => cat.pointer(a(1).as_f64().map(|x| (x as f32, a(2).as_f64().unwrap_or(0.0) as f32)), t),
                    "mouseMoved" => cat.mouse_moved(a(1).as_f64().unwrap_or(0.0) as f32, a(2).as_f64().unwrap_or(0.0) as f32, t),
                    "mouseButton" => cat.mouse_button(a(1).as_bool().unwrap_or(false), t),
                    "wheel" => cat.wheel(a(1).as_i64().unwrap_or(0) as i32, t),
                    "pet" => cat.pet(a(1).as_bool().unwrap_or(false), t),
                    "act" => cat.act(a(1).as_str().unwrap_or(""), t),
                    "sleep" => cat.sleep(t),
                    "wake" => cat.wake(t),
                    "setPhones" => cat.set_phones(a(1).as_str().unwrap_or("")),
                    "music" => cat.music(a(1).as_bool().unwrap_or(false), a(2).as_f64().unwrap_or(0.0) as f32),
                    "setCoat" => {
                        let id = a(1).as_str().unwrap_or("tuxedo").to_string();
                        cat.set_coat(coats::coats().into_iter().find(|c| c.id == id).unwrap());
                    }
                    "setOutline" => {
                        let o = a(1);
                        if let Some(on) = o["on"].as_bool() {
                            cat.outline_on = on;
                        }
                        if let Some(c) = o["color"].as_str() {
                            cat.outline_color = scene::hex(c);
                        }
                        if let Some(w) = o["width"].as_f64() {
                            cat.outline_width = (w as f32).clamp(0.5, 6.0);
                        }
                    }
                    _ => eprintln!("snapshot: unknown call {n}"),
                }
            }
            if let Some(name) = st["shot"].as_str() {
                t += step;
                cat.frame(t);
                let gs = app.gs.as_mut().unwrap();
                gs.gl.render(cat, pw, ph, dpr, 1.0);
                let px = gs.gl.read_offscreen(pw, ph);
                let bg = st["bg"].as_str().or(s["bg"].as_str()).map(scene::hex);
                let mut pm = tiny_skia::Pixmap::new(pw as u32, ph as u32).unwrap();
                let d = pm.data_mut();
                for i in 0..(pw * ph) as usize {
                    let a = px[i * 4 + 3] as f32 / 255.0;
                    for c in 0..3 {
                        let v = px[i * 4 + c] as f32 / 255.0;
                        let out = match bg { Some(b) => v + b[c] * (1.0 - a), None => v };
                        d[i * 4 + c] = (out * 255.0).round().min(255.0) as u8;
                    }
                    d[i * 4 + 3] = if bg.is_some() { 255 } else { px[i * 4 + 3] };
                }
                let path = self.outdir.join(format!("{name}.png"));
                if let Err(e) = pm.save_png(&path) {
                    eprintln!("snapshot: {e}");
                }
                println!("{}", path.display());
            }
        }
        el.exit();
    }
    fn window_event(&mut self, _el: &ActiveEventLoop, _id: WindowId, _e: WindowEvent) {}
}

/// `murchyk --cat-snapshot script.json outdir`
pub fn run_snapshot(script: &str, outdir: &str) {
    let script: Value = serde_json::from_str(&std::fs::read_to_string(script).expect("script")).expect("json");
    #[allow(unused_mut)]
    let mut b = EventLoop::builder();
    #[cfg(target_os = "linux")]
    {
        use winit::platform::x11::EventLoopBuilderExtX11;
        b.with_x11();
    }
    let el = b.build().expect("event loop");
    let mut s = Snap { script, outdir: outdir.into(), done: false };
    let _ = el.run_app(&mut s);
}
