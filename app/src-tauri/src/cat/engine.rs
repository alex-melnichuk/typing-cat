//! The cat: scene, state and animation. A line-by-line port of ui/cat-engine.js (the same engine the website uses).
//! Time is in milliseconds (like performance.now()); geometry uses f32.

use super::coats::{self, Coat};
use super::phones as phone_models;
use super::geom::{self, lerp, smooth, CatmullRom3, CrType, Curve, Geo, Profile, QuadBezier3};
use super::scene::{hex, MatId, MeshId, NodeId, Scene, Side};
use glam::{Mat4, Vec2, Vec3, Vec4};
use std::collections::HashMap;
use std::f32::consts::PI;

/* ---------- Proportions ---------- */
#[allow(dead_code)]
struct Prop {
    head_size: f32, head_w: f32, head_h: f32, head_y: f32, neck_w: f32, ear_size: f32, ear_spread: f32,
    eye_size: f32, eye_spread: f32, eye_y: f32, eye_tilt: f32, body_w: f32, body_h: f32, leg_thick: f32, leg_gap: f32,
    foot_size: f32, tail_thick: f32, shoulder_w: f32, whisk_y: f32,
}
const P: Prop = Prop {
    head_size: 0.86, head_w: 0.94, head_h: 1.01, head_y: 0.02, neck_w: 1.31, ear_size: 0.86, ear_spread: 0.95,
    eye_size: 1.2, eye_spread: 0.9, eye_y: 0.31, eye_tilt: -0.08, body_w: 0.86, body_h: 0.98, leg_thick: 0.97, leg_gap: 1.0,
    foot_size: 0.89, tail_thick: 0.73, shoulder_w: 1.15, whisk_y: 0.08,
};

const U: f32 = 0.18;
const Z0: f32 = 0.92;
const KX: f32 = 0.2825;
const ROWS: [&[(&str, f32, &str)]; 5] = [
    &[("Backquote",1.,"`"),("Digit1",1.,"1"),("Digit2",1.,"2"),("Digit3",1.,"3"),("Digit4",1.,"4"),("Digit5",1.,"5"),("Digit6",1.,"6"),("Digit7",1.,"7"),("Digit8",1.,"8"),("Digit9",1.,"9"),("Digit0",1.,"0"),("Minus",1.,"-"),("Equal",1.,"="),("Backspace",2.,"⌫")],
    &[("Tab",1.5,"⇥"),("KeyQ",1.,"Q"),("KeyW",1.,"W"),("KeyE",1.,"E"),("KeyR",1.,"R"),("KeyT",1.,"T"),("KeyY",1.,"Y"),("KeyU",1.,"U"),("KeyI",1.,"I"),("KeyO",1.,"O"),("KeyP",1.,"P"),("BracketLeft",1.,"["),("BracketRight",1.,"]"),("Backslash",1.5,"\\")],
    &[("CapsLock",1.75,"⇪"),("KeyA",1.,"A"),("KeyS",1.,"S"),("KeyD",1.,"D"),("KeyF",1.,"F"),("KeyG",1.,"G"),("KeyH",1.,"H"),("KeyJ",1.,"J"),("KeyK",1.,"K"),("KeyL",1.,"L"),("Semicolon",1.,";"),("Quote",1.,"'"),("Enter",2.25,"⏎")],
    &[("ShiftLeft",2.25,"⇧"),("KeyZ",1.,"Z"),("KeyX",1.,"X"),("KeyC",1.,"C"),("KeyV",1.,"V"),("KeyB",1.,"B"),("KeyN",1.,"N"),("KeyM",1.,"M"),("Comma",1.,","),("Period",1.,"."),("Slash",1.,"/"),("ShiftRight",2.75,"⇧")],
    &[("ControlLeft",1.25,"Ctrl"),("AltLeft",1.25,"Alt"),("MetaLeft",1.25,"⌘"),("Space",7.5,"Space"),("MetaRight",1.25,"⌘"),("AltRight",1.25,"Alt"),("ControlRight",1.25,"Ctrl")],
];
const CAT_LEFT: [&str; 33] = ["Escape","F1","F2","F3","F4","F5","Backquote","Digit1","Digit2","Digit3","Digit4","Digit5","Tab","KeyQ","KeyW","KeyE","KeyR","KeyT","CapsLock","KeyA","KeyS","KeyD","KeyF","KeyG","ShiftLeft","KeyZ","KeyX","KeyC","KeyV","KeyB","ControlLeft","AltLeft","MetaLeft"];

const HA: [f32; 3] = [0.86, 0.66, 0.7];
const RINGS: usize = 6;
const SEGS: usize = 32;
const TS: usize = 48;
const TR: usize = 14;
const TCAP: usize = 5;
const TROWS: usize = TS + 1 + TCAP;
const STRIKE_UP: f64 = 30.0;
const STRIKE_DOWN: f64 = 46.0;
const STRIKE: f64 = STRIKE_UP + STRIKE_DOWN;
/// music: level from which it counts as loud; sway tempo in ms per beat (108 bpm)
const LOUD: f32 = 0.5;
const BEAT_MS: f32 = 556.0;
/// seconds to put the headphones on or take them off
const PHONES_S: f32 = 0.9;

fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/* ---------- Materials ---------- */
struct Mats {
    fur: MatId, body: MatId, head: MatId, ear: MatId, inner: MatId, tail: MatId, leg: MatId, patch: MatId,
    line: MatId, eye: MatId, pupil: MatId, shut: MatId, whisker: MatId, whisker_out: MatId, paw: [MatId; 2],
}

struct Key {
    code: &'static str,
    label: &'static str,
    node: NodeId,
    mat: MatId,
    base: Vec3,
    x: f32,
    z: f32,
    down: bool,
    glow: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode { Rest, Key, Up, Mouse, Lick }

struct Paw {
    rim: usize,  // geometries
    core: usize,
    cap: NodeId,
    foot: NodeId,
    foot_rim: NodeId,
    pos: Vec3,
    from: Vec3,
    to: Vec3,
    tap_at: f64,
    landed: bool,
    key: Option<usize>,
    text: String,
    held: bool,
    mode: Mode,
}

struct Eye { s: f32, iris: MeshId, iris_geo: usize, pupil_geo: usize, pupil_node: NodeId }

pub struct Chip {
    pub text: String,
    key: usize,
    code: &'static str,
    born: f64,
    gone: f64,
}

/// What to draw on top of the scene (in window CSS pixels).
pub enum Overlay {
    /// key-label chip: bottom center at (x, y)
    Chip { text: String, x: f32, y: f32, opacity: f32 },
    /// heart: top-left corner of the row at (x, y)
    Heart { x: f32, y: f32, opacity: f32 },
    /// "Z Z Z": top-left corner at (x, y); since = ms since it appeared
    Zzz { x: f32, y: f32, since: f64 },
}

struct Heart { x: f32, y: f32, born: f64 }

#[derive(Default)]
struct St {
    last: f64, last_key: f64, last_mouse: f64, last_input: f64, sleep_at: f64,
    down: Vec<(&'static str, usize)>, last_side: usize, fwd: f32, fwd_goal: f32, sx: f32, mouse_lean: f32, turn: f32, nod: f32, tilt: f32, lid: f32,
    blink_at: f64, blink_until: f64, gaze_x: f32, gaze_y: f32, pointer: Option<Vec2>, pointer_at: f64, phase: f32,
    mouse_down: bool, wig_x: f32, wig_z: f32, last_wheel: f64, wheel_at: f64, wheel_dir: f32, pet: bool, pet_until: f64,
    tail_down: f32, pupil: f32, thump: f32, chips: Vec<Chip>, ear_at: f64, act: Option<&'static str>, act_forced: bool, act_at: f64, act_until: f64, next_act: f64,
    music: bool, music_level: f32, hp: f32, ph: f32, dance: f32, sway_ph: f32,
}

/// Random number generator (Math.random). In test mode it is the same LCG that gets injected into the browser.
pub struct Rng(u64);
impl Rng {
    pub fn next(&mut self) -> f64 {
        // LCG (as in Numerical Recipes), result in [0, 1)
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + self.next() * (b - a)
    }
}

pub struct Camera {
    pub pos: Vec3,
    pub target: Vec3,
    pub fov: f32,
    pub aspect: f32,
}
impl Camera {
    /// Matrix4.lookAt + inverse (like the three.js camera)
    pub fn view(&self) -> Mat4 {
        let z = (self.pos - self.target).normalize();
        let x = Vec3::Y.cross(z).normalize();
        let y = z.cross(x);
        Mat4::from_cols(
            Vec4::new(x.x, y.x, z.x, 0.0),
            Vec4::new(x.y, y.y, z.y, 0.0),
            Vec4::new(x.z, y.z, z.z, 0.0),
            Vec4::new(-x.dot(self.pos), -y.dot(self.pos), -z.dot(self.pos), 1.0),
        )
    }
    /// PerspectiveCamera.updateProjectionMatrix (near 0.1, far 100)
    pub fn proj(&self) -> Mat4 {
        let (n, f) = (0.1_f32, 100.0_f32);
        let k = 1.0 / (self.fov.to_radians() / 2.0).tan();
        Mat4::from_cols(
            Vec4::new(k / self.aspect, 0.0, 0.0, 0.0),
            Vec4::new(0.0, k, 0.0, 0.0),
            Vec4::new(0.0, 0.0, (f + n) / (n - f), -1.0),
            Vec4::new(0.0, 0.0, 2.0 * f * n / (n - f), 0.0),
        )
    }
    pub fn view_proj(&self) -> Mat4 {
        self.proj() * self.view()
    }
}

pub struct Cat {
    pub sc: Scene,
    m: Mats,
    pub cam: Camera,
    zoom: f32,
    sleep_ms: f64,
    keys: Vec<Key>,
    key_of: HashMap<&'static str, usize>,
    typed: HashMap<String, String>,
    paws: Vec<Paw>,
    st: St,
    pub rng: Rng,
    shear: NodeId,
    body_group: NodeId,
    head_anchor: NodeId,
    head: NodeId,
    ears: [NodeId; 2],
    eyes: Vec<Eye>,
    tongue: NodeId,
    phones: NodeId,
    phone_models: HashMap<String, NodeId>,
    /// every headphone material (they fade when put on and taken off)
    phone_mats: Vec<MatId>,
    tail_geo: usize,
    tail_node: NodeId,
    tail_k: f32,
    tail_curve: CatmullRom3,
    mouse: NodeId,
    m_btn_l: NodeId,
    m_wheel: NodeId,
    rim_extra: f32,
    pub coat: Coat,
    /// textures need repainting (the coat changed)
    pub tex_dirty: bool,
    pub outline_on: bool,
    pub outline_color: Vec3,
    pub outline_width: f32,
    hearts: Vec<Heart>,
    next_heart: f64,
    zzz_since: Option<f64>,
    virt_key: Option<&'static str>,
    pub overlays: Vec<Overlay>,
    /// window size in CSS pixels
    pub w: f32,
    pub h: f32,
}

const TAIL_UP: [[f32; 3]; 6] = [[0.3,0.36,-0.75],[0.82,0.2,-0.64],[1.16,0.3,-0.5],[1.3,0.58,-0.42],[1.46,0.8,-0.37],[1.66,0.87,-0.35]];
const TAIL_DOWN: [[f32; 3]; 6] = [[0.3,0.36,-0.75],[0.84,0.15,-0.62],[1.22,0.12,-0.42],[1.44,0.12,-0.1],[1.46,0.12,0.26],[1.3,0.12,0.52]];

fn shoulder(side: usize) -> Vec3 { v3(if side == 0 { -0.25 } else { 0.25 }, 1.5 * P.body_h, 0.19) }
fn rest(side: usize) -> Vec3 { v3(if side == 0 { -0.23 } else { 0.23 } * P.leg_gap, 0.11, 0.76) }
fn up(side: usize) -> Vec3 { v3(if side == 0 { -0.46 } else { 0.46 } * P.leg_gap, 1.1 * P.body_h, 0.9) }
const LEG_R: f32 = 0.16 * 0.97;
fn leg_r(u: f32) -> f32 { LEG_R * lerp(1.6, 0.8, smooth(0.0, 0.8, u)) }

fn tube_geo(colors: bool) -> Geo {
    let mut g = Geo { pos: vec![0.0; TROWS * TR * 3], ..Default::default() };
    for i in 0..TROWS - 1 {
        for j in 0..TR {
            let a = (i * TR + j) as u32;
            let b = (i * TR + (j + 1) % TR) as u32;
            g.idx.extend([a, b, a + TR as u32, b, b + TR as u32, a + TR as u32]);
        }
    }
    if colors {
        g.color = Some(vec![1.0; TROWS * TR * 3]);
    }
    g
}

fn decal_geo() -> Geo {
    let mut g = Geo { pos: vec![0.0; (1 + RINGS * SEGS) * 3], ..Default::default() };
    for j in 0..SEGS {
        g.idx.extend([0, 1 + j as u32, 1 + ((j + 1) % SEGS) as u32]);
    }
    for r in 0..RINGS - 1 {
        for j in 0..SEGS {
            let a = (1 + r * SEGS + j) as u32;
            let b = (1 + r * SEGS + (j + 1) % SEGS) as u32;
            let s = SEGS as u32;
            g.idx.extend([a, a + s, b, b, a + s, b + s]);
        }
    }
    g
}

/// shapeTube: a tube along a curve with a rounded tip.
fn shape_tube(g: &mut Geo, curve: &dyn Curve, radius: &dyn Fn(f32) -> f32, refv: Vec3) {
    let mut k = 0;
    let mut end_r = 0.0;
    for i in 0..TROWS {
        let (p, t, r);
        if i <= TS {
            let u = i as f32 / TS as f32;
            p = curve.point(u);
            t = curve.tangent(u);
            r = radius(u);
            if i == TS {
                end_r = r;
            }
        } else {
            let a = (i - TS) as f32 / TCAP as f32 * PI / 2.0;
            t = curve.tangent(1.0);
            p = curve.point(1.0) + t * (end_r * a.sin());
            r = end_r * a.cos();
        }
        let n = (refv - t * refv.dot(t)).normalize();
        let b = t.cross(n);
        for j in 0..TR {
            let a = j as f32 / TR as f32 * PI * 2.0;
            let (c, s) = (a.cos() * r, a.sin() * r);
            let q = p + n * c + b * s;
            g.pos[k * 3] = q.x;
            g.pos[k * 3 + 1] = q.y;
            g.pos[k * 3 + 2] = q.z;
            k += 1;
        }
    }
}

fn on_head(x: f32, y: f32, z: f32, off: f32) -> Vec3 {
    let k = 1.0 / ((x / HA[0]).powi(2) + (y / HA[1]).powi(2) + (z / HA[2]).powi(2)).sqrt();
    let (x, y, z) = (x * k, y * k, z * k);
    let (nx, ny, nz) = (x / HA[0].powi(2), y / HA[1].powi(2), z / HA[2].powi(2));
    let n = (nx * nx + ny * ny + nz * nz).sqrt();
    v3(x + nx / n * off, y + ny / n * off, z + nz / n * off)
}

fn place_decal(g: &mut Geo, cx: f32, cy: f32, rx: f32, ry: f32, tilt: f32, off: f32) {
    let cx = cx.clamp(-0.78, 0.78);
    let cy = cy.clamp(-0.58, 0.58);
    let cz = HA[2] * (1.0 - (cx / HA[0]).powi(2) - (cy / HA[1]).powi(2)).max(0.03).sqrt();
    let (mut ax, mut az) = (1.0_f32, -(cx / HA[0].powi(2)) / (cz / HA[2].powi(2)));
    let la = ax.hypot(az);
    ax /= la;
    az /= la;
    let (mut by, mut bz) = (1.0_f32, -(cy / HA[1].powi(2)) / (cz / HA[2].powi(2)));
    let lb = by.hypot(bz);
    by /= lb;
    bz /= lb;
    let (c, s) = (tilt.cos(), tilt.sin());
    g.set_p(0, on_head(cx, cy, cz, off));
    for r in 1..=RINGS {
        for j in 0..SEGS {
            let a = j as f32 / SEGS as f32 * PI * 2.0;
            let lx = a.cos() * rx * r as f32 / RINGS as f32;
            let ly = a.sin() * ry * r as f32 / RINGS as f32;
            let px = lx * c - ly * s;
            let py = lx * s + ly * c;
            g.set_p(1 + (r - 1) * SEGS + j, on_head(cx + ax * px, cy + by * py, cz + az * px + bz * py, off));
        }
    }
}

impl Cat {
    pub fn new(now: f64, sleep_ms: f64, zoom: f32, seed: u64) -> Self {
        let mut sc = Scene::default();
        let mat = |sc: &mut Scene, c: &str, side: Side| sc.mat(c, side);
        let m = Mats {
            fur: mat(&mut sc, "#1c1c1c", Side::Double),
            body: mat(&mut sc, "#ffffff", Side::Double),
            head: mat(&mut sc, "#ffffff", Side::Front),
            ear: mat(&mut sc, "#1c1c1c", Side::Double),
            inner: mat(&mut sc, "#1c1c1c", Side::Double),
            tail: mat(&mut sc, "#ffffff", Side::Double),
            leg: mat(&mut sc, "#ffffff", Side::Double),
            patch: mat(&mut sc, "#f8f6ef", Side::Front),
            line: mat(&mut sc, "#8b8f86", Side::Back),
            eye: mat(&mut sc, "#e1b83d", Side::Front),
            pupil: mat(&mut sc, "#131313", Side::Front),
            shut: mat(&mut sc, "#8b8f86", Side::Front),
            whisker: mat(&mut sc, "#f4f4ee", Side::Front),
            whisker_out: mat(&mut sc, "#1c1c1c", Side::Front),
            paw: [0, 0],
        };
        sc.mats[m.body].map = 1;
        sc.mats[m.head].map = 2;
        sc.mats[m.tail].vertex_colors = true;
        sc.mats[m.leg].vertex_colors = true;
        sc.mats[m.eye].poly_offset = Some((-4.0, -4.0));
        sc.mats[m.shut].poly_offset = Some((-4.0, -4.0));
        sc.mats[m.pupil].poly_offset = Some((-8.0, -8.0));

        let sphere = sc.geo(geom::sphere_full(1.0, 40, 28));
        let ellipsoid = |sc: &mut Scene, parent: Option<NodeId>, mat: MatId, s: Vec3| {
            let (_, n) = sc.mesh(parent, sphere, mat);
            sc.nodes[n].scale = s;
            n
        };

        /* keyboard */
        let board_geo = sc.geo(geom::round_box(15.0 * U + 0.2, 5.0 * U + 0.2, 0.11, 0.1));
        let board_mat = sc.mat("#22231f", Side::Front);
        let (_, board) = sc.mesh(None, board_geo, board_mat);
        sc.nodes[board].pos = v3(KX, 0.0, Z0 + 2.5 * U);
        let (plain, modc, accent) = (hex("#fbfbf3"), hex("#e3dfce"), hex("#f2b25c"));
        let mut keys = vec![];
        let mut key_of = HashMap::new();
        for (ri, row) in ROWS.iter().enumerate() {
            let mut col = 0.0;
            for &(code, w, label) in row.iter() {
                let x = KX + (7.5 - (col + w / 2.0)) * U;
                let z = Z0 + (4.0 - ri as f32 + 0.5) * U;
                let base = if code == "Enter" || code == "Backquote" {
                    accent
                } else if (w > 1.0 && code != "Space") || code.starts_with("Alt") || code.starts_with("Meta") || code.starts_with("Control") {
                    modc
                } else {
                    plain
                };
                let mut g = geom::round_box(w * U - 0.03, U - 0.03, 0.035, 0.09);
                g.translate(v3(0.0, -0.045, 0.0));
                let gi = sc.geo(g);
                let mi = sc.mat("#ffffff", Side::Front);
                sc.mats[mi].color = base;
                let (_, n) = sc.mesh(None, gi, mi);
                sc.nodes[n].pos = v3(x, 0.145, z);
                key_of.insert(code, keys.len());
                keys.push(Key { code, label, node: n, mat: mi, base, x, z, down: false, glow: 0.0 });
                col += w;
            }
        }

        /* mouse */
        let mouse_at = v3(-1.795 + KX, 0.0, 1.08);
        let mouse = sc.node(None);
        sc.nodes[mouse].pos = mouse_at;
        let mgeo = sc.geo(geom::sphere_full(0.3, 24, 16));
        let mwhite = sc.mat("#fbfbf3", Side::Front);
        let (_, mb) = sc.mesh(Some(mouse), mgeo, mwhite);
        sc.nodes[mb].scale = v3(0.7, 0.42, 1.2);
        sc.nodes[mb].pos.y = 0.1;
        let mrim_mat = sc.mat("#1c1d1a", Side::Back);
        let (_, mr) = sc.mesh(Some(mouse), mgeo, mrim_mat);
        sc.nodes[mr].scale = v3(0.77, 0.47, 1.27);
        sc.nodes[mr].pos.y = 0.1;
        let slot_geo = sc.geo(geom::boxg(0.018, 0.02, 0.16));
        let slot_mat = sc.mat("#1c1d1a", Side::Front);
        let (_, ms) = sc.mesh(Some(mouse), slot_geo, slot_mat);
        sc.nodes[ms].pos = v3(0.0, 0.215, 0.24);
        let wheel_geo = sc.geo(geom::boxg(0.04, 0.03, 0.09));
        let wheel_mat = sc.mat("#f2b25c", Side::Front);
        let (_, m_wheel) = sc.mesh(Some(mouse), wheel_geo, wheel_mat);
        sc.nodes[m_wheel].pos = v3(0.0, 0.222, 0.16);
        let btn_geo = sc.geo(geom::sphere(0.303, 16, 8, PI / 2.0, PI / 2.0, 0.0, 1.5));
        let (_, m_btn_l) = sc.mesh(Some(mouse), btn_geo, wheel_mat);
        sc.nodes[m_btn_l].scale = v3(0.7, 0.42, 1.2);
        sc.nodes[m_btn_l].pos.y = 0.1;
        sc.nodes[m_btn_l].visible = false;

        /* cat */
        let root = sc.node(None);
        sc.nodes[root].pos.z = 0.08;
        let shear = sc.node(Some(root));
        sc.nodes[shear].matrix = Some(Mat4::IDENTITY);
        let body_group = sc.node(Some(shear));

        let t_max = 2.5_f32;
        let width_p = Profile::new(&[[0.,0.86],[0.07,0.9],[0.3,1.],[0.62,1.03],[0.95,0.93],[1.3,0.75],[1.6,0.58],[1.85,0.47],[2.02,0.41],[t_max,0.37]]);
        let front_p = Profile::new(&[[0.,0.4],[0.07,0.43],[0.3,0.5],[0.6,0.54],[0.95,0.52],[1.3,0.48],[1.6,0.46],[1.9,0.42],[2.02,0.4],[t_max,0.36]]);
        let back_p = Profile::new(&[[0.,-1.14],[0.07,-1.19],[0.3,-1.32],[0.6,-1.38],[0.95,-1.24],[1.3,-1.],[1.6,-0.76],[1.9,-0.56],[2.02,-0.5],[t_max,-0.44]]);
        let body_geo = geom::parametric(
            |u, v| {
                let t = v * t_max;
                let a = u * PI * 2.0;
                let round = (1.0 - (1.0 - (t / 0.12).min(1.0)).powi(2)).sqrt();
                let top = 1.0 + 0.34 * smooth(1.72, 2.2, t);
                let s = (1.0 + (P.neck_w - 1.0) * smooth(1.15, 1.95, t)) * (1.0 + (P.shoulder_w - 1.0) * smooth(0.55, 1.4, t) * (1.0 - smooth(1.6, 2.25, t))) * top;
                let sd = 1.0 + (s / top - 1.0) * 0.3;
                let close = 1.0 - 0.8 * smooth(2.17, 2.46, t);
                let zc = (front_p.at(t) + back_p.at(t)) / 2.0;
                let zr = (front_p.at(t) - back_p.at(t)) / 2.0;
                v3(a.cos() * width_p.at(t) * s * round * close, t, zc + 0.1 * (1.0 - close) + a.sin() * zr * sd * round * close)
            },
            56,
            44,
        );
        let bg = sc.geo(body_geo);
        sc.mesh(Some(body_group), bg, m.body);
        sc.nodes[body_group].scale = v3(P.body_w, P.body_h, 1.0);

        let make_foot = |sc: &mut Scene, parent: Option<NodeId>, mat: MatId| -> (NodeId, NodeId) {
            let g = sc.node(parent);
            let rim = ellipsoid(sc, Some(g), m.line, v3(0.216, 0.118, 0.325));
            sc.nodes[rim].pos = v3(0.0, -0.012, 0.022);
            ellipsoid(sc, Some(g), mat, v3(0.2, 0.11, 0.31));
            sc.nodes[g].scale = Vec3::splat(P.foot_size);
            (g, rim)
        };
        for s in [-1.0, 1.0] {
            let (f, _) = make_foot(&mut sc, Some(root), m.patch);
            sc.nodes[f].pos = v3(s * 0.6 * P.body_w, 0.1, 0.25);
        }

        let head_anchor = sc.node(Some(shear));
        sc.nodes[head_anchor].matrix = Some(Mat4::IDENTITY);
        let head = sc.node(Some(head_anchor));
        sc.nodes[head].scale = v3(P.head_size * P.head_w, P.head_size * P.head_h, P.head_size);
        ellipsoid(&mut sc, Some(head), m.head, v3(HA[0], HA[1], HA[2]));

        // ears
        let ear_p = Profile::new(&[[0.,0.3],[0.12,0.285],[0.32,0.22],[0.48,0.13],[0.56,0.062],[0.588,0.]]);
        let lp: Vec<Vec2> = (0..29).map(|i| { let y = i as f32 / 28.0 * 0.588; Vec2::new(ear_p.at(y).max(0.0), y) }).collect();
        let ear_geo = sc.geo(geom::lathe(&lp, 32));
        let mut ears = [0; 2];
        for (k, s) in [-1.0_f32, 1.0].into_iter().enumerate() {
            let g = sc.node(Some(head));
            sc.nodes[g].pos = v3(s * 0.46 * P.ear_spread, 0.3, -0.04);
            sc.nodes[g].rot.z = -s * 0.24;
            let (_, e) = sc.mesh(Some(g), ear_geo, m.ear);
            sc.nodes[e].scale.z = 0.5;
            let (_, i) = sc.mesh(Some(g), ear_geo, m.inner);
            sc.nodes[i].scale = v3(0.72, 0.8, 0.3);
            sc.nodes[i].pos = v3(0.0, 0.04, 0.05);
            sc.nodes[g].scale = Vec3::splat(P.ear_size);
            ears[k] = g;
        }

        // eyes
        let mut eyes = vec![];
        for s in [-1.0, 1.0] {
            let ig = sc.geo(decal_geo());
            let (iris, _) = sc.mesh(Some(head), ig, m.eye);
            sc.meshes[iris].order = 3;
            let pg = sc.geo(decal_geo());
            let (pupil, pn) = sc.mesh(Some(head), pg, m.pupil);
            sc.meshes[pupil].order = 4;
            eyes.push(Eye { s, iris, iris_geo: ig, pupil_geo: pg, pupil_node: pn });
        }
        let tongue_mat = sc.mat("#f08a98", Side::Front);
        let tongue = ellipsoid(&mut sc, Some(head), tongue_mat, v3(0.06, 0.085, 0.04));
        sc.nodes[tongue].visible = false;

        // headphones: put on while music plays; each model is built the first time it is chosen (see phones.rs)
        let phones = sc.node(Some(head));
        sc.nodes[phones].visible = false;

        // whiskers
        for s in [-1.0_f32, 1.0] {
            for i in 0..3 {
                let piv = sc.node(Some(head));
                let pts = QuadBezier3 { v0: Vec3::ZERO, v1: v3(s * 0.24, 0.005, 0.0), v2: v3(s * 0.44, -0.075, 0.0) }.points(14);
                let a = geom::tube(&CatmullRom3 { points: pts[0..7].to_vec(), kind: CrType::Centripetal }, 8, 0.008, 5);
                let b = geom::tube(&CatmullRom3 { points: pts[6..].to_vec(), kind: CrType::Centripetal }, 10, 0.008, 5);
                let (ga, gb) = (sc.geo(a), sc.geo(b));
                sc.mesh(Some(piv), ga, m.whisker);
                sc.mesh(Some(piv), gb, m.whisker_out);
                let x = s * 0.4;
                let y = P.eye_y * 0.35 - 0.2 + P.whisk_y - i as f32 * 0.085;
                let z = HA[2] * (1.0 - (x / HA[0]).powi(2) - (y / HA[1]).powi(2)).max(0.03).sqrt();
                sc.nodes[piv].pos = v3(x, y, z + 0.008);
                sc.nodes[piv].rot = v3(0.0, -s * 0.52, s * (0.2 - i as f32 * 0.2));
                sc.nodes[piv].scale = Vec3::splat(0.78);
            }
        }

        // tail
        let tail_geo = sc.geo(tube_geo(true));
        let (tail_mesh, tail_node) = sc.mesh(Some(root), tail_geo, m.tail);
        sc.meshes[tail_mesh].order = 1;
        let tail_curve = CatmullRom3 { points: TAIL_UP.iter().map(|p| Vec3::from(*p)).collect(), kind: CrType::CatmullRom(0.5) };

        // front paws
        let mut paws = vec![];
        let mut paw_mats = [0; 2];
        for side in 0..2 {
            let rim = sc.geo(tube_geo(false));
            let (rm, _) = sc.mesh(None, rim, m.line);
            sc.meshes[rm].order = 1;
            let core = sc.geo(tube_geo(true));
            let (cm, _) = sc.mesh(None, core, m.leg);
            sc.meshes[cm].order = 2;
            let cap = ellipsoid(&mut sc, None, m.fur, Vec3::ONE);
            let foot_mat = sc.mat("#f8f6ef", Side::Front);
            paw_mats[side] = foot_mat;
            let (foot, foot_rim) = make_foot(&mut sc, None, foot_mat);
            paws.push(Paw {
                rim, core, cap, foot, foot_rim, pos: rest(side), from: Vec3::ZERO, to: rest(side),
                tap_at: -1e9, landed: true, key: None, text: String::new(), held: false, mode: Mode::Rest,
            });
        }
        let m = Mats { paw: paw_mats, ..m };

        let st = St {
            last: now, last_key: -1e9, last_mouse: -1e9, last_input: now, fwd_goal: 0.14, blink_at: now + 2500.0,
            pointer_at: -1e9, last_wheel: -1e9, wheel_at: -1e9, wheel_dir: 1.0, pupil: 1.0, ear_at: -1e9, next_act: now + 6000.0,
            ..Default::default()
        };
        let mut cat = Cat {
            sc, m, cam: Camera { pos: v3(0.0, 5.0, 10.2), target: v3(-0.1, 1.25, 0.45), fov: 23.0 * zoom, aspect: 1.0 },
            zoom, sleep_ms, keys, key_of, typed: HashMap::new(), paws, st, rng: Rng(seed),
            shear, body_group, head_anchor, head, ears, eyes, tongue, phones, phone_models: HashMap::new(), phone_mats: Vec::new(), tail_geo, tail_node, tail_k: -1.0, tail_curve,
            mouse, m_btn_l, m_wheel, rim_extra: 0.03, coat: coats::coats().remove(0), tex_dirty: true,
            outline_on: false, outline_color: hex("#22231f"), outline_width: 1.0,
            hearts: vec![], next_heart: 0.0, zzz_since: None, virt_key: None, overlays: vec![], w: 300.0, h: 312.0,
        };
        cat.shape_tail(0.0);
        cat.apply_coat();
        cat.set_phones("");
        cat
    }

    /* ---------- Coat colors ---------- */

    pub fn set_coat(&mut self, c: Coat) {
        self.coat = c;
        self.apply_coat();
    }

    fn apply_coat(&mut self) {
        let c = self.coat.clone();
        let m = &self.m;
        let mats = &mut self.sc.mats;
        mats[m.fur].color = hex(&c.fur);
        mats[m.ear].color = hex(c.ear.as_deref().unwrap_or(&c.fur));
        mats[m.inner].color = hex(c.inner.as_deref().or(c.ear.as_deref()).unwrap_or(&c.fur));
        mats[m.patch].color = hex(&c.patch);
        mats[m.eye].color = hex(&c.eye);
        mats[m.line].color = hex(&c.line);
        mats[m.shut].color = hex(c.shut.as_deref().unwrap_or(&c.line));
        mats[m.whisker].color = hex(c.whisker.as_deref().unwrap_or("#f4f4ee"));
        mats[m.whisker_out].color = hex(c.whisker_out.as_deref().or(c.whisker.as_deref()).unwrap_or("#f4f4ee"));
        mats[m.paw[0]].color = hex(c.paw_l.as_deref().unwrap_or(&c.patch));
        mats[m.paw[1]].color = hex(c.paw_r.as_deref().unwrap_or(&c.patch));
        // tail: coat color plus a differently colored tip
        let c1 = hex(c.tail.as_deref().unwrap_or(&c.fur));
        let c2 = hex(c.tail_tip.as_deref().or(c.tail.as_deref()).unwrap_or(&c.fur));
        {
            let col = self.sc.geos[self.tail_geo].color.as_mut().unwrap();
            let mut k = 0;
            for i in 0..TROWS {
                let u = if i <= TS { i as f32 / TS as f32 } else { 1.0 };
                let cc = if u > 0.86 { c2 } else { c1 };
                for _ in 0..TR {
                    col[k * 3..k * 3 + 3].copy_from_slice(&[cc.x, cc.y, cc.z]);
                    k += 1;
                }
            }
        }
        self.sc.dirty_color[self.tail_geo] = true;
        // paws: fur color on top, "sock" color toward the bottom
        let l1 = hex(&c.fur);
        let l2 = hex(c.leg.as_deref().unwrap_or(&c.fur));
        let [a, b] = c.leg_fade.unwrap_or([0.5, 0.5]);
        for side in 0..2 {
            let gi = self.paws[side].core;
            let col = self.sc.geos[gi].color.as_mut().unwrap();
            let mut k = 0;
            for i in 0..TROWS {
                let u = if i <= TS { i as f32 / TS as f32 } else { 1.0 };
                let f = if a == b { if u < a { 0.0 } else { 1.0 } } else { smooth(a, b, u) };
                let cc = l1.lerp(l2, f);
                for _ in 0..TR {
                    col[k * 3..k * 3 + 3].copy_from_slice(&[cc.x, cc.y, cc.z]);
                    k += 1;
                }
            }
            self.sc.dirty_color[gi] = true;
        }
        self.tex_dirty = true;
    }

    fn shape_tail(&mut self, k: f32) {
        if (k - self.tail_k).abs() < 0.002 {
            return;
        }
        self.tail_k = k;
        let e = k * k * (3.0 - 2.0 * k);
        for i in 0..6 {
            self.tail_curve.points[i] = Vec3::from(TAIL_UP[i]).lerp(Vec3::from(TAIL_DOWN[i]), e);
        }
        let r = |u: f32| 0.16 * P.tail_thick * (1.0 + 0.7 * (1.0 - smooth(0.0, 0.16, u)).powi(2));
        shape_tube(&mut self.sc.geos[self.tail_geo], &self.tail_curve, &r, Vec3::Z);
        self.sc.mark_pos(self.tail_geo);
    }

    fn shape_leg(&mut self, side: usize, sh: Vec3) {
        let s = if side == 0 { -1.0 } else { 1.0 };
        let pos = self.paws[side].pos;
        let mut end = pos;
        end.y += 0.05 * P.foot_size;
        end.z -= 0.1 * P.foot_size;
        self.sc.nodes[self.paws[side].foot].pos = pos;
        let (dx, dz, h) = (end.x - sh.x, end.z - sh.z, sh.y - end.y);
        let f = (1.0 - h / 1.25).clamp(0.0, 1.0);
        let d = dx.hypot(dz);
        let mut v1 = v3(
            sh.x + dx * 0.5 + s * (0.1 * f + 0.04 * d),
            end.y + h * (0.5 - 0.35 * f) + 0.16 * d,
            sh.z + dz * 0.5 + 0.08 + 0.45 * f + 0.1 * d,
        );
        let far = smooth(0.6, 1.0, d);
        let upk = smooth(0.25, 0.7, pos.y);
        let fr = self.paws[side].foot_rim;
        self.sc.nodes[fr].pos = v3(0.0, -0.012 - 0.024 * upk, 0.022 * (1.0 - upk));
        self.sc.nodes[fr].scale = v3(0.216 - 0.01 * upk, 0.118, 0.325 - 0.01 * upk);
        v1.z = lerp(v1.z.max(end.z + 0.32), v1.z, far.max(upk));
        self.rim_extra = lerp(0.03, 0.013, far.max(upk));
        let curve = QuadBezier3 { v0: sh, v1, v2: end };
        let re = self.rim_extra;
        let rim_r = |u: f32| leg_r(u) + re * smooth(0.3, 0.6, u);
        let (rg, cg) = (self.paws[side].rim, self.paws[side].core);
        shape_tube(&mut self.sc.geos[rg], &curve, &rim_r, Vec3::X);
        shape_tube(&mut self.sc.geos[cg], &curve, &leg_r, Vec3::X);
        self.sc.mark_pos(rg);
        self.sc.mark_pos(cg);
        let cap = self.paws[side].cap;
        self.sc.nodes[cap].pos = sh;
        self.sc.nodes[cap].scale = Vec3::splat(leg_r(0.0) * 1.02);
    }

    /* ---------- State ---------- */

    fn is_sleeping(&self, t: f64) -> bool {
        self.st.sleep_at != 0.0 && t > self.st.sleep_at
    }
    fn wake_at(&mut self, t: f64) {
        if self.st.sleep_at != 0.0 {
            self.st.sleep_at = 0.0;
            self.st.blink_until = t + 320.0;
        }
        self.st.last_input = t;
    }

    fn land(&mut self, side: usize, t: f64) {
        self.paws[side].landed = true;
        self.st.thump = 1.0;
        let Some(k) = self.paws[side].key.take() else { return };
        self.keys[k].glow = 1.0;
        let text = std::mem::take(&mut self.paws[side].text);
        let text = if text.is_empty() { self.keys[k].label.to_string() } else { text };
        let gone = if self.keys[k].down { 0.0 } else { t + 160.0 };
        self.st.chips.push(Chip { text, key: k, code: self.keys[k].code, born: t, gone });
    }

    fn strike(&mut self, side: usize, k: usize, t: f64, text: String) {
        if !self.paws[side].landed {
            self.land(side, t);
        }
        let p = &mut self.paws[side];
        if p.mode == Mode::Up {
            p.pos = up(side);
        }
        p.from = p.pos;
        p.to = v3(self.keys[k].x, 0.29, self.keys[k].z);
        p.tap_at = if p.mode == Mode::Up { t - STRIKE_UP } else { t };
        p.landed = false;
        p.key = Some(k);
        p.text = text;
        p.mode = Mode::Key;
        self.st.last_key = t;
        self.st.last_side = side;
    }

    fn key_text(&mut self, code: &str, key: Option<&str>, virtual_click: bool) -> String {
        if let Some(k) = key {
            if k.chars().count() == 1 && k != " " {
                self.typed.insert(code.to_string(), k.to_string());
                return k.to_uppercase();
            }
        }
        if virtual_click {
            if let Some(ch) = self.typed.get(code) {
                if ch.chars().count() == 1 {
                    return ch.to_uppercase();
                }
            }
        }
        self.key_of.get(code).map_or(String::new(), |&i| self.keys[i].label.to_string())
    }

    fn down_has(&self, code: &str) -> bool {
        self.st.down.iter().any(|d| d.0 == code)
    }

    fn press(&mut self, code: &str, t: f64, key: Option<&str>, virtual_click: bool) {
        if self.down_has(code) {
            return;
        }
        self.wake_at(t);
        let Some(&k) = self.key_of.get(code) else { return };
        let code = self.keys[k].code;
        let side = if code == "Space" { if self.st.last_side == 0 { 1 } else { 0 } } else if CAT_LEFT.contains(&code) { 1 } else { 0 };
        self.st.down.push((code, side));
        self.keys[k].down = true;
        let text = self.key_text(code, key, virtual_click);
        self.strike(side, k, t, text);
        self.paws[side].held = true;
    }

    fn release(&mut self, code: &str, t: f64) {
        let Some(i) = self.st.down.iter().position(|d| d.0 == code) else { return };
        let (code, side) = self.st.down.remove(i);
        if let Some(&k) = self.key_of.get(code) {
            self.keys[k].down = false;
        }
        if !self.st.down.iter().any(|d| d.1 == side) {
            self.paws[side].held = false;
        }
        for c in &mut self.st.chips {
            if c.code == code && c.gone == 0.0 {
                c.gone = t;
            }
        }
    }

    pub fn release_all(&mut self, t: f64) {
        let codes: Vec<&str> = self.st.down.iter().map(|d| d.0).collect();
        for c in codes {
            self.release(c, t);
        }
        self.st.mouse_down = false;
        self.st.pet = false;
    }

    /* ---------- API for external input ---------- */

    pub fn key_down(&mut self, code: &str, text: Option<&str>, t: f64) {
        if self.down_has(code) {
            self.wake_at(t);
            return;
        }
        self.press(code, t, text, false);
    }
    pub fn key_up(&mut self, code: &str, t: f64) {
        self.release(code, t);
    }
    pub fn pointer(&mut self, p: Option<(f32, f32)>, t: f64) {
        self.st.pointer = p.map(|(x, y)| Vec2::new(x, y));
        if p.is_some() {
            self.st.pointer_at = t;
        }
    }
    pub fn mouse_moved(&mut self, dx: f32, dy: f32, t: f64) {
        if dx.abs() + dy.abs() <= 2.0 {
            return;
        }
        self.wake_at(t);
        self.st.last_mouse = t;
        self.st.wig_x = (self.st.wig_x + dx * 0.004).clamp(-0.16, 0.16);
        self.st.wig_z = (self.st.wig_z + dy * 0.004).clamp(-0.12, 0.12);
    }
    pub fn mouse_button(&mut self, down: bool, t: f64) {
        if down {
            self.wake_at(t);
        }
        self.st.mouse_down = down;
        self.st.last_mouse = t;
    }
    pub fn wheel(&mut self, dir: i32, t: f64) {
        if dir == 0 {
            return;
        }
        let dir = dir.signum() as f32;
        self.wake_at(t);
        self.st.last_mouse = t;
        self.st.last_wheel = t;
        if t - self.st.wheel_at > 170.0 || dir != self.st.wheel_dir {
            self.st.wheel_at = t;
            self.st.wheel_dir = dir;
        }
    }

    /// Ray from the camera through a window point (CSS pixels).
    fn ray(&self, x: f32, y: f32) -> (Vec3, Vec3) {
        let ndc = Vec2::new(x / self.w * 2.0 - 1.0, -(y / self.h * 2.0 - 1.0));
        let inv = self.cam.view_proj().inverse();
        let p = inv * Vec4::new(ndc.x, ndc.y, 0.5, 1.0);
        let p = p.truncate() / p.w;
        (self.cam.pos, (p - self.cam.pos).normalize())
    }
    fn hit_key(&mut self, x: f32, y: f32) -> Option<usize> {
        self.sc.update_world();
        let (o, d) = self.ray(x, y);
        let mut best: Option<(f32, usize)> = None;
        for (i, k) in self.keys.iter().enumerate() {
            if let Some((dist, _)) = self.sc.ray_hits(o, d, k.node) {
                if best.map_or(true, |b| dist < b.0) {
                    best = Some((dist, i));
                }
            }
        }
        best.map(|b| b.1)
    }
    /// What is under the point: "head", "key" or None.
    pub fn hit_test(&mut self, x: f32, y: f32) -> Option<&'static str> {
        self.sc.update_world();
        let (o, d) = self.ray(x, y);
        if self.sc.ray_hits(o, d, self.head).is_some() {
            return Some("head");
        }
        self.hit_key(x, y).map(|_| "key")
    }
    pub fn press_at(&mut self, x: f32, y: f32, t: f64) -> bool {
        let Some(k) = self.hit_key(x, y) else { return false };
        let code = self.keys[k].code;
        self.virt_key = Some(code);
        self.press(code, t, None, true);
        true
    }
    pub fn release_virtual(&mut self, t: f64) {
        if let Some(c) = self.virt_key.take() {
            self.release(c, t);
        }
    }
    pub fn pet(&mut self, on: bool, t: f64) {
        if on {
            self.wake_at(t);
            self.st.pet = true;
        } else if self.st.pet {
            self.st.pet = false;
            self.st.pet_until = t + 900.0;
        }
    }
    pub fn act(&mut self, name: &str, t: f64) {
        let name: &'static str = match name {
            "lick" => "lick",
            "stare" => "stare",
            "lookL" => "lookL",
            "lookR" => "lookR",
            "tilt" => "tilt",
            "ear" => "ear",
            _ => return,
        };
        self.wake_at(t);
        self.st.act = Some(name);
        self.st.act_forced = true;
        self.st.act_at = t;
        self.st.act_until = t + match name { "ear" => 420.0, "lick" => 3200.0, "stare" => 4200.0, _ => 1700.0 };
        self.st.next_act = t + self.rng.range(6000.0, 14000.0);
        self.st.last_key = self.st.last_key.min(t - 3100.0);
        if name == "ear" {
            self.st.ear_at = t;
        }
    }
    pub fn sleep(&mut self, t: f64) {
        self.release_all(t);
        self.st.sleep_at = t + 300.0;
        self.st.last_key = -1e9;
        self.st.last_mouse = -1e9;
    }
    pub fn wake(&mut self, t: f64) {
        self.wake_at(t);
    }
    /// Headphone model: an id from ui/phones-data.js (unknown → the first one).
    pub fn set_phones(&mut self, id: &str) {
        let list = phone_models::models();
        let Some(c) = list.iter().find(|p| p["id"].as_str() == Some(id)).or(list.first()) else { return };
        let id = c["id"].as_str().unwrap_or("").to_string();
        if !self.phone_models.contains_key(&id) {
            let m0 = self.sc.mats.len();
            let n = phone_models::build(&mut self.sc, self.phones, c);
            self.phone_mats.extend(m0..self.sc.mats.len());
            self.phone_models.insert(id.clone(), n);
        }
        for (k, &n) in &self.phone_models {
            self.sc.nodes[n].visible = *k == id;
        }
    }
    /// Music: on = something is playing (headphones), level = loudness 0…1 (from 0.5 the cat sways to it).
    pub fn music(&mut self, on: bool, level: f32) {
        self.st.music = on;
        self.st.music_level = if level.is_finite() { level.clamp(0.0, 1.0) } else { 0.0 };
    }
    /// Reset the time base (after a pause, so the animation doesn't jump).
    pub fn reset_clock(&mut self, t: f64) {
        self.st.last = t;
    }

    /// World matrix of a node from its current values (getWorldPosition in three.js).
    fn world_of(&self, n: NodeId) -> Mat4 {
        let nd = &self.sc.nodes[n];
        let local = nd.matrix.unwrap_or_else(|| {
            Mat4::from_scale_rotation_translation(nd.scale, glam::Quat::from_euler(glam::EulerRot::XYZ, nd.rot.x, nd.rot.y, nd.rot.z), nd.pos)
        });
        match nd.parent {
            Some(p) => self.world_of(p) * local,
            None => local,
        }
    }
    fn head_world(&self) -> Vec3 {
        self.world_of(self.head).w_axis.truncate()
    }
    fn to_screen(&self, v: Vec3) -> Vec2 {
        let p = self.cam.view_proj().project_point3(v);
        Vec2::new((p.x + 1.0) / 2.0 * self.w, (1.0 - p.y) / 2.0 * self.h)
    }

    /* ---------- Frame ---------- */

    /// Updates the scene for time t. Returns the desired frame rate: 0 means every display frame.
    pub fn frame(&mut self, t: f64) -> u32 {
        let dt_raw = ((t - self.st.last) / 1000.0).min(1.0) as f32;
        let dt = dt_raw.min(0.12);
        self.st.last = t;
        let ease = |k: f32| 1.0 - (-dt * k).exp();

        let loud = self.st.music && self.st.music_level >= LOUD;
        if loud && self.st.sleep_at == 0.0 {
            // loud music keeps the cat awake (it does not wake it up)
            self.st.last_input = t;
        }
        if self.st.sleep_at == 0.0 && t - self.st.last_input > self.sleep_ms {
            self.st.sleep_at = t;
        }
        let sleeping = self.is_sleeping(t);
        let typing = t - self.st.last_key < 900.0;
        let recent_key = t - self.st.last_key < 1000.0;
        let recent_typing = t - self.st.last_key < 3000.0;
        let forced = self.st.act.is_some() && self.st.act_forced && t < self.st.act_until && self.st.last_key < self.st.act_at;
        let mouse_active = t - self.st.last_mouse < 1600.0 && !sleeping && !forced;
        let lean_to_mouse = t - self.st.last_mouse < 2200.0 && self.st.last_mouse > self.st.last_key && !sleeping && !forced;
        let petting = self.st.pet || t < self.st.pet_until;

        // music: headphones while it plays; when it is loud and nobody is typing, the cat sways to it
        let dancing = loud && !recent_typing && !sleeping && !petting && !lean_to_mouse && !forced && self.st.down.is_empty();
        self.st.hp += ((if self.st.music { 1.0 } else { 0.0 }) - self.st.hp) * ease(4.0);
        self.st.dance += ((if dancing { 1.0 } else { 0.0 }) - self.st.dance) * ease(2.5);
        if self.st.music || self.st.dance > 0.001 {
            self.st.sway_ph += dt * PI * 1000.0 / BEAT_MS;
            if self.st.sway_ph > PI * 2.0 {
                self.st.sway_ph -= PI * 2.0;
            }
        }
        let groove = self.st.dance * (0.75 + 0.5 * ((self.st.music_level - LOUD) / (1.0 - LOUD)).clamp(0.0, 1.0));
        let swing = self.st.sway_ph.sin();
        let sway = swing * groove;
        let bob = swing.abs().powi(3) * groove;
        // taking them off: the cups spread apart, then the headphones lift a little and fade (putting on = the reverse)
        self.st.ph = (self.st.ph + (if self.st.music { dt } else { -dt }) / PHONES_S).clamp(0.0, 1.0);
        {
            let q = 1.0 - self.st.ph;
            let out3 = |x: f32| 1.0 - (1.0 - x).powi(3);
            let io3 = |x: f32| if x < 0.5 { 4.0 * x.powi(3) } else { 1.0 - (2.0 - 2.0 * x).powi(3) / 2.0 };
            let spread = out3((q / 0.45).clamp(0.0, 1.0));
            let lift = io3(((q - 0.3) / 0.7).clamp(0.0, 1.0));
            let a = 1.0 - ((q - 0.55) / 0.45).clamp(0.0, 1.0);
            let n = &mut self.sc.nodes[self.phones];
            n.visible = self.st.ph > 0.01;
            n.pos = v3(0.0, lift * 0.25, 0.0);
            n.scale = v3(1.0 + spread * 0.28, 1.0 + spread * 0.06, 1.0 + spread * 0.1);
            for &m in &self.phone_mats {
                self.sc.mats[m].opacity = a;
            }
        }

        // mouse wiggle
        self.st.wig_x *= (-dt * 5.0).exp();
        self.st.wig_z *= (-dt * 5.0).exp();
        let mouse_at = v3(-1.795 + KX, 0.0, 1.08);
        self.sc.nodes[self.mouse].pos = v3(mouse_at.x + self.st.wig_x.min(0.05), 0.0, mouse_at.z + self.st.wig_z);
        self.sc.nodes[self.m_btn_l].visible = self.st.mouse_down && mouse_active;
        {
            let wheeling = t - self.st.last_wheel < 260.0;
            self.sc.nodes[self.m_wheel].scale = v3(1.0, if wheeling { 1.4 } else { 1.0 }, 1.0);
            self.sc.nodes[self.m_wheel].rot.x = if wheeling {
                (((t - self.st.wheel_at) / 170.0).clamp(0.0, 1.0) as f32 * PI).sin() * 0.4 * self.st.wheel_dir
            } else {
                0.0
            };
        }

        // keys
        let eye_col = self.sc.mats[self.m.eye].color;
        for k in &mut self.keys {
            if !k.down && k.glow > 0.0 {
                k.glow = (k.glow - dt * 5.0).max(0.0);
            }
            self.sc.nodes[k.node].pos.y = 0.145 - if k.down { 0.045 } else { 0.0 };
            self.sc.mats[k.mat].color = k.base.lerp(eye_col, k.glow);
        }

        // breathing
        self.st.phase += dt * if sleeping { 0.9 } else { 1.7 };
        let breathe = self.st.phase.sin();
        self.st.thump *= (-dt * 13.0).exp();

        // lean forward while typing and shift the body toward the mouse
        let mut reach = 0.0_f32;
        for p in &self.paws {
            if p.held || t - p.tap_at < 260.0 {
                reach = reach.max(p.to.z);
            }
        }
        if reach != 0.0 {
            self.st.fwd_goal = (0.14 + (reach - Z0) * 0.32).clamp(0.14, 0.42);
        }
        let fwd_target = if sleeping { 0.0 } else if lean_to_mouse { 0.2 } else if typing { self.st.fwd_goal } else { 0.0 };
        self.st.fwd += (fwd_target - self.st.fwd) * ease(7.0);
        self.st.mouse_lean += ((if lean_to_mouse { 1.0 } else { 0.0 }) - self.st.mouse_lean) * ease(6.0);
        let (pl, pr) = (&self.paws[0], &self.paws[1]);
        let paw_shift = (if pl.pos.z > 0.86 { pl.pos.x - rest(0).x } else { 0.0 }) + (if pr.pos.z > 0.86 { pr.pos.x - rest(1).x } else { 0.0 });
        self.st.sx += ((paw_shift * 0.13).clamp(-0.2, 0.2) - self.st.mouse_lean * 0.24 - self.st.sx) * ease(9.0);
        let sx = self.st.sx + self.st.thump * 0.012 * if self.st.last_side == 0 { -1.0 } else { 1.0 } + sway * 0.07;
        let fwd = self.st.fwd;
        // Matrix4.set (row-major) → glam (column-major)
        self.sc.nodes[self.shear].matrix = Some(Mat4::from_cols(
            Vec4::new(1.0, 0.0, 0.0, 0.0),
            Vec4::new(sx, 1.0 - fwd * fwd * 0.35, fwd, 0.0),
            Vec4::new(0.0, 0.0, 1.0, 0.0),
            Vec4::new(0.0, 0.0, 0.0, 1.0),
        ));
        self.sc.nodes[self.body_group].scale = v3(
            P.body_w * (1.0 + breathe * 0.012),
            P.body_h * (1.0 + breathe * 0.012 - self.st.thump * 0.012 - bob * 0.015),
            1.0 + breathe * 0.02,
        );

        // tail
        self.st.tail_down += ((if sleeping { 1.0 } else { 0.0 }) - self.st.tail_down) * ease(2.6);
        let td = self.st.tail_down;
        self.shape_tail(if td < 0.003 { 0.0 } else if td > 0.997 { 1.0 } else { td });
        self.sc.nodes[self.tail_node].rot.z =
            ((t / 900.0).sin() as f32) * 0.05 * (1.0 - td) + if recent_key { ((t / 160.0).sin() as f32) * 0.02 } else { 0.0 }
            + swing * 0.05 * self.st.hp * (1.0 - td) + sway * 0.06; // taps the tail to the music

        // random idle actions when nothing else is happening
        let calm = !recent_typing && !sleeping && !petting && !lean_to_mouse && !dancing;
        if calm && t > self.st.next_act {
            const ACTS: [&str; 9] = ["lookL", "lookR", "tilt", "ear", "ear", "lick", "lick", "stare", "stare"];
            let a = ACTS[(self.rng.next() * ACTS.len() as f64).floor() as usize];
            self.st.act = Some(a);
            self.st.act_until = t + match a { "ear" => 420.0, "lick" => 3200.0, "stare" => 4200.0, _ => 1700.0 };
            self.st.next_act = t + self.rng.range(6000.0, 14000.0);
            if a == "ear" {
                self.st.ear_at = t;
            }
        }
        if self.st.act.is_some() && (t > self.st.act_until || !calm) {
            self.st.act = None;
            self.st.act_forced = false;
        }
        let act = self.st.act;
        let lick = act == Some("lick");
        let lick_bob = (t / 140.0).sin() as f32;

        // where the head looks, relative to the head's position on screen
        let p = self.st.pointer;
        let hs = self.cam.view_proj().project_point3(self.head_world());
        let limit = |x: f32, y: f32, m: f32| -> (f32, f32) {
            let d = x.hypot(y);
            if d <= m {
                return (x, y);
            }
            let k = (m + (1.0 - m) * (1.0 - (-(d - m) / 4.0).exp())) / d;
            (x * k, y * k)
        };
        let follow = lean_to_mouse && p.is_some();
        let (gx, gy) = match p {
            Some(p) if follow => limit((p.x - hs.x) * 2.2, (p.y + hs.y) * 2.2, 0.8),
            Some(p) => limit(p.x * 1.2, p.y * 1.3, 0.8),
            None => (0.0, 0.0),
        };
        let idle_stare = !sleeping && !recent_typing && !petting && !lean_to_mouse && !dancing
            && (act == Some("stare") || (act.is_none() && t - self.st.last_mouse.max(self.st.last_key) > 9000.0));
        let side_sign = if self.st.last_side == 0 { -1.0 } else { 1.0 };
        let turn = if sleeping || idle_stare { 0.0 }
            else if follow { gx * 0.4 }
            else if lean_to_mouse { -0.36 }
            else if recent_key { 0.3 * side_sign }
            else if act == Some("lookL") { -0.45 } else if act == Some("lookR") { 0.45 } else if lick { 0.0 }
            else if p.is_some() && !recent_typing { gx * 0.22 } else { 0.0 };
        let nod = if sleeping { 0.5 } else if idle_stare { -0.03 } else if petting { -0.12 } else if lick { 0.34 + lick_bob * 0.09 } else if recent_key { 0.3 }
            else if follow { (gy * 0.4).clamp(-0.28, 0.4) }
            else if lean_to_mouse { 0.22 }
            else if p.is_some() && !recent_typing { (gy * 0.2).clamp(-0.16, 0.2) } else { 0.0 };
        let tilt = if sleeping { 0.16 } else if lick { -0.12 } else if act == Some("tilt") { 0.2 } else if petting { ((t / 330.0).sin() as f32) * 0.06 - 0.1 } else { 0.0 };
        self.st.turn += (turn - self.st.turn) * ease(7.0);
        self.st.nod += (nod - self.st.nod) * ease(6.0);
        self.st.tilt += (tilt - self.st.tilt) * ease(5.0);
        let ear_wiggle = if t - self.st.ear_at < 420.0 { (((t - self.st.ear_at) / 420.0) as f32 * PI * 2.0).sin() * 0.28 } else { 0.0 };
        self.sc.nodes[self.ears[0]].rot.z = 0.24 + ear_wiggle + bob * 0.08;
        self.sc.nodes[self.ears[1]].rot.z = -0.24 - ear_wiggle * 0.5 - bob * 0.08;

        self.sc.nodes[self.head].rot = v3(self.st.nod + self.st.thump * 0.05 + bob * 0.12, self.st.turn + sway * 0.1, self.st.tilt - sway * 0.16);
        let hy = 2.3 * P.body_h + P.head_y + breathe * 0.018 - if sleeping { 0.14 } else { 0.0 } - self.st.thump * 0.02 - bob * 0.025;
        self.sc.nodes[self.head_anchor].matrix = Some(Mat4::from_cols(
            Vec4::new(1.0, 0.0, 0.0, 0.0),
            Vec4::new(-sx, 1.0, -fwd, 0.0),
            Vec4::new(0.0, 0.0, 1.0, 0.0),
            Vec4::new(sx * hy, 0.0, fwd * hy, 1.0),
        ));
        self.sc.nodes[self.head].pos = v3(0.0, hy, 0.1 - fwd * 0.5);

        // eyes, blinking, pupils
        if dt_raw > 0.4 {
            self.st.blink_at = t + self.rng.range(1500.0, 3000.0);
        }
        if t > self.st.blink_at {
            self.st.blink_until = t + 130.0;
            self.st.blink_at = t + self.rng.range(2600.0, 5600.0);
        }
        // dancing: eyes half closed
        let shut = if sleeping || petting || lick || t < self.st.blink_until { 1.0 } else { 0.3 * self.st.dance };
        self.st.lid += (shut - self.st.lid) * (1.0 - (-dt_raw * if shut > self.st.lid { 34.0 } else { 16.0 }).exp());
        let gaze_x = if idle_stare { 0.0 } else if follow { gx } else if lean_to_mouse { -0.8 } else if recent_key { 0.5 * side_sign } else if p.is_some() { gx } else { 0.0 };
        let gaze_y = if idle_stare { 0.0 } else if follow { gy } else if recent_key || lean_to_mouse { 1.0 } else if p.is_some() { gy } else { 0.0 };
        self.st.gaze_x += (gaze_x - self.st.gaze_x) * ease(9.0);
        self.st.gaze_y += (gaze_y - self.st.gaze_y) * ease(9.0);
        let near = match p { Some(p) if !sleeping => 1.0 - smooth(0.25, 1.6, (p.x - hs.x).hypot(p.y + hs.y)), _ => 0.0 };
        self.st.pupil += ((if sleeping { 1.0 } else if idle_stare { 1.5 } else { 0.85 + 0.6 * near }) - self.st.pupil) * ease(4.0);
        let spread = 0.37 * P.eye_spread;
        let rx = 0.205 * P.eye_size;
        let ry0 = rx * 0.74;
        let lid = self.st.lid;
        let closed = lid > 0.7;
        for ei in 0..self.eyes.len() {
            let (s, iris, ig, pupil_node, pg) = {
                let e = &self.eyes[ei];
                (e.s, e.iris, e.iris_geo, e.pupil_node, e.pupil_geo)
            };
            let ry = ry0 * lerp(1.0, 0.3, smooth(0.0, 0.8, lid));
            let cy = P.eye_y + (ry * 0.7 - ry0) * smooth(0.35, 0.7, lid);
            self.sc.meshes[iris].mat = if closed { self.m.shut } else { self.m.eye };
            place_decal(&mut self.sc.geos[ig], s * spread, cy, rx * if closed { 0.92 } else { 1.0 }, ry, s * P.eye_tilt, 0.008);
            self.sc.mark_pos(ig);
            let pr = rx * 0.3 * if recent_key { 1.25 } else { 1.0 } * self.st.pupil;
            let ox = (self.st.gaze_x * rx * 0.42).clamp(-(rx * 0.9 - pr), rx * 0.9 - pr);
            let room = ry * (1.0 - ((ox.abs() + pr * 0.7) / rx).powi(2)).max(0.0).sqrt();
            let pry = (rx * 0.62).min(room * 0.68);
            let oy = (-self.st.gaze_y * ry0 * 0.34).clamp(-(room - pry), room - pry);
            self.sc.nodes[pupil_node].visible = lid < 0.45;
            place_decal(&mut self.sc.geos[pg], s * spread + ox, cy + oy, pr, pry, s * P.eye_tilt * 0.5, 0.013);
            self.sc.mark_pos(pg);
        }

        // paws
        let mut licking = false;
        for side in 0..2 {
            let since = t - self.paws[side].tap_at;
            if since < STRIKE {
                let pw = &mut self.paws[side];
                let e = 1.0 - (1.0 - (since / 60.0).min(1.0) as f32).powi(3);
                pw.pos = pw.from.lerp(pw.to, e);
                let peak = pw.from.y.max(pw.to.y + 0.7);
                pw.pos.y = if since < STRIKE_UP {
                    lerp(pw.from.y, peak, (since / STRIKE_UP) as f32)
                } else {
                    lerp(peak, pw.to.y - 0.03, (((since - STRIKE_UP) / STRIKE_DOWN) as f32).powi(2))
                };
            } else {
                if !self.paws[side].landed {
                    self.land(side, t);
                }
                if self.paws[side].held {
                    let pw = &mut self.paws[side];
                    pw.pos.x += (pw.to.x - pw.pos.x) * ease(30.0);
                    pw.pos.z += (pw.to.z - pw.pos.z) * ease(30.0);
                    pw.pos.y += (pw.to.y - 0.04 - pw.pos.y) * ease(30.0);
                } else if side == 0 && mouse_active && since > STRIKE + 110.0 {
                    // reaches toward the mouse
                    let mp = self.sc.nodes[self.mouse].pos;
                    let pw = &mut self.paws[side];
                    pw.mode = Mode::Mouse;
                    let mut m = mp;
                    m.y = 0.3 - if self.st.mouse_down { 0.05 } else { 0.0 };
                    m.z += 0.02;
                    if t - self.st.last_wheel < 420.0 {
                        let k = ((t - self.st.wheel_at) / 170.0).clamp(0.0, 1.0) as f32;
                        m.y = 0.34 - 0.045 * (PI * k).sin();
                        m.z += 0.04 + self.st.wheel_dir * lerp(0.015, -0.015, k);
                        pw.pos = pw.pos.lerp(m, ease(30.0));
                    } else {
                        pw.pos = pw.pos.lerp(m, ease(16.0));
                    }
                } else if lick && side == 1 && since > STRIKE + 110.0 {
                    // raises the right paw to the mouth
                    let mut m = self.head_world();
                    m.x += 0.06;
                    m.y += -0.56 * P.head_size - lick_bob * 0.05;
                    m.z += 0.66 * P.head_size;
                    let pw = &mut self.paws[side];
                    pw.mode = Mode::Lick;
                    pw.pos = pw.pos.lerp(m, ease(12.0));
                    licking = pw.pos.distance(m) < 0.12;
                } else if since > STRIKE + 110.0 {
                    // between strikes the paw is pulled to the chest, then the cat sits up straight
                    let pw = &mut self.paws[side];
                    pw.mode = if typing { Mode::Up } else { Mode::Rest };
                    let mut target = rest(side);
                    if typing {
                        target = up(side);
                        target.z += fwd * 0.6;
                    } else if self.st.dance > 0.01 {
                        // taps its paws
                        target.y += (swing * if side == 0 { 1.0 } else { -1.0 }).max(0.0) * 0.07 * groove;
                    }
                    pw.pos = pw.pos.lerp(target, ease(if typing { 20.0 } else { 9.0 }));
                    if typing {
                        pw.pos.y += ((t / 240.0) as f32 + if side == 0 { 0.0 } else { 1.8 }).sin() * 0.004;
                    }
                }
            }
            let mut sh = shoulder(side);
            sh.x += sx * sh.y;
            sh.z += fwd * sh.y;
            sh.y = sh.y * (1.0 - fwd * fwd * 0.35) + breathe * 0.02;
            self.shape_leg(side, sh);
        }

        // tongue
        let tv = lick && licking;
        self.sc.nodes[self.tongue].visible = tv;
        if tv {
            let th = 0.075 + 0.03 * (-lick_bob).max(0.0);
            self.sc.nodes[self.tongue].pos = v3(0.02, -0.32 - th, 0.64);
            self.sc.nodes[self.tongue].scale = v3(0.05, th, 0.035);
        }

        // fit the camera to the window size
        self.cam.aspect = self.w / self.h;
        self.cam.fov = if self.w / self.h < 1.0 { 27.0 } else { 23.0 } * self.zoom;

        // overlays: sleep, hearts, key labels
        self.overlays.clear();
        if sleeping {
            let since = *self.zzz_since.get_or_insert(t);
            let mut v = self.head_world();
            v.x += 0.5;
            v.y += 0.5;
            let s = self.to_screen(v);
            self.overlays.push(Overlay::Zzz { x: s.x, y: s.y, since: t - since });
        } else {
            self.zzz_since = None;
        }
        if self.st.pet && t > self.next_heart {
            self.next_heart = t + 420.0;
            let mut v = self.head_world();
            v.x += self.rng.range(-0.6, 0.6) as f32;
            v.y += 0.6;
            let s = self.to_screen(v);
            self.hearts.push(Heart { x: s.x, y: s.y, born: t });
        }
        self.hearts.retain(|h| t - h.born < 1300.0);
        for h in &self.hearts {
            let e = super::overlay::ease_out(((t - h.born) / 1200.0).clamp(0.0, 1.0) as f32);
            self.overlays.push(Overlay::Heart { x: h.x, y: h.y - 50.0 * e, opacity: 1.0 - e });
        }
        let mut chips = std::mem::take(&mut self.st.chips);
        chips.retain_mut(|c| {
            if c.gone == 0.0 && !self.st.down.iter().any(|d| d.0 == c.code) && t - c.born > 300.0 {
                c.gone = t;
            }
            let f = if c.gone != 0.0 { ((t - c.gone) / 240.0).max(0.0) as f32 } else { 0.0 };
            if f >= 1.0 {
                return false;
            }
            let k = &self.keys[c.key];
            let s = self.to_screen(v3(k.x, 0.75, k.z));
            let op = ((t - c.born) / 80.0).min(1.0) as f32 * (1.0 - f);
            self.overlays.push(Overlay::Chip { text: c.text.clone(), x: s.x, y: s.y - f * 8.0, opacity: op });
            true
        });
        self.st.chips = chips;

        // frame rate: active = every frame; idle = 30; sleeping = 10
        let busy = recent_typing || t - self.st.last_mouse < 2200.0 || t - self.st.last_input < 1500.0 || petting || forced
            || self.st.dance > 0.01 || (self.st.hp > 0.002 && self.st.hp < 0.998) || (self.st.ph > 0.0 && self.st.ph < 1.0)
            || !self.st.down.is_empty() || !self.st.chips.is_empty() || !self.hearts.is_empty();
        if busy { 0 } else if sleeping { 10 } else { 30 }
    }
}
