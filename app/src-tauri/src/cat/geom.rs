//! Geometries and curves: exact ports of the corresponding three.js r128 classes
//! (SphereGeometry, ParametricGeometry, LatheGeometry, ExtrudeGeometry without bevel, BoxGeometry,
//! TubeGeometry, CatmullRomCurve3, QuadraticBezierCurve3, SplineCurve).

use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::PI;

/// CPU-side geometry: positions, optional UVs and vertex colors, triangle indices.
#[derive(Clone, Default)]
pub struct Geo {
    pub pos: Vec<f32>,
    pub uv: Option<Vec<f32>>,
    pub color: Option<Vec<f32>>,
    pub idx: Vec<u32>,
}

impl Geo {
    pub fn vertex_count(&self) -> usize {
        self.pos.len() / 3
    }
    pub fn p(&self, i: usize) -> Vec3 {
        Vec3::new(self.pos[i * 3], self.pos[i * 3 + 1], self.pos[i * 3 + 2])
    }
    pub fn set_p(&mut self, i: usize, v: Vec3) {
        self.pos[i * 3] = v.x;
        self.pos[i * 3 + 1] = v.y;
        self.pos[i * 3 + 2] = v.z;
    }
    pub fn translate(&mut self, d: Vec3) {
        for i in 0..self.vertex_count() {
            let v = self.p(i) + d;
            self.set_p(i, v);
        }
    }
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/* ---------- Curves ---------- */

pub trait Curve {
    fn point(&self, t: f32) -> Vec3;
    /// Curve.getTangent: finite difference, same as three.js
    fn tangent(&self, t: f32) -> Vec3 {
        let d = 0.0001;
        let (t1, t2) = ((t - d).max(0.0), (t + d).min(1.0));
        (self.point(t2) - self.point(t1)).normalize_or_zero()
    }
    fn points(&self, divisions: usize) -> Vec<Vec3> {
        (0..=divisions).map(|d| self.point(d as f32 / divisions as f32)).collect()
    }
}

/// Arc lengths (Curve.getLengths with arcLengthDivisions = 200) and the u → t mapping.
pub struct ArcLen {
    lengths: Vec<f32>,
}
impl ArcLen {
    pub fn new(c: &dyn Curve) -> Self {
        let n = 200;
        let mut lengths = vec![0.0];
        let mut last = c.point(0.0);
        let mut sum = 0.0;
        for p in 1..=n {
            let cur = c.point(p as f32 / n as f32);
            sum += cur.distance(last);
            lengths.push(sum);
            last = cur;
        }
        Self { lengths }
    }
    pub fn u_to_t(&self, u: f32) -> f32 {
        let al = &self.lengths;
        let il = al.len();
        let target = u * al[il - 1];
        let (mut low, mut high) = (0_i64, il as i64 - 1);
        while low <= high {
            let i = low + (high - low) / 2;
            let cmp = al[i as usize] - target;
            if cmp < 0.0 {
                low = i + 1;
            } else if cmp > 0.0 {
                high = i - 1;
            } else {
                high = i;
                break;
            }
        }
        let i = high.max(0) as usize;
        if al[i] == target {
            return i as f32 / (il - 1) as f32;
        }
        let (before, after) = (al[i], al[(i + 1).min(il - 1)]);
        let seg = after - before;
        let frac = if seg > 0.0 { (target - before) / seg } else { 0.0 };
        (i as f32 + frac) / (il - 1) as f32
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum CrType {
    Centripetal,
    CatmullRom(f32),
}

pub struct CatmullRom3 {
    pub points: Vec<Vec3>,
    pub kind: CrType,
}

fn cubic(x0: f32, x1: f32, t0: f32, t1: f32, t: f32) -> f32 {
    let c2 = -3.0 * x0 + 3.0 * x1 - 2.0 * t0 - t1;
    let c3 = 2.0 * x0 - 2.0 * x1 + t0 + t1;
    x0 + t0 * t + c2 * t * t + c3 * t * t * t
}
fn nonuniform(x0: f32, x1: f32, x2: f32, x3: f32, dt0: f32, dt1: f32, dt2: f32, t: f32) -> f32 {
    let mut t1 = (x1 - x0) / dt0 - (x2 - x0) / (dt0 + dt1) + (x2 - x1) / dt1;
    let mut t2 = (x2 - x1) / dt1 - (x3 - x1) / (dt1 + dt2) + (x3 - x2) / dt2;
    t1 *= dt1;
    t2 *= dt1;
    cubic(x1, x2, t1, t2, t)
}

impl Curve for CatmullRom3 {
    fn point(&self, t: f32) -> Vec3 {
        let pts = &self.points;
        let l = pts.len();
        let p = (l - 1) as f32 * t;
        let mut ip = p.floor() as usize;
        let mut w = p - ip as f32;
        if w == 0.0 && ip == l - 1 {
            ip = l - 2;
            w = 1.0;
        }
        let p0 = if ip > 0 { pts[ip - 1] } else { pts[0] - pts[1] + pts[0] };
        let p1 = pts[ip];
        let p2 = pts[(ip + 1).min(l - 1)];
        let p3 = if ip + 2 < l { pts[ip + 2] } else { pts[l - 1] - pts[l - 2] + pts[l - 1] };
        match self.kind {
            CrType::Centripetal => {
                let pw = 0.25;
                let mut dt0 = p0.distance_squared(p1).powf(pw);
                let mut dt1 = p1.distance_squared(p2).powf(pw);
                let mut dt2 = p2.distance_squared(p3).powf(pw);
                if dt1 < 1e-4 {
                    dt1 = 1.0;
                }
                if dt0 < 1e-4 {
                    dt0 = dt1;
                }
                if dt2 < 1e-4 {
                    dt2 = dt1;
                }
                Vec3::new(
                    nonuniform(p0.x, p1.x, p2.x, p3.x, dt0, dt1, dt2, w),
                    nonuniform(p0.y, p1.y, p2.y, p3.y, dt0, dt1, dt2, w),
                    nonuniform(p0.z, p1.z, p2.z, p3.z, dt0, dt1, dt2, w),
                )
            }
            CrType::CatmullRom(k) => Vec3::new(
                cubic(p1.x, p2.x, k * (p2.x - p0.x), k * (p3.x - p1.x), w),
                cubic(p1.y, p2.y, k * (p2.y - p0.y), k * (p3.y - p1.y), w),
                cubic(p1.z, p2.z, k * (p2.z - p0.z), k * (p3.z - p1.z), w),
            ),
        }
    }
}

pub struct QuadBezier3 {
    pub v0: Vec3,
    pub v1: Vec3,
    pub v2: Vec3,
}
impl Curve for QuadBezier3 {
    fn point(&self, t: f32) -> Vec3 {
        let k = 1.0 - t;
        self.v0 * (k * k) + self.v1 * (2.0 * k * t) + self.v2 * (t * t)
    }
}

/// SplineCurve (2D) → getPoints(n) points.
pub fn spline2_points(points: &[Vec2], n: usize) -> Vec<Vec2> {
    let l = points.len();
    let cr = |t: f32, p0: f32, p1: f32, p2: f32, p3: f32| {
        let v0 = (p2 - p0) * 0.5;
        let v1 = (p3 - p1) * 0.5;
        let (t2, t3) = (t * t, t * t * t);
        (2.0 * p1 - 2.0 * p2 + v0 + v1) * t3 + (-3.0 * p1 + 3.0 * p2 - 2.0 * v0 - v1) * t2 + v0 * t + p1
    };
    (0..=n)
        .map(|d| {
            let t = d as f32 / n as f32;
            let p = (l - 1) as f32 * t;
            let ip = p.floor() as usize;
            let w = p - ip as f32;
            let p0 = points[if ip == 0 { 0 } else { ip - 1 }];
            let p1 = points[ip.min(l - 1)];
            let p2 = points[if ip > l - 2 { l - 1 } else { ip + 1 }];
            let p3 = points[if ip + 3 > l { l - 1 } else { ip + 2 }];
            Vec2::new(cr(w, p0.x, p1.x, p2.x, p3.x), cr(w, p0.y, p1.y, p2.y, p3.y))
        })
        .collect()
}

/// profile() from cat-engine.js: turns a table into a function via a spline plus linear interpolation.
pub struct Profile {
    pts: Vec<Vec2>,
}
impl Profile {
    pub fn new(table: &[[f32; 2]]) -> Self {
        let p: Vec<Vec2> = table.iter().map(|a| Vec2::new(a[0], a[1])).collect();
        Self { pts: spline2_points(&p, 120) }
    }
    pub fn at(&self, x: f32) -> f32 {
        let pts = &self.pts;
        let mut i = 0;
        while i < pts.len() - 2 && pts[i + 1].x < x {
            i += 1;
        }
        let (a, b) = (pts[i], pts[i + 1]);
        let t = ((x - a.x) / (b.x - a.x).max(1e-6)).clamp(0.0, 1.0);
        a.y + (b.y - a.y) * t
    }
}

/* ---------- Geometries ---------- */

pub fn sphere(r: f32, ws: usize, hs: usize, phi_start: f32, phi_len: f32, theta_start: f32, theta_len: f32) -> Geo {
    let theta_end = (theta_start + theta_len).min(PI);
    let mut g = Geo { uv: Some(vec![]), ..Default::default() };
    let mut grid = vec![];
    let mut index = 0u32;
    for iy in 0..=hs {
        let v = iy as f32 / hs as f32;
        let u_off = if iy == 0 && theta_start == 0.0 {
            0.5 / ws as f32
        } else if iy == hs && theta_end == PI {
            -0.5 / ws as f32
        } else {
            0.0
        };
        let mut row = vec![];
        for ix in 0..=ws {
            let u = ix as f32 / ws as f32;
            let (ph, th) = (phi_start + u * phi_len, theta_start + v * theta_len);
            g.pos.extend([-r * ph.cos() * th.sin(), r * th.cos(), r * ph.sin() * th.sin()]);
            g.uv.as_mut().unwrap().extend([u + u_off, 1.0 - v]);
            row.push(index);
            index += 1;
        }
        grid.push(row);
    }
    for iy in 0..hs {
        for ix in 0..ws {
            let (a, b, c, d) = (grid[iy][ix + 1], grid[iy][ix], grid[iy + 1][ix], grid[iy + 1][ix + 1]);
            if iy != 0 || theta_start > 0.0 {
                g.idx.extend([a, b, d]);
            }
            if iy != hs - 1 || theta_end < PI {
                g.idx.extend([b, c, d]);
            }
        }
    }
    g
}

pub fn sphere_full(r: f32, ws: usize, hs: usize) -> Geo {
    sphere(r, ws, hs, 0.0, PI * 2.0, 0.0, PI)
}

pub fn parametric(f: impl Fn(f32, f32) -> Vec3, slices: usize, stacks: usize) -> Geo {
    let mut g = Geo { uv: Some(vec![]), ..Default::default() };
    for i in 0..=stacks {
        let v = i as f32 / stacks as f32;
        for j in 0..=slices {
            let u = j as f32 / slices as f32;
            let p = f(u, v);
            g.pos.extend([p.x, p.y, p.z]);
            g.uv.as_mut().unwrap().extend([u, v]);
        }
    }
    let sc = (slices + 1) as u32;
    for i in 0..stacks as u32 {
        for j in 0..slices as u32 {
            let a = i * sc + j;
            let b = i * sc + j + 1;
            let c = (i + 1) * sc + j + 1;
            let d = (i + 1) * sc + j;
            g.idx.extend([a, b, d, b, c, d]);
        }
    }
    g
}

pub fn lathe(points: &[Vec2], segments: usize) -> Geo {
    let mut g = Geo::default();
    let n = points.len();
    for i in 0..=segments {
        let phi = i as f32 / segments as f32 * PI * 2.0;
        let (s, c) = phi.sin_cos();
        for p in points {
            g.pos.extend([p.x * s, p.y, p.x * c]);
        }
    }
    for i in 0..segments {
        for j in 0..n - 1 {
            let base = (j + i * n) as u32;
            let (a, b, c, d) = (base, base + n as u32, base + n as u32 + 1, base + 1);
            g.idx.extend([a, b, d, b, c, d]);
        }
    }
    g
}

/// roundBox() from cat-engine.js: a rounded rectangle extruded by h,
/// rotated -90° around X (the top is at y = h).
pub fn round_box(w: f32, d: f32, r: f32, h: f32) -> Geo {
    let (a, b) = (w / 2.0, d / 2.0);
    let mut c: Vec<Vec2> = vec![];
    let quad = |c: &mut Vec<Vec2>, p0: Vec2, p1: Vec2, p2: Vec2| {
        for i in 1..=6 {
            let t = i as f32 / 6.0;
            let k = 1.0 - t;
            c.push(p0 * (k * k) + p1 * (2.0 * k * t) + p2 * (t * t));
        }
    };
    let v = Vec2::new;
    c.push(v(-a + r, -b));
    c.push(v(a - r, -b));
    quad(&mut c, v(a - r, -b), v(a, -b), v(a, -b + r));
    c.push(v(a, b - r));
    quad(&mut c, v(a, b - r), v(a, b), v(a - r, b));
    c.push(v(-a + r, b));
    quad(&mut c, v(-a + r, b), v(-a, b), v(-a, b - r));
    c.push(v(-a, -b + r));
    quad(&mut c, v(-a, -b + r), v(-a, -b), v(-a + r, -b));
    c.pop(); // last point == first
    let n = c.len() as u32;
    let mut g = Geo::default();
    // after rotateX(-90°): (x, y, z) → (x, z, -y)
    for z in [0.0, h] {
        for p in &c {
            g.pos.extend([p.x, z, -p.y]);
        }
    }
    // outline is counter-clockwise (in the shape plane); bottom (z=0) faces down, top (z=h) faces up
    for i in 1..n - 1 {
        g.idx.extend([0, i + 1, i]); // bottom
        g.idx.extend([n, n + i, n + i + 1]); // top
    }
    for i in 0..n {
        let j = (i + 1) % n;
        g.idx.extend([i, j, n + j, i, n + j, n + i]);
    }
    g
}

pub fn boxg(w: f32, h: f32, d: f32) -> Geo {
    let (x, y, z) = (w / 2.0, h / 2.0, d / 2.0);
    let mut g = Geo::default();
    // 6 faces of 4 vertices each, counter-clockwise when seen from outside
    let faces: [[Vec3; 4]; 6] = [
        [Vec3::new(x, -y, z), Vec3::new(x, -y, -z), Vec3::new(x, y, -z), Vec3::new(x, y, z)],
        [Vec3::new(-x, -y, -z), Vec3::new(-x, -y, z), Vec3::new(-x, y, z), Vec3::new(-x, y, -z)],
        [Vec3::new(-x, y, z), Vec3::new(x, y, z), Vec3::new(x, y, -z), Vec3::new(-x, y, -z)],
        [Vec3::new(-x, -y, -z), Vec3::new(x, -y, -z), Vec3::new(x, -y, z), Vec3::new(-x, -y, z)],
        [Vec3::new(-x, -y, z), Vec3::new(x, -y, z), Vec3::new(x, y, z), Vec3::new(-x, y, z)],
        [Vec3::new(x, -y, -z), Vec3::new(-x, -y, -z), Vec3::new(-x, y, -z), Vec3::new(x, y, -z)],
    ];
    for (fi, f) in faces.iter().enumerate() {
        for p in f {
            g.pos.extend([p.x, p.y, p.z]);
        }
        let b = fi as u32 * 4;
        g.idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    g
}

/// TubeGeometry(path, tubular, radius, radial, closed = false) with Frenet frames.
pub fn tube(path: &dyn Curve, tubular: usize, radius: f32, radial: usize) -> Geo {
    let arc = ArcLen::new(path);
    let tangents: Vec<Vec3> = (0..=tubular).map(|i| path.tangent(arc.u_to_t(i as f32 / tubular as f32))).collect();
    let mut normals = vec![Vec3::ZERO; tubular + 1];
    let mut binormals = vec![Vec3::ZERO; tubular + 1];
    let t0 = tangents[0];
    let (tx, ty, tz) = (t0.x.abs(), t0.y.abs(), t0.z.abs());
    let mut min = f32::MAX;
    let mut normal = Vec3::ZERO;
    if tx <= min {
        min = tx;
        normal = Vec3::X;
    }
    if ty <= min {
        min = ty;
        normal = Vec3::Y;
    }
    if tz <= min {
        normal = Vec3::Z;
    }
    let vec = t0.cross(normal).normalize();
    normals[0] = t0.cross(vec);
    binormals[0] = t0.cross(normals[0]);
    for i in 1..=tubular {
        normals[i] = normals[i - 1];
        let v = tangents[i - 1].cross(tangents[i]);
        if v.length() > f32::EPSILON {
            let v = v.normalize();
            let th = tangents[i - 1].dot(tangents[i]).clamp(-1.0, 1.0).acos();
            normals[i] = Mat4::from_axis_angle(v, th).transform_vector3(normals[i]);
        }
        binormals[i] = tangents[i].cross(normals[i]);
    }
    let mut g = Geo::default();
    for i in 0..=tubular {
        let p = path.point(arc.u_to_t(i as f32 / tubular as f32));
        let (n, b) = (normals[i], binormals[i]);
        for j in 0..=radial {
            let v = j as f32 / radial as f32 * PI * 2.0;
            let (s, c) = (v.sin(), -v.cos());
            let nn = (n * c + b * s).normalize();
            let q = p + nn * radius;
            g.pos.extend([q.x, q.y, q.z]);
        }
    }
    let r1 = (radial + 1) as u32;
    for j in 1..=tubular as u32 {
        for i in 1..=radial as u32 {
            let a = r1 * (j - 1) + (i - 1);
            let b = r1 * j + (i - 1);
            let c = r1 * j + i;
            let d = r1 * (j - 1) + i;
            g.idx.extend([a, b, d, b, c, d]);
        }
    }
    g
}

/* ---------- Ray-triangle intersection ---------- */

pub fn ray_triangle(o: Vec3, d: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    let e1 = b - a;
    let e2 = c - a;
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-9 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - a;
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t > 0.0).then_some(t)
}
