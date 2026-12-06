//! Headphones the cat wears while music plays: a port of buildPhones() in ui/cat-engine.js.
//! The models are read from ui/phones-data.js (the same file the website loads).

use super::geom::{self, CatmullRom3, CrType, Curve, Geo};
use super::scene::{MatId, NodeId, Scene, Side};
use glam::{Mat4, Quat, Vec3};
use serde_json::Value;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::OnceLock;

const HA: [f32; 3] = [0.86, 0.66, 0.7];
const DATA: &str = include_str!("../../../ui/phones-data.js");

/// The models from phones-data.js (the JSON array after `window.MURCHYK_PHONES =`).
pub fn models() -> &'static [Value] {
    static M: OnceLock<Vec<Value>> = OnceLock::new();
    M.get_or_init(|| {
        let start = DATA.find("= [").map(|i| i + 2).unwrap_or(0);
        let end = DATA.rfind(']').map(|i| i + 1).unwrap_or(DATA.len());
        serde_json::from_str(&DATA[start..end]).unwrap_or_default()
    })
}

fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/* ---------- geometry generators (identical to cat-engine.js) ---------- */

fn geo(pos: Vec<f32>, idx: Vec<u32>) -> Geo {
    Geo { pos, idx, ..Default::default() }
}

/// In the XY plane, around the z axis (like TorusGeometry).
fn torus_geo(rr: f32, r: f32, arc: f32) -> Geo {
    let (rs, ts) = (10u32, 48u32);
    let mut pos = vec![];
    let mut idx = vec![];
    for j in 0..=rs {
        for i in 0..=ts {
            let u = i as f32 / ts as f32 * arc;
            let v = j as f32 / rs as f32 * PI * 2.0;
            pos.extend([(rr + r * v.cos()) * u.cos(), (rr + r * v.cos()) * u.sin(), r * v.sin()]);
        }
    }
    for j in 1..=rs {
        for i in 1..=ts {
            let a = (ts + 1) * j + i - 1;
            let b = (ts + 1) * (j - 1) + i - 1;
            let c = (ts + 1) * (j - 1) + i;
            let d = (ts + 1) * j + i;
            idx.extend([a, b, d, b, c, d]);
        }
    }
    geo(pos, idx)
}

/// Along y, with caps.
fn cyl_geo(r_top: f32, r_bot: f32, h: f32, n: u32) -> Geo {
    let mut pos = vec![0.0, h / 2.0, 0.0, 0.0, -h / 2.0, 0.0];
    let mut idx = vec![];
    for i in 0..n {
        let a = i as f32 / n as f32 * PI * 2.0;
        pos.extend([r_top * a.sin(), h / 2.0, r_top * a.cos(), r_bot * a.sin(), -h / 2.0, r_bot * a.cos()]);
    }
    for i in 0..n {
        let (t0, t1) = (2 + 2 * i, 2 + 2 * ((i + 1) % n));
        let (b0, b1) = (t0 + 1, t1 + 1);
        idx.extend([t0, b0, t1, t1, b0, b1, 0, t0, t1, 1, b1, b0]);
    }
    geo(pos, idx)
}

fn disc_geo(r: f32, n: u32) -> Geo {
    let mut pos = vec![0.0, 0.0, 0.0];
    let mut idx = vec![];
    for i in 0..n {
        let a = i as f32 / n as f32 * PI * 2.0;
        pos.extend([a.cos() * r, a.sin() * r, 0.0]);
        idx.extend([0, 1 + i, 1 + (i + 1) % n]);
    }
    geo(pos, idx)
}

/// Outline of a rounded rectangle, half sizes a × b, corner radius r.
fn round_rect(a: f32, b: f32, r: f32) -> Vec<(f32, f32)> {
    let mut pts = vec![];
    for (cx, cy, q) in [(a - r, b - r, 0.0), (-a + r, b - r, 1.0), (-a + r, -b + r, 2.0), (a - r, -b + r, 3.0)] {
        for i in 0..=8 {
            let t = (q + i as f32 / 8.0) * PI / 2.0;
            pts.push((cx + t.cos() * r, cy + t.sin() * r));
        }
    }
    pts
}

/// A rounded rectangle extruded along +z from 0 to depth, edges rounded by bev.
fn puck_geo(w: f32, h: f32, r: f32, depth: f32, bev: f32) -> Geo {
    let s = 4;
    let mut rings = vec![];
    for j in 0..=s {
        let t = j as f32 / s as f32 * PI / 2.0;
        rings.push((-bev * t.cos(), bev * t.sin()));
    }
    for j in 0..=s {
        let t = j as f32 / s as f32 * PI / 2.0;
        rings.push((depth + bev * t.sin(), bev * t.cos()));
    }
    let (a, b) = (w / 2.0, h / 2.0);
    let rr = r.min(a).min(b);
    let mut pos = vec![];
    let mut idx = vec![];
    let mut n = 0u32;
    for &(z, e) in &rings {
        let o = round_rect(a + e, b + e, rr + e);
        n = o.len() as u32;
        for (x, y) in o {
            pos.extend([x, y, z]);
        }
    }
    for k in 0..rings.len() as u32 - 1 {
        for i in 0..n {
            let p = k * n + i;
            let q = k * n + (i + 1) % n;
            idx.extend([p, q, p + n, q, q + n, p + n]);
        }
    }
    let back = (pos.len() / 3) as u32;
    pos.extend([0.0, 0.0, rings[0].0]);
    let front = back + 1;
    pos.extend([0.0, 0.0, rings[rings.len() - 1].0]);
    let last = (rings.len() as u32 - 1) * n;
    for i in 0..n {
        idx.extend([back, (i + 1) % n, i, front, last + i, last + (i + 1) % n]);
    }
    geo(pos, idx)
}

/* ---------- building a model ---------- */

struct B<'a> {
    sc: &'a mut Scene,
    c: &'a Value,
    mats: HashMap<String, MatId>,
    sph: usize,
}

impl B<'_> {
    fn mat(&mut self, k: &str) -> MatId {
        if let Some(&m) = self.mats.get(k) {
            return m;
        }
        let col = self.c["col"][k].as_str().unwrap_or("#ff00ff").to_string();
        let m = self.sc.mat(&col, Side::Double);
        self.mats.insert(k.to_string(), m);
        m
    }
    fn put(&mut self, g: usize, k: &str, parent: NodeId, p: Vec3, s: Vec3) -> NodeId {
        let m = self.mat(k);
        let (_, n) = self.sc.mesh(Some(parent), g, m);
        self.sc.nodes[n].pos = p;
        self.sc.nodes[n].scale = s;
        n
    }
    fn put_geo(&mut self, g: Geo, k: &str, parent: NodeId, p: Vec3, s: Vec3) -> NodeId {
        let gi = self.sc.geo(g);
        self.put(gi, k, parent, p, s)
    }
    #[allow(clippy::too_many_arguments)]
    fn e(&mut self, k: &str, parent: NodeId, x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32) -> NodeId {
        let g = self.sph;
        self.put(g, k, parent, v3(x, y, z), v3(sx, sy, sz))
    }
    fn tube(&mut self, k: &str, parent: NodeId, pts: Vec<Vec3>, r: f32) {
        let segs = 24.max(pts.len() * 8);
        let g = geom::tube(&CatmullRom3 { points: pts, kind: CrType::Centripetal }, segs, r, 10);
        self.put_geo(g, k, parent, Vec3::ZERO, Vec3::ONE);
    }
    fn f(&self, k: &str, d: f32) -> f32 {
        self.c[k].as_f64().map_or(d, |v| v as f32)
    }
    fn b(&self, k: &str) -> bool {
        self.c[k].as_bool().unwrap_or(false)
    }
}

/// Builds model `c` under `parent` and returns its root node.
pub fn build(sc: &mut Scene, parent: NodeId, c: &Value) -> NodeId {
    let sph = sc.geo(geom::sphere_full(1.0, 20, 14));
    let root = sc.node(Some(parent));
    let mut b = B { sc, c, mats: HashMap::new(), sph };
    let one = Vec3::ONE;

    if c["kind"].as_str() == Some("walkman") {
        let pts: Vec<Vec3> = (0..15)
            .map(|i| {
                let a = 0.12 + i as f32 / 14.0 * (PI - 0.24);
                let q = a.cos();
                v3(q * 0.96, 0.1 + a.sin() * 0.76, 0.12 - 0.1 * q.powi(4))
            })
            .collect();
        let g = geom::tube(&CatmullRom3 { points: pts, kind: CrType::Centripetal }, 64, 0.022, 12);
        b.put_geo(g, "band", root, Vec3::ZERO, one);
        for s in [-1.0_f32, 1.0] {
            b.e("band", root, s * 0.97, 0.08, 0.02, 0.05, 0.12, 0.12);
            let n = b.e("cushion", root, s * 0.93, 0.08, 0.04, 0.1, 0.22, 0.22);
            b.sc.nodes[n].rot.y = s * 0.3;
        }
        return root;
    }

    let r = b.f("r", 0.27);
    let ov = b.f("oval", 1.0);
    let rect = b.b("rect");
    let (w, hh) = (2.0 * r, 2.0 * r * ov);
    let corner = if rect { r * 0.45 } else { r };
    let ct = b.f("cushT", 0.07);
    let depth = b.f("depth", 0.1);
    let fluffy = b.b("fluffy");
    let logo = c["logo"].as_str().unwrap_or("");
    let mut tops = vec![];
    for s in [-1.0_f32, 1.0] {
        // the cup sits on the head: contact point on the head ellipsoid, local +z = surface normal, pressed in a little
        let swung = b.b("dj") && s == 1.0;
        let yc = if swung { 0.42 } else { b.f("yc", 0.04) };
        let zc = if swung { -0.42 } else { b.f("zc", 0.2) };
        let xc = s * HA[0] * (1.0 - (yc / HA[1]).powi(2) - (zc / HA[2]).powi(2)).max(0.02).sqrt();
        let n = v3(xc / HA[0].powi(2), yc / HA[1].powi(2), zc / HA[2].powi(2)).normalize();
        let g = b.sc.node(Some(root));
        let m = Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::Z, n), v3(xc, yc, zc) - n * b.f("sink", 0.035));
        b.sc.nodes[g].matrix = Some(m);
        if fluffy {
            for i in 0..46 {
                let a = i as f32 * 2.39996;
                let rr = (i as f32 / 46.0).sqrt() * r * 1.05;
                b.e("cup", g, a.cos() * rr, a.sin() * rr * ov, 0.12 + (1.0 - rr / r) * 0.12, 0.09, 0.09, 0.08);
            }
            b.e("cup2", g, 0.0, 0.0, 0.1, r * 1.02, r * ov * 1.02, 0.14);
        } else {
            b.put_geo(torus_geo(r * 0.8, ct, PI * 2.0), "cushion", g, v3(0.0, 0.0, ct * 0.7), v3(1.0, ov, 1.0));
            b.put_geo(disc_geo(r * 0.8, 32), "fabric", g, v3(0.0, 0.0, ct * 0.3), v3(1.0, ov, 1.0));
            let z0 = ct * 1.3;
            let zf = z0 + depth + 0.035;
            let zl = zf + 0.035;
            b.put_geo(puck_geo(w * 0.9, hh * 0.9, corner * 0.9, depth, 0.035), "shell", g, v3(0.0, 0.0, z0), one);
            if !rect {
                b.put_geo(torus_geo(r * 0.93, 0.02, PI * 2.0), "ring", g, v3(0.0, 0.0, zf - 0.01), v3(1.0, ov, 1.0));
            }
            b.put_geo(puck_geo(w * 0.66, hh * 0.66, corner * 0.66, 0.02, 0.012), "cap", g, v3(0.0, 0.0, zf), one);
            if b.b("led") {
                b.put_geo(torus_geo(r * 0.72, 0.016, PI * 2.0), "led", g, v3(0.0, 0.0, zl - 0.005), v3(1.0, ov, 1.0));
            }
            if logo == "paw" {
                b.e("logo", g, 0.0, -0.03, zl, 0.055, 0.045, 0.012);
                for (x, y) in [(-0.07, 0.035), (-0.025, 0.07), (0.025, 0.07), (0.07, 0.035)] {
                    b.e("logo", g, x, y, zl, 0.022, 0.026, 0.012);
                }
            }
            if logo == "ring" {
                b.put_geo(torus_geo(0.07, 0.014, PI * 2.0), "logo", g, v3(0.0, 0.0, zl), one);
                b.e("logo", g, 0.0, 0.0, zl - 0.004, 0.025, 0.025, 0.01);
            }
            if logo == "grille" {
                for i in -9..=9 {
                    for j in -12..=12 {
                        let (x, y) = (i as f32 * 0.055, j as f32 * 0.055);
                        if (x / (r * 0.6)).powi(2) + (y / (r * 0.6 * ov)).powi(2) < 1.0 {
                            b.e("logo", g, x, y, zl - 0.004, 0.015, 0.015, 0.008);
                        }
                    }
                }
            }
            if b.b("crown") {
                b.put_geo(cyl_geo(0.045, 0.045, 0.06, 20), "ring", g, v3(r * 0.55, hh * 0.48, z0 + depth * 0.6), one);
            }
            if b.b("buttons") {
                for x in [-0.08, 0.0, 0.08] {
                    b.put_geo(geom::boxg(0.045, 0.03, 0.04), "led", g, v3(x, -hh * 0.47, z0 + depth * 0.6), one);
                }
            }
        }
        // fork and slider; the band starts at the top of the slider
        let zm = if fluffy { 0.1 } else { ct * 1.3 + depth * 0.5 };
        let top = if b.b("yoke") {
            let yr = r * 1.1;
            let y0 = yr * ov;
            let len = b.f("slider", 0.06);
            b.put_geo(torus_geo(yr, 0.024, PI), "metal", g, v3(0.0, 0.0, zm), v3(1.0, ov, 1.0));
            for sx in [-1.0_f32, 1.0] {
                let n = b.put_geo(cyl_geo(0.035, 0.035, 0.05, 14), "screw", g, v3(sx * yr, 0.0, zm), one);
                b.sc.nodes[n].rot.z = PI / 2.0;
            }
            b.put_geo(cyl_geo(0.022, 0.022, len, 10), "metal", g, v3(0.0, y0 + len / 2.0, zm), one);
            for i in 1..4 {
                let n = b.put_geo(torus_geo(0.026, 0.008, PI * 2.0), "screw", g, v3(0.0, y0 + len * i as f32 / 4.0, zm), one);
                b.sc.nodes[n].rot.x = PI / 2.0;
            }
            v3(0.0, y0 + len, zm)
        } else {
            v3(0.0, hh * 0.46, zm)
        };
        tops.push(m.transform_point3(top));
        // cable: down from the cup, then into the body behind the chest, so its end stays hidden however the head turns
        if b.b("cable") && s == -1.0 {
            let p0 = m.transform_point3(v3(0.0, -hh * 0.5, zm));
            let path = CatmullRom3 {
                points: vec![
                    p0,
                    p0 + v3(-0.02, -0.22, -0.05),
                    p0 + v3(0.05, -0.5, -0.25),
                    v3(p0.x * 0.6, p0.y - 0.85, p0.z - 0.5),
                    v3(p0.x * 0.15, p0.y - 1.25, -0.55),
                ],
                kind: CrType::Centripetal,
            };
            if b.b("coil") {
                let u0 = 0.12;
                let mut pts = vec![];
                for i in 0..=200 {
                    let u = u0 + i as f32 / 200.0 * (1.0 - u0);
                    let p = path.point(u);
                    let t = path.tangent(u);
                    let nx = t.cross(Vec3::Y).normalize();
                    let ny = nx.cross(t).normalize();
                    let a = i as f32 / 200.0 * PI * 2.0 * 16.0;
                    let rr = 0.035 * (i as f32 / 8.0).min(1.0);
                    pts.push(p + nx * (a.cos() * rr) + ny * (a.sin() * rr));
                }
                let straight: Vec<Vec3> = (0..7).map(|i| path.point(i as f32 / 6.0 * u0)).collect();
                b.tube("cable", root, straight, 0.016);
                b.tube("cable", root, pts, 0.011);
            } else {
                let g2 = geom::tube(&path, 48, 0.022, 10);
                b.put_geo(g2, "cable", root, Vec3::ZERO, one);
            }
            b.put_geo(cyl_geo(0.035, 0.035, 0.08, 12), "shell", root, p0 + v3(0.01, -0.05, 0.03), one);
        }
        if b.b("mic") && s == 1.0 {
            let p0 = m.transform_point3(v3(r * 0.5, -hh * 0.2, zm));
            b.tube("mic", root, vec![p0, p0 + v3(-0.1, -0.15, 0.25), p0 + v3(-0.4, -0.25, 0.48), v3(0.25, -0.3, 0.7)], 0.025);
            b.e("micTip", root, 0.23, -0.3, 0.71, 0.07, 0.06, 0.06);
        }
    }

    // headband: follows the skull in the plane z = zb, just its own thickness above it, down to the cup tops
    let (l, rt) = (tops[0], tops[1]);
    let zb = b.f("zb", -0.27);
    let band_r = b.f("bandR", 0.04);
    let pad = b.f("pad", 0.0);
    let k = (1.0 - (zb / HA[2]).powi(2)).sqrt();
    let (ax, by) = (HA[0] * k, HA[1] * k);
    let arc = |lift: f32, a0: f32, n: usize| -> Vec<Vec3> {
        let off = if pad != 0.0 { pad * 1.6 } else { 0.0 } + band_r + 0.012 + lift;
        let a_e = ((l.y.min(rt.y) + 0.06) / (by + off)).clamp(0.2, 0.98).asin();
        let mut pts = vec![];
        if a0 == 0.0 {
            pts.push(l);
        }
        for i in 0..=n {
            let a = PI - a_e - i as f32 / n as f32 * (PI - 2.0 * a_e);
            if a0 == 0.0 || (a >= a0 && a <= PI - a0) {
                pts.push(v3(a.cos() * (ax + off), a.sin() * (by + off), zb));
            }
        }
        if a0 == 0.0 {
            pts.push(rt);
        }
        pts
    };
    match c["band"].as_str().unwrap_or("single") {
        "double" => {
            for dz in [-0.04, 0.04] {
                let pts = arc(0.0, 0.0, 24).into_iter().map(|p| p + v3(0.0, 0.0, dz)).collect();
                b.tube("band", root, pts, band_r * 0.6);
            }
            for p in arc(0.0, 0.5, 6) {
                let n = b.put_geo(cyl_geo(band_r * 0.5, band_r * 0.5, 0.1, 8), "accent", root, p, one);
                b.sc.nodes[n].rot.x = PI / 2.0;
            }
        }
        "knit" => {
            for (i, p) in arc(0.0, 0.0, 40).into_iter().enumerate() {
                b.e(if i % 2 == 1 { "band" } else { "band2" }, root, p.x, p.y, p.z, 0.05, 0.05, 0.05);
            }
        }
        _ => b.tube("band", root, arc(0.0, 0.0, 24), band_r),
    }
    if pad != 0.0 {
        let lift = -(band_r + pad * 0.6);
        b.tube("pad", root, arc(lift, 0.55, 24), pad);
        let seam = arc(lift, 0.6, 24).into_iter().map(|p| p + v3(0.0, 0.0, pad * 0.95)).collect();
        b.tube("seam", root, seam, 0.008);
    }
    if b.b("catEars") {
        let a = arc(0.0, 0.0, 24);
        for s in [-1.0_f32, 1.0] {
            let p = a[if s < 0.0 { 9 } else { a.len() - 10 }];
            let n = b.put_geo(cyl_geo(0.0, 0.11, 0.2, 20), "band", root, p + v3(0.0, 0.08, 0.0), v3(1.0, 1.0, 0.5));
            b.sc.nodes[n].rot.z = -s * 0.35;
            let n = b.put_geo(cyl_geo(0.0, 0.06, 0.12, 20), "logo", root, p + v3(-s * 0.005, 0.07, 0.04), v3(1.0, 1.0, 0.4));
            b.sc.nodes[n].rot.z = -s * 0.35;
        }
    }
    root
}

#[cfg(test)]
mod tests {
    #[test]
    fn data_parses() {
        let m = super::models();
        assert_eq!(m.len(), 11);
        assert!(m.iter().all(|p| p["id"].is_string()));
    }
}
