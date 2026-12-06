//! Scene rendering with OpenGL (glow): unlit MeshBasicMaterial, MSAA anti-aliasing,
//! outlines in a separate pass (as in cat-engine.js), and overlays as textured quads.

use super::engine::Cat;
use super::overlay::{Fonts, Quad, Sprite};
use super::scene::Side;
use glow::HasContext;
use std::collections::HashMap;

const MESH_VS: &str = r#"
in vec3 aPos; in vec3 aColor; in vec2 aUv;
uniform mat4 uMvp;
out vec3 vColor; out vec2 vUv;
void main(){ vColor = aColor; vUv = aUv; gl_Position = uMvp * vec4(aPos, 1.0); }"#;
const MESH_FS: &str = r#"
in vec3 vColor; in vec2 vUv;
uniform vec3 uColor; uniform float uUseMap; uniform sampler2D uMap; uniform float uOpacity; uniform float uAlpha;
out vec4 frag;
void main(){
  vec3 c = uColor * vColor;
  if (uUseMap > 0.5) c *= texture(uMap, vUv).rgb;
  frag = vec4(c * uAlpha, uAlpha) * uOpacity;
}"#;
const QUAD_VS: &str = r#"
in vec2 aPos; out vec2 v;
uniform vec4 uRect;
void main(){ v = aPos; vec2 p = uRect.xy + aPos * uRect.zw; gl_Position = vec4(p, 0.0, 1.0); }"#;
const OUTLINE_FS: &str = r#"
in vec2 v; uniform sampler2D uMap; uniform vec2 uPx; uniform vec3 uRim; uniform float uOpacity;
out vec4 frag;
void main(){
  vec4 c = texture(uMap, v); float a = 0.0;
  for (int i = 0; i < 8; i++) { float k = float(i) * 0.7853982; a = max(a, texture(uMap, v + vec2(cos(k), sin(k)) * uPx).a); }
  frag = vec4(c.rgb + uRim * a * (1.0 - c.a), c.a + a * (1.0 - c.a)) * uOpacity;
}"#;
const SPRITE_FS: &str = r#"
in vec2 v; uniform sampler2D uMap; uniform float uOpacity;
out vec4 frag;
void main(){ frag = texture(uMap, vec2(v.x, 1.0 - v.y)) * uOpacity; }"#;

struct GpuGeo {
    vao: glow::VertexArray,
    pos: glow::Buffer,
    color: Option<glow::Buffer>,
    count: i32,
}

struct Prog {
    p: glow::Program,
    u: HashMap<&'static str, glow::UniformLocation>,
}

struct Target {
    w: i32,
    h: i32,
    msaa_fbo: glow::Framebuffer,
    msaa_color: glow::Renderbuffer,
    msaa_depth: glow::Renderbuffer,
    fbo: glow::Framebuffer,
    tex: glow::Texture,
}

pub struct Gl {
    pub gl: glow::Context,
    mesh: Prog,
    outline: Prog,
    sprite: Prog,
    geos: Vec<GpuGeo>,
    quad: (glow::VertexArray, glow::Buffer),
    tex: [glow::Texture; 2],
    target: Option<Target>,
    sprites: HashMap<String, (glow::Texture, f32, f32, u64)>,
    frame_no: u64,
    pub fonts: Fonts,
    /// snapshot mode: render into this (MSAA) buffer instead of the window and read back from it
    offscreen: Option<Target>,
}

unsafe fn compile(gl: &glow::Context, header: &str, vs: &str, fs: &str, names: &[&'static str], attribs: &[&str]) -> Prog {
    let p = gl.create_program().unwrap();
    for (src, kind) in [(vs, glow::VERTEX_SHADER), (fs, glow::FRAGMENT_SHADER)] {
        let s = gl.create_shader(kind).unwrap();
        gl.shader_source(s, &format!("{header}{src}"));
        gl.compile_shader(s);
        if !gl.get_shader_compile_status(s) {
            panic!("shader: {}", gl.get_shader_info_log(s));
        }
        gl.attach_shader(p, s);
    }
    for (i, a) in attribs.iter().enumerate() {
        gl.bind_attrib_location(p, i as u32, a);
    }
    gl.link_program(p);
    if !gl.get_program_link_status(p) {
        panic!("link: {}", gl.get_program_info_log(p));
    }
    let mut u = HashMap::new();
    for n in names {
        if let Some(l) = gl.get_uniform_location(p, n) {
            u.insert(*n, l);
        }
    }
    Prog { p, u }
}

fn f32s(v: &[f32]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 4) }
}

impl Gl {
    /// `es`: OpenGL ES 3 context (otherwise OpenGL 3.3 core).
    pub fn new(gl: glow::Context, es: bool) -> Self {
        let header = if es { "#version 300 es\nprecision highp float;\n" } else { "#version 330 core\n" };
        unsafe {
            let mesh = compile(&gl, header, MESH_VS, MESH_FS, &["uMvp", "uColor", "uUseMap", "uMap", "uOpacity", "uAlpha"], &["aPos", "aColor", "aUv"]);
            let outline = compile(&gl, header, QUAD_VS, OUTLINE_FS, &["uRect", "uMap", "uPx", "uRim", "uOpacity"], &["aPos"]);
            let sprite = compile(&gl, header, QUAD_VS, SPRITE_FS, &["uRect", "uMap", "uOpacity"], &["aPos"]);
            let vao = gl.create_vertex_array().unwrap();
            gl.bind_vertex_array(Some(vao));
            let vb = gl.create_buffer().unwrap();
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vb));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, f32s(&[0., 0., 1., 0., 0., 1., 1., 1.]), glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
            gl.bind_vertex_array(None);
            let mk = || {
                let t = gl.create_texture().unwrap();
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
                t
            };
            let tex = [mk(), mk()];
            Self { gl, mesh, outline, sprite, geos: vec![], quad: (vao, vb), tex, target: None, sprites: HashMap::new(), frame_no: 0, fonts: Fonts::new(), offscreen: None }
        }
    }

    unsafe fn upload_geos(&mut self, cat: &mut Cat) {
        let gl = &self.gl;
        while self.geos.len() < cat.sc.geos.len() {
            let g = &cat.sc.geos[self.geos.len()];
            let vao = gl.create_vertex_array().unwrap();
            gl.bind_vertex_array(Some(vao));
            let pos = gl.create_buffer().unwrap();
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(pos));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, f32s(&g.pos), glow::DYNAMIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 12, 0);
            let color = g.color.as_ref().map(|c| {
                let b = gl.create_buffer().unwrap();
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(b));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, f32s(c), glow::DYNAMIC_DRAW);
                gl.enable_vertex_attrib_array(1);
                gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, 12, 0);
                b
            });
            if let Some(uv) = &g.uv {
                let b = gl.create_buffer().unwrap();
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(b));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, f32s(uv), glow::STATIC_DRAW);
                gl.enable_vertex_attrib_array(2);
                gl.vertex_attrib_pointer_f32(2, 2, glow::FLOAT, false, 8, 0);
            }
            let ib = gl.create_buffer().unwrap();
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ib));
            let idx: &[u8] = std::slice::from_raw_parts(g.idx.as_ptr() as *const u8, g.idx.len() * 4);
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, idx, glow::STATIC_DRAW);
            gl.bind_vertex_array(None);
            let i = self.geos.len();
            cat.sc.dirty_pos[i] = false;
            cat.sc.dirty_color[i] = false;
            self.geos.push(GpuGeo { vao, pos, color, count: g.idx.len() as i32 });
        }
        for i in 0..self.geos.len() {
            if cat.sc.dirty_pos[i] {
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.geos[i].pos));
                gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, f32s(&cat.sc.geos[i].pos));
                cat.sc.dirty_pos[i] = false;
            }
            if cat.sc.dirty_color[i] {
                if let (Some(b), Some(c)) = (self.geos[i].color, &cat.sc.geos[i].color) {
                    gl.bind_buffer(glow::ARRAY_BUFFER, Some(b));
                    gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, f32s(c));
                }
                cat.sc.dirty_color[i] = false;
            }
        }
        if cat.tex_dirty {
            cat.tex_dirty = false;
            let (b, h) = super::coats::paint_coat(&cat.coat);
            for (t, pm) in [(self.tex[0], b), (self.tex[1], h)] {
                // flipY: the first texture row is the bottom of the image
                let w = pm.width() as usize;
                let mut rows = Vec::with_capacity(pm.data().len());
                for r in (0..pm.height() as usize).rev() {
                    rows.extend_from_slice(&pm.data()[r * w * 4..(r + 1) * w * 4]);
                }
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w as i32, pm.height() as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&rows)));
                gl.generate_mipmap(glow::TEXTURE_2D);
            }
        }
    }

    unsafe fn ensure_target(&mut self, w: i32, h: i32) {
        if self.target.as_ref().map_or(false, |t| t.w == w && t.h == h) {
            return;
        }
        if let Some(t) = self.target.take() {
            let gl = &self.gl;
            gl.delete_framebuffer(t.msaa_fbo);
            gl.delete_renderbuffer(t.msaa_color);
            gl.delete_renderbuffer(t.msaa_depth);
            gl.delete_framebuffer(t.fbo);
            gl.delete_texture(t.tex);
        }
        self.target = Some(self.make_target(w, h));
    }

    /// MSAA buffer (color + depth) and a regular texture-backed buffer it is resolved into.
    unsafe fn make_target(&self, w: i32, h: i32) -> Target {
        let gl = &self.gl;
        let msaa_fbo = gl.create_framebuffer().unwrap();
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(msaa_fbo));
        let msaa_color = gl.create_renderbuffer().unwrap();
        gl.bind_renderbuffer(glow::RENDERBUFFER, Some(msaa_color));
        gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, 4, glow::RGBA8, w, h);
        gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::RENDERBUFFER, Some(msaa_color));
        let msaa_depth = gl.create_renderbuffer().unwrap();
        gl.bind_renderbuffer(glow::RENDERBUFFER, Some(msaa_depth));
        gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, 4, glow::DEPTH_COMPONENT24, w, h);
        gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, Some(msaa_depth));
        let fbo = gl.create_framebuffer().unwrap();
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        let tex = gl.create_texture().unwrap();
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        Target { w, h, msaa_fbo, msaa_color, msaa_depth, fbo, tex }
    }

    /// Snapshot mode: render into an offscreen w×h buffer from now on.
    pub fn set_offscreen(&mut self, w: i32, h: i32) {
        self.offscreen = Some(unsafe { self.make_target(w, h) });
    }
    /// Reads the offscreen buffer: RGBA (premultiplied), rows top to bottom.
    pub fn read_offscreen(&self, w: i32, h: i32) -> Vec<u8> {
        let Some(t) = &self.offscreen else { return vec![] };
        unsafe {
            let gl = &self.gl;
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(t.msaa_fbo));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(t.fbo));
            gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, glow::COLOR_BUFFER_BIT, glow::NEAREST);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(t.fbo));
        }
        let px = self.read_pixels(w, h);
        unsafe { self.gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
        px
    }
    fn screen_fb(&self) -> Option<glow::Framebuffer> {
        self.offscreen.as_ref().map(|t| t.msaa_fbo)
    }

    unsafe fn draw_meshes(&self, cat: &Cat, opacity: f32) {
        let gl = &self.gl;
        let vp = cat.cam.view_proj();
        let sc = &cat.sc;
        let list: Vec<(i32, f32, usize)> = sc
            .meshes
            .iter()
            .enumerate()
            .filter(|(_, m)| sc.nodes[m.node].world_visible)
            .map(|(i, m)| {
                let z = vp.project_point3(sc.nodes[m.node].world.w_axis.truncate()).z;
                (m.order, z, i)
            })
            .collect();
        // same as three.js: opaque objects by renderOrder, then front to back; transparent ones after them, back to front
        let see_through = |i: usize| sc.mats[sc.meshes[i].mat].opacity < 0.999;
        let (mut list, mut glass): (Vec<_>, Vec<_>) = list.into_iter().partition(|x| !see_through(x.2));
        list.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)));
        glass.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal)));
        let first_glass = list.len();
        list.extend(glass);
        gl.use_program(Some(self.mesh.p));
        let u = &self.mesh.u;
        gl.uniform_1_f32(u.get("uOpacity"), opacity);
        gl.uniform_1_i32(u.get("uMap"), 0);
        gl.active_texture(glow::TEXTURE0);
        for (k, (_, _, mi)) in list.into_iter().enumerate() {
            let m = &sc.meshes[mi];
            let mat = &sc.mats[m.mat];
            if k == first_glass {
                // premultiplied output: the same result as three.js NormalBlending (SRC_ALPHA, ONE_MINUS_SRC_ALPHA; ONE, ONE_MINUS_SRC_ALPHA)
                gl.enable(glow::BLEND);
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            }
            gl.uniform_1_f32(u.get("uAlpha"), mat.opacity.min(1.0));
            let mvp = vp * sc.nodes[m.node].world;
            gl.uniform_matrix_4_f32_slice(u.get("uMvp"), false, &mvp.to_cols_array());
            gl.uniform_3_f32(u.get("uColor"), mat.color.x, mat.color.y, mat.color.z);
            match mat.side {
                Side::Front => {
                    gl.enable(glow::CULL_FACE);
                    gl.cull_face(glow::BACK);
                }
                Side::Back => {
                    gl.enable(glow::CULL_FACE);
                    gl.cull_face(glow::FRONT);
                }
                Side::Double => gl.disable(glow::CULL_FACE),
            }
            match mat.poly_offset {
                Some((f, un)) => {
                    gl.enable(glow::POLYGON_OFFSET_FILL);
                    gl.polygon_offset(f, un);
                }
                None => gl.disable(glow::POLYGON_OFFSET_FILL),
            }
            gl.uniform_1_f32(u.get("uUseMap"), if mat.map > 0 { 1.0 } else { 0.0 });
            if mat.map > 0 {
                gl.bind_texture(glow::TEXTURE_2D, Some(self.tex[mat.map as usize - 1]));
            }
            let g = &self.geos[m.geo];
            gl.bind_vertex_array(Some(g.vao));
            if g.color.is_none() || !mat.vertex_colors {
                gl.disable_vertex_attrib_array(1);
                gl.vertex_attrib_3_f32(1, 1.0, 1.0, 1.0);
            } else {
                gl.enable_vertex_attrib_array(1);
            }
            gl.draw_elements(glow::TRIANGLES, g.count, glow::UNSIGNED_INT, 0);
        }
        gl.bind_vertex_array(None);
        gl.disable(glow::BLEND);
        gl.disable(glow::POLYGON_OFFSET_FILL);
        gl.disable(glow::CULL_FACE);
    }

    unsafe fn draw_quad(&self, prog: &Prog, x0: f32, y0: f32, w: f32, h: f32) {
        let gl = &self.gl;
        gl.uniform_4_f32(prog.u.get("uRect"), x0, y0, w, h);
        gl.bind_vertex_array(Some(self.quad.0));
        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        gl.bind_vertex_array(None);
    }

    fn sprite_size(gl: &glow::Context, sprites: &mut HashMap<String, (glow::Texture, f32, f32, u64)>, frame_no: u64, key: &str, make: &dyn Fn() -> Sprite) -> (f32, f32) {
        if let Some(s) = sprites.get_mut(key) {
            s.3 = frame_no;
            return (s.1, s.2);
        }
        let sp = make();
        unsafe {
            let t = gl.create_texture().unwrap();
            gl.bind_texture(glow::TEXTURE_2D, Some(t));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, sp.pm.width() as i32, sp.pm.height() as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(sp.pm.data())));
            sprites.insert(key.to_string(), (t, sp.w, sp.h, frame_no));
        }
        (sp.w, sp.h)
    }

    /// Draws a frame into the current buffer of (pw, ph) physical pixels; dpr is physical pixels per CSS pixel.
    pub fn render(&mut self, cat: &mut Cat, pw: i32, ph: i32, dpr: f32, opacity: f32) {
        self.frame_no += 1;
        cat.sc.update_world();
        unsafe {
            self.upload_geos(cat);
            let gl = &self.gl;
            gl.viewport(0, 0, pw, ph);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.depth_mask(true);
            gl.disable(glow::BLEND);
            gl.front_face(glow::CCW);
            gl.bind_framebuffer(glow::FRAMEBUFFER, self.screen_fb());
            if cat.outline_on {
                self.ensure_target(pw, ph);
                let gl = &self.gl;
                let t = self.target.as_ref().unwrap();
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(t.msaa_fbo));
                gl.clear_color(0.0, 0.0, 0.0, 0.0);
                gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
                self.draw_meshes(cat, 1.0);
                let gl = &self.gl;
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(t.msaa_fbo));
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(t.fbo));
                gl.blit_framebuffer(0, 0, pw, ph, 0, 0, pw, ph, glow::COLOR_BUFFER_BIT, glow::NEAREST);
                gl.bind_framebuffer(glow::FRAMEBUFFER, self.screen_fb());
                gl.clear_color(0.0, 0.0, 0.0, 0.0);
                gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
                gl.disable(glow::DEPTH_TEST);
                gl.use_program(Some(self.outline.p));
                let u = &self.outline.u;
                let r = cat.outline_width * dpr;
                gl.uniform_2_f32(u.get("uPx"), r / pw as f32, r / ph as f32);
                gl.uniform_3_f32(u.get("uRim"), cat.outline_color.x, cat.outline_color.y, cat.outline_color.z);
                gl.uniform_1_f32(u.get("uOpacity"), opacity);
                gl.uniform_1_i32(u.get("uMap"), 0);
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(t.tex));
                self.draw_quad(&self.outline, -1.0, -1.0, 2.0, 2.0);
            } else {
                gl.clear_color(0.0, 0.0, 0.0, 0.0);
                gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
                self.draw_meshes(cat, opacity);
            }
        }

        // overlays
        let (glc, sprites, frame_no) = (&self.gl, &mut self.sprites, self.frame_no);
        let quads: Vec<Quad> = super::overlay::layout(&cat.overlays, &self.fonts, |k, mk| Self::sprite_size(glc, sprites, frame_no, k, mk), dpr);
        unsafe {
            let gl = &self.gl;
            gl.disable(glow::DEPTH_TEST);
            if !quads.is_empty() {
                gl.enable(glow::BLEND);
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                gl.use_program(Some(self.sprite.p));
                gl.uniform_1_i32(self.sprite.u.get("uMap"), 0);
                gl.active_texture(glow::TEXTURE0);
                let (cw, ch) = (pw as f32 / dpr, ph as f32 / dpr);
                for q in &quads {
                    let Some(s) = self.sprites.get(&q.key) else { continue };
                    gl.bind_texture(glow::TEXTURE_2D, Some(s.0));
                    gl.uniform_1_f32(self.sprite.u.get("uOpacity"), q.opacity * opacity);
                    // CSS pixels (y pointing down) → NDC; snap to whole pixels so text stays crisp
                    let x0 = (q.x * dpr).round() / dpr;
                    let y0 = (q.y * dpr).round() / dpr;
                    let nx = x0 / cw * 2.0 - 1.0;
                    let ny = 1.0 - (y0 + q.h) / ch * 2.0;
                    self.draw_quad(&self.sprite, nx, ny, q.w / cw * 2.0, q.h / ch * 2.0);
                }
                gl.disable(glow::BLEND);
            }
            // drop stale sprites (not shown for a while)
            if self.sprites.len() > 48 {
                let now = self.frame_no;
                let old: Vec<String> = self.sprites.iter().filter(|(_, v)| now - v.3 > 600).map(|(k, _)| k.clone()).collect();
                for k in old {
                    if let Some(v) = self.sprites.remove(&k) {
                        gl.delete_texture(v.0);
                    }
                }
            }
        }
    }

    /// Reads the current buffer (for snapshot mode): RGBA, rows top to bottom.
    pub fn read_pixels(&self, w: i32, h: i32) -> Vec<u8> {
        let mut buf = vec![0u8; (w * h * 4) as usize];
        unsafe {
            self.gl.read_pixels(0, 0, w, h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut buf)));
        }
        let row = (w * 4) as usize;
        let mut out = Vec::with_capacity(buf.len());
        for r in (0..h as usize).rev() {
            out.extend_from_slice(&buf[r * row..(r + 1) * row]);
        }
        out
    }
}
