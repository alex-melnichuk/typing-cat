//! A minimal three.js-style scene graph: nodes with position/rotation (Euler XYZ)/scale
//! or an explicit matrix, and meshes with geometry and material (MeshBasicMaterial, i.e. unlit).

use super::geom::{ray_triangle, Geo};
use glam::{Mat4, Quat, Vec3};

pub type NodeId = usize;
pub type MeshId = usize;
pub type MatId = usize;

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Front,
    Back,
    Double,
}

#[derive(Clone)]
pub struct Material {
    pub color: Vec3,
    pub side: Side,
    pub vertex_colors: bool,
    /// 0 = no texture, 1 = body, 2 = head
    pub map: u8,
    pub poly_offset: Option<(f32, f32)>,
    /// below 1 the material is transparent: blended after the opaque meshes, back to front (three.js transparent + opacity)
    pub opacity: f32,
}

pub struct Node {
    pub parent: Option<NodeId>,
    pub pos: Vec3,
    pub rot: Vec3,
    pub scale: Vec3,
    /// matrixAutoUpdate = false: the matrix is set manually
    pub matrix: Option<Mat4>,
    pub visible: bool,
    pub world: Mat4,
    pub world_visible: bool,
}

pub struct Mesh {
    pub node: NodeId,
    pub geo: usize,
    pub mat: MatId,
    pub order: i32,
}

#[derive(Default)]
pub struct Scene {
    pub nodes: Vec<Node>,
    pub meshes: Vec<Mesh>,
    pub mats: Vec<Material>,
    pub geos: Vec<Geo>,
    /// geometries changed since the last frame (must be re-uploaded to the GPU)
    pub dirty_pos: Vec<bool>,
    pub dirty_color: Vec<bool>,
}

/// Parses a "#rrggbb" color (like THREE.Color.set without color management: just /255).
pub fn hex(s: &str) -> Vec3 {
    let s = s.trim_start_matches('#');
    let v = u32::from_str_radix(s, 16).unwrap_or(0);
    Vec3::new(((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0)
}

impl Scene {
    pub fn node(&mut self, parent: Option<NodeId>) -> NodeId {
        self.nodes.push(Node {
            parent,
            pos: Vec3::ZERO,
            rot: Vec3::ZERO,
            scale: Vec3::ONE,
            matrix: None,
            visible: true,
            world: Mat4::IDENTITY,
            world_visible: true,
        });
        self.nodes.len() - 1
    }
    pub fn geo(&mut self, g: Geo) -> usize {
        self.geos.push(g);
        self.dirty_pos.push(true);
        self.dirty_color.push(true);
        self.geos.len() - 1
    }
    pub fn mat(&mut self, color: &str, side: Side) -> MatId {
        self.mats.push(Material { color: hex(color), side, vertex_colors: false, map: 0, poly_offset: None, opacity: 1.0 });
        self.mats.len() - 1
    }
    /// A mesh as a separate node (in three.js a Mesh is also an Object3D).
    pub fn mesh(&mut self, parent: Option<NodeId>, geo: usize, mat: MatId) -> (MeshId, NodeId) {
        let n = self.node(parent);
        self.meshes.push(Mesh { node: n, geo, mat, order: 0 });
        (self.meshes.len() - 1, n)
    }
    pub fn mark_pos(&mut self, geo: usize) {
        self.dirty_pos[geo] = true;
    }

    /// World matrices (parents are created before their children, so a single pass suffices).
    pub fn update_world(&mut self) {
        for i in 0..self.nodes.len() {
            let n = &self.nodes[i];
            let local = n.matrix.unwrap_or_else(|| {
                Mat4::from_scale_rotation_translation(n.scale, Quat::from_euler(glam::EulerRot::XYZ, n.rot.x, n.rot.y, n.rot.z), n.pos)
            });
            let (pw, pv) = match n.parent {
                Some(p) => (self.nodes[p].world, self.nodes[p].world_visible),
                None => (Mat4::IDENTITY, true),
            };
            let n = &mut self.nodes[i];
            n.world = pw * local;
            n.world_visible = pv && n.visible;
        }
    }

    /// Whether `root` or any of its descendants contains a mesh hit by the ray.
    pub fn ray_hits(&self, o: Vec3, d: Vec3, root: NodeId) -> Option<(f32, MeshId)> {
        let mut best: Option<(f32, MeshId)> = None;
        for (mi, m) in self.meshes.iter().enumerate() {
            if !self.descends(m.node, root) {
                continue;
            }
            let w = self.nodes[m.node].world;
            let g = &self.geos[m.geo];
            let pts: Vec<Vec3> = (0..g.vertex_count()).map(|i| w.transform_point3(g.p(i))).collect();
            for t in g.idx.chunks(3) {
                if let Some(dist) = ray_triangle(o, d, pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]) {
                    if best.map_or(true, |b| dist < b.0) {
                        best = Some((dist, mi));
                    }
                }
            }
        }
        best
    }

    fn descends(&self, mut n: NodeId, root: NodeId) -> bool {
        loop {
            if n == root {
                return true;
            }
            match self.nodes[n].parent {
                Some(p) => n = p,
                None => return false,
            }
        }
    }
}
