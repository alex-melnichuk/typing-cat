//! Coat colors (the COATS table from cat-engine.js) and painting of patterns onto the body and head textures.

use tiny_skia::{Color, FillRule, GradientStop, Paint, PathBuilder, Pixmap, Point, RadialGradient, Rect, SpreadMode, Transform};

#[derive(Clone, Default, Debug)]
pub struct Coat {
    pub id: String,
    pub pattern: &'static str,
    pub fur: String,
    pub patch: String,
    pub line: String,
    pub eye: String,
    pub whisker: Option<String>,
    pub whisker_out: Option<String>,
    pub stripe: Option<String>,
    pub inner: Option<String>,
    pub patch_a: Option<String>,
    pub patch_b: Option<String>,
    pub tail: Option<String>,
    pub tail_tip: Option<String>,
    pub mask: Option<String>,
    pub leg: Option<String>,
    pub leg_fade: Option<[f32; 2]>,
    pub ear: Option<String>,
    pub shut: Option<String>,
    pub paw_l: Option<String>,
    pub paw_r: Option<String>,
}

fn s(v: &str) -> String {
    v.to_string()
}
fn o(v: &str) -> Option<String> {
    Some(v.to_string())
}

pub fn coats() -> Vec<Coat> {
    let c = |id: &str, pattern: &'static str, fur: &str, patch: &str, line: &str, eye: &str| Coat {
        id: s(id),
        pattern,
        fur: s(fur),
        patch: s(patch),
        line: s(line),
        eye: s(eye),
        ..Default::default()
    };
    vec![
        Coat { whisker: o("#f4f4ee"), ..c("tuxedo", "", "#151515", "#f8f6ef", "#8b8f86", "#e2b93b") },
        Coat { whisker: o("#fffaf0"), stripe: o("#c26a1f"), inner: o("#eeaaa0"), ..c("orange", "tabby", "#e9973f", "#fbe8c9", "#b0662a", "#5c8a3a") },
        Coat { whisker: o("#f4f0e4"), stripe: o("#4f4232"), inner: o("#d9a79a"), ..c("tabby", "tabby", "#a08a6c", "#a08a6c", "#3f3324", "#8fae4a") },
        Coat {
            patch_a: o("#e9973f"), patch_b: o("#1d1c1a"), tail: o("#1d1c1a"), whisker: o("#b5b1a2"), whisker_out: o("#b5b1a2"), inner: o("#e6b6b6"),
            ..c("calico", "calico", "#f8f6ef", "#f8f6ef", "#8a8676", "#c79a2e")
        },
        Coat {
            mask: o("#2e2521"), leg: o("#2e2521"), leg_fade: Some([0.38, 0.62]), ear: o("#2e2521"), tail: o("#2e2521"), shut: o("#16110f"),
            whisker: o("#efe8dc"), whisker_out: o("#8a7b66"), inner: o("#3a2f28"),
            ..c("siamese", "points", "#e2d6c0", "#2e2521", "#a08a6c", "#74b9ec")
        },
        Coat {
            mask: o("#d98a4a"), leg: o("#d98a4a"), leg_fade: Some([0.38, 0.62]), ear: o("#d98a4a"), tail: o("#d98a4a"), shut: o("#b86e38"),
            whisker: o("#fffaf0"), whisker_out: o("#c9875a"), inner: o("#e6a6a0"),
            ..c("flame-point", "points", "#f1e6d4", "#d98a4a", "#b86e38", "#8fbde8")
        },
        Coat { whisker: o("#f4f4ee"), whisker_out: o("#101010"), ..c("black-gold", "", "#101010", "#101010", "#8b8f86", "#eab03c") },
        Coat { whisker: o("#b5b1a2"), whisker_out: o("#b5b1a2"), inner: o("#e6b6b6"), ..c("white", "", "#f8f6ef", "#f8f6ef", "#8a8676", "#5aa9c9") },
        Coat { whisker: o("#f4f4ee"), inner: o("#c59aa0"), ..c("blue", "", "#8090a0", "#8090a0", "#6b7a89", "#e0a63a") },
        Coat { whisker: o("#f4f4ee"), inner: o("#c59aa0"), ..c("gray-white", "", "#77808b", "#f8f6ef", "#6b7a89", "#e0a63a") },
        Coat { whisker: o("#fffaf0"), inner: o("#eeaaa0"), ..c("orange-white", "", "#e9973f", "#fbf3e4", "#b0662a", "#5c9a3a") },
        Coat {
            patch_a: o("#c8692c"), patch_b: o("#8c4d22"), tail: o("#24201d"), whisker: o("#e8e4da"), whisker_out: o("#24201d"), inner: o("#b98a80"),
            ..c("tortie", "calico", "#24201d", "#24201d", "#8b8f86", "#e2a83a")
        },
        Coat {
            patch_a: o("#c8733a"), patch_b: o("#d9ae7a"), tail_tip: o("#d9ae7a"), paw_r: o("#c8733a"), whisker: o("#f4f4ee"), whisker_out: o("#1c1a19"), inner: o("#b98a80"),
            ..c("mottled", "tortie", "#1c1a19", "#1c1a19", "#8b8f86", "#ebbd3a")
        },
        Coat {
            whisker: o("#c9b48e"), whisker_out: o("#c9b48e"), stripe: o("#e2bf8a"), inner: o("#eeaaa0"),
            ..c("cream", "tabby", "#f2dcb3", "#faf0dc", "#9a7b52", "#c4722a")
        },
        Coat { whisker: o("#9ea6ac"), whisker_out: o("#9ea6ac"), inner: o("#e6a6a0"), ..c("silver", "", "#d6dadd", "#f4f4ee", "#9aa3aa", "#4aa868") },
        Coat { whisker: o("#f4f4ee"), ..c("custom", "", "#8e6bb0", "#f4e9fa", "#5b3a70", "#8bd36b") },
    ]
}

/// Custom coat from the settings (customCoat() in cat.html).
pub fn custom(fur: &str, patch: &str, eye: &str) -> Coat {
    let mut c = coats().into_iter().find(|c| c.id == "custom").unwrap();
    c.fur = fur.into();
    c.patch = patch.into();
    c.eye = eye.into();
    let f = super::scene::hex(fur);
    let l = (f.max_element() + f.min_element()) / 2.0;
    c.line = if l < 0.15 {
        "#8b8f86".into()
    } else {
        let t = |x: f32| ((x * 0.6 * 255.0) as u32).min(255);
        format!("#{:02x}{:02x}{:02x}", t(f.x), t(f.y), t(f.z))
    };
    c
}

pub const TEX: u32 = 256;

fn paint(color: &str) -> Paint<'static> {
    let c = super::scene::hex(color);
    let mut p = Paint::default();
    p.set_color(Color::from_rgba(c.x, c.y, c.z, 1.0).unwrap());
    p.anti_alias = true;
    p
}

fn ellipse(pm: &mut Pixmap, cx: f32, cy: f32, rx: f32, ry: f32, rot: f32, p: &Paint) {
    let Some(r) = Rect::from_ltrb(-rx, -ry, rx, ry) else { return };
    let Some(path) = PathBuilder::from_oval(r) else { return };
    let (sn, cs) = rot.sin_cos();
    if let Some(path) = path.transform(Transform::from_row(cs, sn, -sn, cs, cx, cy)) {
        pm.fill_path(&path, p, FillRule::Winding, Transform::identity(), None);
    }
}

const T: f32 = TEX as f32;

fn blob(pm: &mut Pixmap, u: f32, v: f32, w: f32, h: f32, color: &str, rot: f32) {
    let p = paint(color);
    for off in [-1.0, 0.0, 1.0] {
        ellipse(pm, (u + off) * T, (1.0 - v) * T, w * T, h * T, rot, &p);
    }
}

fn stripe(pm: &mut Pixmap, u1: f32, v1: f32, u2: f32, v2: f32, w: f32, color: &str) {
    let p = paint(color);
    for off in [-1.0, 0.0, 1.0] {
        let (x1, y1, x2, y2) = ((u1 + off) * T, (1.0 - v1) * T, (u2 + off) * T, (1.0 - v2) * T);
        let (mx, my) = ((x1 + x2) / 2.0, (y1 + y2) / 2.0);
        let d = (x2 - x1).hypot(y2 - y1);
        let (nx, ny) = (-(y2 - y1) / d * w * T, (x2 - x1) / d * w * T);
        let mut b = PathBuilder::new();
        b.move_to(x1, y1);
        b.quad_to(mx + nx, my + ny, x2, y2);
        b.quad_to(mx - nx * 0.9, my - ny * 0.9, x1, y1);
        b.close();
        if let Some(path) = b.finish() {
            pm.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
        }
    }
}

fn mottle(pm: &mut Pixmap, u: f32, v: f32, w: f32, h: f32, color: &str, seed: u32) {
    let mut x: f64 = seed as f64 * 9301.0 + 49297.0;
    let mut rnd = || {
        x = (x * 9301.0 + 49297.0) % 233280.0;
        (x / 233280.0) as f32
    };
    let r0 = rnd() - 0.5;
    blob(pm, u, v, w, h, color, r0);
    let n = 7 + (rnd() * 4.0).floor() as usize;
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::PI * 2.0 + rnd() * 0.6;
        let r = 0.75 + rnd() * 0.35;
        let k = 0.28 + rnd() * 0.3;
        blob(pm, u + a.cos() * w * r, v + a.sin() * h * r, w * k, h * k, color, 0.0);
    }
}

/// Paints the body and head textures (RGBA, rows top to bottom, like a canvas).
pub fn paint_coat(c: &Coat) -> (Pixmap, Pixmap) {
    let mut b = Pixmap::new(TEX, TEX).unwrap();
    let mut h = Pixmap::new(TEX, TEX).unwrap();
    let fur = super::scene::hex(&c.fur);
    let fill = Color::from_rgba(fur.x, fur.y, fur.z, 1.0).unwrap();
    b.fill(fill);
    h.fill(fill);
    match c.pattern {
        "tabby" => {
            let st = c.stripe.as_deref().unwrap_or(&c.fur);
            for (y, len, dy) in [(0.2, 0.17, 0.05), (0.285, 0.1, 0.03), (0.37, 0.19, 0.06), (0.455, 0.12, 0.035), (0.54, 0.16, 0.05), (0.62, 0.09, 0.03)] {
                stripe(&mut b, 0.86, y + 0.02, 0.86 + len + 0.12, y - dy, 0.02, st);
                stripe(&mut b, 0.64, y + 0.02, 0.64 - len - 0.12, y - dy, 0.02, st);
            }
            stripe(&mut b, 0.75, 0.12, 0.75, 0.7, 0.02, st);
            stripe(&mut h, 0.75, 0.35, 0.75, 0.85, 0.022, st);
            stripe(&mut h, 0.68, 0.45, 0.62, 0.72, 0.016, st);
            stripe(&mut h, 0.82, 0.45, 0.88, 0.72, 0.016, st);
        }
        "calico" => {
            let (a, bb) = (c.patch_a.as_deref().unwrap(), c.patch_b.as_deref().unwrap());
            blob(&mut b, 0.04, 0.42, 0.15, 0.2, a, 0.0);
            blob(&mut b, 0.56, 0.22, 0.13, 0.13, bb, 0.0);
            blob(&mut b, 0.78, 0.5, 0.16, 0.22, bb, 0.0);
            blob(&mut b, 0.5, 0.56, 0.1, 0.12, a, 0.0);
            blob(&mut h, 0.11, 0.7, 0.13, 0.24, a, 0.3);
            blob(&mut h, 0.42, 0.72, 0.11, 0.22, bb, -0.3);
            blob(&mut h, 0.75, 0.5, 0.2, 0.3, bb, 0.0);
        }
        "tortie" => {
            let (a, bb) = (c.patch_a.as_deref().unwrap(), c.patch_b.as_deref().unwrap());
            let body = [
                (0.30, 0.66, 0.07, 0.07, a), (0.25, 0.60, 0.05, 0.05, a), (0.21, 0.52, 0.06, 0.06, bb), (0.26, 0.47, 0.04, 0.05, bb), (0.33, 0.48, 0.03, 0.04, bb),
                (0.08, 0.66, 0.05, 0.09, a), (0.43, 0.56, 0.04, 0.08, a), (0.12, 0.44, 0.02, 0.03, bb), (0.30, 0.24, 0.03, 0.04, bb), (0.16, 0.27, 0.03, 0.04, bb),
                (0.36, 0.18, 0.03, 0.035, bb), (0.20, 0.12, 0.03, 0.035, a), (0.62, 0.45, 0.07, 0.08, a), (0.80, 0.30, 0.06, 0.07, bb), (0.92, 0.55, 0.05, 0.06, a),
            ];
            for (n, (u, v, w, hh, col)) in body.iter().enumerate() {
                mottle(&mut b, *u, *v, *w, *hh, col, n as u32 + 1);
            }
            let head = [(0.335, 0.60, 0.06, 0.10, a), (0.14, 0.42, 0.035, 0.06, a), (0.46, 0.50, 0.02, 0.03, bb), (0.70, 0.70, 0.06, 0.08, a)];
            for (n, (u, v, w, hh, col)) in head.iter().enumerate() {
                mottle(&mut h, *u, *v, *w, *hh, col, n as u32 + 40);
            }
        }
        "points" => {
            let m = super::scene::hex(c.mask.as_deref().unwrap());
            let col = |a: f32| Color::from_rgba(m.x, m.y, m.z, a).unwrap();
            for off in [-1.0, 0.0, 1.0] {
                // translate((0.25+o)·T, (1-0.465)·T) · scale(0.18·T, 0.24·T); gradient and circle of radius 1
                let ts = Transform::from_row(0.18 * T, 0.0, 0.0, 0.24 * T, (0.25 + off) * T, (1.0 - 0.465) * T);
                let stops = vec![GradientStop::new(0.0, col(1.0)), GradientStop::new(0.62, col(1.0)), GradientStop::new(1.0, col(0.0))];
                let Some(shader) = RadialGradient::new(Point::from_xy(0.0, 0.0), 0.0, Point::from_xy(0.0, 0.0), 1.0, stops, SpreadMode::Pad, ts) else { continue };
                let mut p = Paint::default();
                p.shader = shader;
                p.anti_alias = true;
                let Some(circle) = PathBuilder::from_circle(0.0, 0.0, 1.0) else { continue };
                if let Some(path) = circle.transform(ts) {
                    h.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
                }
            }
        }
        _ => {}
    }
    (b, h)
}
