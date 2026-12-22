//! Orbe líquido desenhado pela GPU.

use eframe::egui::{self, Color32, PaintCallback, Pos2, Rect, Shape, Vec2};
use eframe::egui_glow::CallbackFn;
use eframe::glow::{self, HasContext as _};
use std::sync::Arc;

/// O quadro vai além do vidro para caber o brilho.
const EXTENT: f32 = 1.65;

#[derive(Clone, Copy)]
pub struct Look {
    pub center: Pos2,
    pub radius: f32,
    pub time: f32,
    pub level: f32,
    pub color: Color32,
    pub tilt: f32,
    pub churn: f32,
    pub ring: f32,
    pub detail: bool,
    pub look: Vec2,
}

#[derive(Clone, Copy)]
pub struct Orb {
    program: glow::Program,
    vertices: glow::VertexArray,
}

impl Orb {
    /// `None` se a placa de vídeo não aceitar o shader; a tela usa um disco simples.
    pub fn new(gl: &glow::Context) -> Option<Self> {
        const VERTEX: &str = "#version 330 core
            uniform float u_extent;
            out vec2 v_pos;
            void main() {
                vec2 corner = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0 - 1.0;
                v_pos = corner * u_extent;
                gl_Position = vec4(corner, 0.0, 1.0);
            }";
        let stages = [
            (glow::VERTEX_SHADER, VERTEX),
            (glow::FRAGMENT_SHADER, include_str!("orb.frag")),
        ];
        // SAFETY: chamado na thread da janela, com o contexto ativo.
        unsafe {
            let program = gl.create_program().ok()?;
            for (kind, source) in stages {
                let shader = gl.create_shader(kind).ok()?;
                gl.shader_source(shader, source);
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    eprintln!("shader do orbe: {}", gl.get_shader_info_log(shader));
                    return None;
                }
                gl.attach_shader(program, shader);
                gl.delete_shader(shader);
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                eprintln!("shader do orbe: {}", gl.get_program_info_log(program));
                return None;
            }
            let vertices = gl.create_vertex_array().ok()?;
            Some(Self { program, vertices })
        }
    }

    pub fn shape(self, look: Look) -> Shape {
        let rect = Rect::from_center_size(look.center, Vec2::splat(look.radius * 2.0 * EXTENT));
        Shape::Callback(PaintCallback {
            rect,
            callback: Arc::new(CallbackFn::new(move |info, painter| {
                let pixel = 1.0 / (look.radius * info.pixels_per_point).max(1.0);
                // SAFETY: o egui chama na thread da janela e restaura o próprio
                // estado do OpenGL depois.
                unsafe { self.draw(painter.gl(), &look, pixel) };
            })),
        })
    }

    unsafe fn draw(self, gl: &glow::Context, look: &Look, pixel: f32) {
        gl.use_program(Some(self.program));
        let at = |name: &str| gl.get_uniform_location(self.program, name);
        let set = |name: &str, value: f32| gl.uniform_1_f32(at(name).as_ref(), value);
        set("u_extent", EXTENT);
        set("u_time", look.time);
        set("u_level", look.level);
        set("u_tilt", look.tilt);
        set("u_churn", look.churn);
        set("u_ring", look.ring);
        set("u_detail", if look.detail { 1.0 } else { 0.0 });
        set("u_alpha", 1.0);
        set("u_pixel", pixel);
        let [r, g, b, _] = look.color.to_array().map(|c| f32::from(c) / 255.0);
        gl.uniform_3_f32(at("u_color").as_ref(), r, g, b);
        gl.uniform_2_f32(at("u_look").as_ref(), look.look.x, -look.look.y);
        gl.bind_vertex_array(Some(self.vertices));
        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
    }
}

/// Substituto sem shader: disco com o nível.
pub fn fallback(painter: &egui::Painter, look: &Look) {
    painter.circle(
        look.center,
        look.radius,
        super::theme::SURFACE,
        egui::Stroke::new(2.0, look.color),
    );
    let height = look.radius * 2.0 * look.level;
    let clip = Rect::from_min_max(
        egui::pos2(look.center.x - look.radius, look.center.y + look.radius - height),
        look.center + Vec2::splat(look.radius),
    );
    painter
        .with_clip_rect(clip)
        .circle_filled(look.center, look.radius - 5.0, super::theme::alpha(look.color, 0.6));
}

/// Porcentagem grande sobre o orbe.
pub fn percent(painter: &egui::Painter, center: Pos2, radius: f32, value: u32, opacity: f32) {
    use super::theme;
    let number = painter.layout_no_wrap(value.to_string(), theme::figure(radius * 0.62), theme::TEXT);
    let sign = painter.layout_no_wrap("%".into(), theme::figure(radius * 0.24), theme::TEXT);
    let (size, gap) = (number.size(), 4.0);
    let at = center - egui::vec2((size.x + sign.size().x + gap) / 2.0, size.y / 2.0);
    let shade = theme::alpha(theme::BG, 0.35 * opacity);
    let ink = theme::alpha(theme::TEXT, opacity);
    for (galley, at) in [(sign, at + egui::vec2(size.x + gap, size.y * 0.16)), (number, at)] {
        painter.galley_with_override_text_color(at + egui::vec2(0.0, 2.0), galley.clone(), shade);
        painter.galley_with_override_text_color(at, galley, ink);
    }
}
