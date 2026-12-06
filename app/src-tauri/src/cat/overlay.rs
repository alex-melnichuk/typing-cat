//! Overlays drawn on top of the scene, mirroring the DOM elements in cat-engine.js: the key-letter chip (.kchip),
//! the "Z Z Z" while sleeping (.zzz) and hearts (.heart). They are rasterized on the CPU into textures.

use super::engine::Overlay;
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Transform};

static NOTO: &[u8] = include_bytes!("../../fonts/NotoSans-Bold.ttf");
static DEJAVU: &[u8] = include_bytes!("../../fonts/DejaVuSans-Bold.ttf");

/// CSS ease-out = cubic-bezier(0, 0, .58, 1)
pub fn ease_out(x: f32) -> f32 {
    bezier(0.0, 0.0, 0.58, 1.0, x)
}
/// CSS ease-in-out = cubic-bezier(.42, 0, .58, 1)
pub fn ease_in_out(x: f32) -> f32 {
    bezier(0.42, 0.0, 0.58, 1.0, x)
}
/// CSS ease = cubic-bezier(.25, .1, .25, 1)
pub fn ease(x: f32) -> f32 {
    bezier(0.25, 0.1, 0.25, 1.0, x)
}
fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let f = |t: f32, a: f32, b: f32| 3.0 * (1.0 - t) * (1.0 - t) * t * a + 3.0 * (1.0 - t) * t * t * b + t * t * t;
    // find t such that x(t) = x (bisection; the curve is monotonic)
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..30 {
        let mid = (lo + hi) / 2.0;
        if f(mid, x1, x2) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    f((lo + hi) / 2.0, y1, y2)
}

pub struct Fonts {
    noto: fontdue::Font,
    dejavu: fontdue::Font,
}

/// A raster image (premultiplied RGBA) and its size in CSS pixels.
pub struct Sprite {
    pub pm: Pixmap,
    pub w: f32,
    pub h: f32,
}

/// A quad to draw: sprite key, top-left corner and size (CSS pixels), and opacity.
pub struct Quad {
    pub key: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub opacity: f32,
}

fn rgba(hex: &str) -> [f32; 3] {
    let v = super::scene::hex(hex);
    [v.x, v.y, v.z]
}

impl Fonts {
    pub fn new() -> Self {
        let s = fontdue::FontSettings::default();
        Self { noto: fontdue::Font::from_bytes(NOTO, s).unwrap(), dejavu: fontdue::Font::from_bytes(DEJAVU, fontdue::FontSettings::default()).unwrap() }
    }
    fn font_for(&self, c: char) -> &fontdue::Font {
        if self.noto.lookup_glyph_index(c) != 0 { &self.noto } else { &self.dejavu }
    }
    /// Ascent and descent of the primary font (for line-height: normal / 1).
    fn ascent(&self, px: f32) -> (f32, f32) {
        let m = self.noto.horizontal_line_metrics(px).unwrap();
        (m.ascent, -m.descent)
    }
    pub fn width(&self, text: &str, px: f32) -> f32 {
        text.chars().map(|c| self.font_for(c).metrics(c, px).advance_width).sum()
    }
    /// Draws text with the baseline at (x, y) in image pixels; px is the font size in image pixels.
    fn draw(&self, pm: &mut Pixmap, text: &str, x: f32, y: f32, px: f32, color: [f32; 3]) {
        let mut pen = x;
        let (w, h) = (pm.width() as i32, pm.height() as i32);
        let data = pm.data_mut();
        for c in text.chars() {
            let f = self.font_for(c);
            let (m, cov) = f.rasterize(c, px);
            let gx = (pen + m.xmin as f32).round() as i32;
            let gy = (y - m.height as f32 - m.ymin as f32).round() as i32;
            for row in 0..m.height as i32 {
                for col in 0..m.width as i32 {
                    let (dx, dy) = (gx + col, gy + row);
                    if dx < 0 || dy < 0 || dx >= w || dy >= h {
                        continue;
                    }
                    let a = cov[(row * m.width as i32 + col) as usize] as f32 / 255.0;
                    if a <= 0.0 {
                        continue;
                    }
                    let i = ((dy * w + dx) * 4) as usize;
                    for ch in 0..3 {
                        let d = data[i + ch] as f32 / 255.0;
                        data[i + ch] = ((color[ch] * a + d * (1.0 - a)) * 255.0).round() as u8;
                    }
                    let d = data[i + 3] as f32 / 255.0;
                    data[i + 3] = ((a + d * (1.0 - a)) * 255.0).round() as u8;
                }
            }
            pen += m.advance_width;
        }
    }

    /// .kchip: font 700 14px/1, padding 4px 7px, 2px #2a2826 border, 8px border radius, #fbf9f4 background.
    pub fn chip(&self, text: &str, dpr: f32) -> Sprite {
        let px = 14.0;
        let tw = self.width(text, px);
        let (w, h) = (tw + 14.0 + 4.0, px + 8.0 + 4.0);
        let mut pm = Pixmap::new((w * dpr).ceil() as u32, (h * dpr).ceil() as u32).unwrap();
        let rr = |x: f32, y: f32, w: f32, h: f32, r: f32| {
            let mut b = PathBuilder::new();
            b.move_to(x + r, y);
            b.line_to(x + w - r, y);
            b.quad_to(x + w, y, x + w, y + r);
            b.line_to(x + w, y + h - r);
            b.quad_to(x + w, y + h, x + w - r, y + h);
            b.line_to(x + r, y + h);
            b.quad_to(x, y + h, x, y + h - r);
            b.line_to(x, y + r);
            b.quad_to(x, y, x + r, y);
            b.close();
            b.finish()
        };
        let fill = |pm: &mut Pixmap, path: Option<tiny_skia::Path>, c: [f32; 3]| {
            let mut p = Paint::default();
            p.set_color(Color::from_rgba(c[0], c[1], c[2], 1.0).unwrap());
            p.anti_alias = true;
            if let Some(path) = path {
                pm.fill_path(&path, &p, FillRule::Winding, Transform::from_scale(dpr, dpr), None);
            }
        };
        fill(&mut pm, rr(0.0, 0.0, w, h, 8.0), rgba("#2a2826"));
        fill(&mut pm, rr(2.0, 2.0, w - 4.0, h - 4.0, 6.0), rgba("#fbf9f4"));
        let (asc, desc) = self.ascent(px);
        let base = 2.0 + 4.0 + (px - (asc + desc)) / 2.0 + asc;
        self.draw(&mut pm, text, 9.0 * dpr, base * dpr, px * dpr, rgba("#2a2826"));
        Sprite { pm, w, h }
    }

    /// A single glyph on a line with line-height: normal; the sprite's (x, y) is the top-left corner of the line.
    pub fn glyph(&self, c: char, px: f32, line_px: f32, color: &str, dpr: f32) -> Sprite {
        let s = c.to_string();
        let w = self.width(&s, px).max(1.0);
        let (asc, desc) = self.ascent(line_px);
        let h = asc + desc;
        let mut pm = Pixmap::new((w * dpr).ceil() as u32 + 2, (h * dpr).ceil() as u32 + 2).unwrap();
        self.draw(&mut pm, &s, 0.0, asc * dpr, px * dpr, rgba(color));
        Sprite { pm, w: w + 2.0 / dpr, h: h + 2.0 / dpr }
    }
}

/// Converts engine overlays into quads. `make` creates the sprite if it is not cached yet
/// and returns its size.
pub fn layout(items: &[Overlay], fonts: &Fonts, mut size_of: impl FnMut(&str, &dyn Fn() -> Sprite) -> (f32, f32), dpr: f32) -> Vec<Quad> {
    let mut out = vec![];
    for it in items {
        match it {
            Overlay::Chip { text, x, y, opacity } => {
                let key = format!("chip:{text}");
                let (w, h) = size_of(&key, &|| fonts.chip(text, dpr));
                out.push(Quad { key, x: x - w / 2.0, y: y - h, w, h, opacity: *opacity });
            }
            Overlay::Heart { x, y, opacity } => {
                let (w, h) = size_of("heart", &|| fonts.glyph('♥', 22.0, 22.0, "#e8647a", dpr));
                out.push(Quad { key: "heart".into(), x: *x, y: *y, w, h, opacity: *opacity });
            }
            Overlay::Zzz { x, y, since } => {
                // three "Z"s (22, 17.6, 13.2 px) on a shared baseline; `zz` animation of 2.4 s with delays of 0/.4/.8 s
                let (asc22, _) = fonts.ascent(22.0);
                let mut pen = *x;
                for (i, px) in [22.0_f32, 17.6, 13.2].into_iter().enumerate() {
                    let key = format!("z{i}");
                    let (asc, _) = fonts.ascent(px);
                    let (w, h) = size_of(&key, &|| fonts.glyph('Z', px, px, "#7c8cab", dpr));
                    let delay = i as f64 * 400.0;
                    let (dy, op) = if *since < delay {
                        (0.0, 1.0)
                    } else {
                        let ph = (((since - delay) / 2400.0) % 1.0) as f32;
                        if ph < 0.5 {
                            let e = ease_in_out(ph / 0.5);
                            (-10.0 * e, 0.3 + 0.7 * e)
                        } else {
                            let e = ease_in_out((ph - 0.5) / 0.5);
                            (-10.0 + 10.0 * e, 1.0 - 0.7 * e)
                        }
                    };
                    out.push(Quad { key, x: pen, y: y + asc22 - asc + dy, w, h, opacity: op });
                    pen += fonts.width("Z", px);
                }
            }
        }
    }
    out
}
