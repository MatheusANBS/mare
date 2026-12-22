//! Componentes. Todos aceitam teclado e se descrevem a leitores de tela.

use super::anim::{self, SNAPPY};
use super::theme::{self, alpha, mix};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CursorIcon, FontId, Id, Key, Mesh, Painter, Pos2, Rect, Response, Role, Sense,
    Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};

const RADIUS: f32 = 10.0;

fn focus_ring(ui: &Ui, rect: Rect, radius: f32, response: &Response) {
    if response.has_focus() {
        let stroke = Stroke::new(2.0, theme::TEXT);
        ui.painter()
            .rect_stroke(rect.expand(3.0), radius + 3.0, stroke, StrokeKind::Outside);
    }
}

/// Texto com quebra de linha. Devolve a altura ocupada.
pub fn paragraph(painter: &Painter, at: Pos2, width: f32, text: &str, font: FontId, color: Color32) -> f32 {
    let galley = painter.layout(text.to_owned(), font, color, width);
    let height = galley.size().y;
    painter.galley(at, galley, color);
    height
}

/// Texto em uma linha, com reticências se não couber.
pub fn line(painter: &Painter, at: Pos2, width: f32, text: &str, font: FontId, color: Color32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    let galley = painter.layout_job(job);
    painter.galley(pos2(at.x, at.y - galley.size().y / 2.0), galley, color);
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Quiet,
    Danger,
}

pub fn button(ui: &Ui, id: Id, rect: Rect, label: &str, kind: Kind, enabled: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, id, sense).on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let hover = anim::toggle(ui.ctx(), id.with("h"), enabled && response.hovered(), SNAPPY);
    let press = anim::toggle(ui.ctx(), id.with("p"), response.is_pointer_button_down_on(), SNAPPY);
    let shape = rect.shrink(press * 1.5);
    let accent = if kind == Kind::Danger {
        theme::tide(1.0)
    } else {
        theme::TEXT
    };
    let painter = ui.painter();
    painter.rect_filled(shape, RADIUS, mix(theme::RAISED, theme::LINE, hover));
    let color = if enabled {
        mix(theme::MUTED, accent, 0.45 + 0.55 * hover)
    } else {
        alpha(theme::FAINT, 0.5)
    };
    painter.text(shape.center(), Align2::CENTER_CENTER, label, theme::strong(13.0), color);
    focus_ring(ui, rect, RADIUS, &response);
    response
}

/// Ação principal. Enche como um copo enquanto o trabalho anda.
pub fn primary(ui: &Ui, id: Id, rect: Rect, label: &str, color: Color32, busy: Option<f32>) -> Response {
    let enabled = busy.is_none();
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, id, sense);
    let response = if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    };
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let ctx = ui.ctx();
    let hover = anim::toggle(ctx, id.with("h"), enabled && response.hovered(), SNAPPY);
    let press = anim::toggle(ctx, id.with("p"), response.is_pointer_button_down_on(), SNAPPY);
    let work = anim::toggle(ctx, id.with("w"), !enabled, anim::SOFT).clamp(0.0, 1.0);
    let fill = anim::spring(ctx, id.with("f"), busy.unwrap_or(1.0), anim::SOFT).clamp(0.0, 1.0);

    let shape = rect.shrink(press * 2.0);
    let radius = shape.height() / 2.0;
    let painter = ui.painter();
    let shadow = egui::Shadow {
        offset: [0, 6],
        blur: 28,
        spread: 0,
        color: alpha(color, (0.16 + 0.16 * hover) * (1.0 - work)),
    };
    painter.add(shadow.as_shape(shape, radius));
    painter.rect_filled(shape, radius, mix(theme::SURFACE, color, 0.14));
    let width = anim::lerp(shape.height(), shape.width(), fill);
    let liquid = Rect::from_min_size(shape.min, vec2(width, shape.height()));
    let bright = mix(color, Color32::WHITE, 0.16 * hover);
    painter.rect_filled(liquid, radius, mix(bright, mix(theme::SURFACE, color, 0.42), work));
    let ink = mix(theme::INK, theme::TEXT, work);
    painter.text(shape.center(), Align2::CENTER_CENTER, label, theme::strong(16.0), ink);
    focus_ring(ui, rect, radius, &response);
    response
}

pub fn switch(ui: &Ui, id: Id, right_center: Pos2, on: bool, label: &str) -> bool {
    let size = vec2(46.0, 26.0);
    let rect = Rect::from_min_size(right_center - vec2(size.x, size.y / 2.0), size);
    let response = ui
        .interact(rect.expand(6.0), id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, label));
    let t = anim::toggle(ui.ctx(), id.with("t"), on, SNAPPY);
    let press = anim::toggle(ui.ctx(), id.with("p"), response.is_pointer_button_down_on(), SNAPPY);
    let hover = anim::toggle(ui.ctx(), id.with("h"), response.hovered(), SNAPPY);
    let track = mix(mix(theme::RAISED, theme::LINE, 0.6 + hover), theme::tide(0.0), t);
    ui.painter().rect_filled(rect, 13.0, track);
    // O botão estica na direção do movimento ao ser pressionado.
    let stretch = 5.0 * press;
    let x = anim::lerp(
        rect.left() + 13.0 + stretch / 2.0,
        rect.right() - 13.0 - stretch / 2.0,
        t,
    );
    let knob = Rect::from_center_size(pos2(x, rect.center().y), vec2(18.0 + stretch, 18.0));
    ui.painter().rect_filled(knob, 9.0, mix(theme::MUTED, theme::INK, t));
    focus_ring(ui, rect, 13.0, &response);
    response.clicked()
}

/// Escolha entre poucas opções, com marcador que desliza.
pub fn segmented(ui: &Ui, id: Id, rect: Rect, labels: &[&str], selected: usize, enabled: bool) -> Option<usize> {
    let painter = ui.painter();
    painter.rect_filled(rect, RADIUS + 2.0, theme::SURFACE);
    let cell = vec2(rect.width() / labels.len() as f32, rect.height());
    let x = anim::spring(ui.ctx(), id.with("x"), selected as f32, SNAPPY);
    let thumb = Rect::from_min_size(rect.min + vec2(cell.x * x, 0.0), cell).shrink(4.0);
    painter.rect_filled(thumb, RADIUS - 1.0, theme::LINE);
    let mut chosen = None;
    for (index, label) in labels.iter().enumerate() {
        let area = Rect::from_min_size(rect.min + vec2(cell.x * index as f32, 0.0), cell);
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let response = ui.interact(area, id.with(index), sense);
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, index == selected, label));
        let near = (1.0 - (x - index as f32).abs()).clamp(0.0, 1.0);
        let lit = if response.hovered() && enabled {
            near.max(0.6)
        } else {
            near
        };
        let color = alpha(mix(theme::MUTED, theme::TEXT, lit), if enabled { 1.0 } else { 0.5 });
        painter.text(area.center(), Align2::CENTER_CENTER, label, theme::strong(13.5), color);
        focus_ring(ui, area.shrink(4.0), RADIUS - 1.0, &response);
        if response.clicked() && index != selected {
            chosen = Some(index);
        }
    }
    chosen
}

pub struct Slider<'a> {
    pub label: &'a str,
    /// Posição atual, em passos.
    pub step: usize,
    pub steps: usize,
    /// Preenchimento mostrado no trilho (uso atual, por exemplo).
    pub meter: Option<(f32, Color32)>,
    pub enabled: bool,
}

/// Controle deslizante em passos, com setas do teclado.
pub fn slider(ui: &Ui, id: Id, rect: Rect, slider: Slider<'_>) -> Option<usize> {
    let last = slider.steps - 1;
    let response = ui.interact(rect.expand2(vec2(10.0, 0.0)), id, Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::slider(slider.enabled, slider.step as f64, slider.label));
    let mut step = slider.step;
    if let Some(pointer) = response.interact_pointer_pos() {
        let t = (pointer.x - rect.left()) / rect.width();
        step = (t.clamp(0.0, 1.0) * last as f32).round() as usize;
    }
    if response.has_focus() {
        ui.ctx().memory_mut(|m| {
            let arrows = egui::EventFilter {
                horizontal_arrows: true,
                ..Default::default()
            };
            m.set_focus_lock_filter(id, arrows);
        });
        ui.input(|i| {
            if i.key_pressed(Key::ArrowRight) {
                step = (step + 1).min(last);
            }
            if i.key_pressed(Key::ArrowLeft) {
                step = step.saturating_sub(1);
            }
        });
    }
    let dim = if slider.enabled { 1.0 } else { 0.4 };
    let y = rect.center().y;
    let track = Rect::from_min_max(pos2(rect.left(), y - 4.0), pos2(rect.right(), y + 4.0));
    let painter = ui.painter();
    painter.rect_filled(track, 4.0, theme::LINE);
    let t = anim::spring(ui.ctx(), id.with("t"), step as f32 / last as f32, SNAPPY);
    let knob = pos2(rect.left() + rect.width() * t, y);
    let (fill, color) = match slider.meter {
        Some((level, color)) => (level.clamp(0.0, 1.0), color),
        None => (t.clamp(0.0, 1.0), theme::tide(0.0)),
    };
    let filled = Rect::from_min_size(track.min, vec2((track.width() * fill).max(8.0), 8.0));
    painter.rect_filled(filled, 4.0, alpha(color, dim));
    let active = response.hovered() || response.dragged() || response.has_focus();
    let grow = anim::toggle(ui.ctx(), id.with("g"), active, SNAPPY);
    painter.circle_filled(knob, 16.0 * grow, alpha(theme::TEXT, 0.10));
    painter.circle(
        knob,
        9.0 + grow,
        mix(theme::BG, theme::TEXT, dim),
        Stroke::new(3.0, theme::BG),
    );
    (step != slider.step).then_some(step)
}

pub fn card(painter: &Painter, rect: Rect) {
    painter.rect_filled(rect, 16.0, theme::SURFACE);
}

/// Linha do tempo com área em degradê.
pub fn sparkline(painter: &Painter, rect: Rect, values: &[f32], color: Color32) {
    if values.len() < 2 {
        return;
    }
    let (min, max) = range(values);
    let step = rect.width() / (values.len() - 1) as f32;
    let points: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            pos2(
                rect.left() + step * i as f32,
                egui::remap(*v, min..=max, rect.bottom()..=rect.top()),
            )
        })
        .collect();
    let mut mesh = Mesh::default();
    for point in &points {
        let depth = 0.26 * (rect.bottom() - point.y) / rect.height() + 0.05;
        mesh.colored_vertex(*point, alpha(color, depth));
        mesh.colored_vertex(pos2(point.x, rect.bottom()), Color32::TRANSPARENT);
    }
    for i in 0..points.len() as u32 - 1 {
        let v = i * 2;
        mesh.add_triangle(v, v + 1, v + 2);
        mesh.add_triangle(v + 1, v + 2, v + 3);
    }
    painter.add(Shape::mesh(mesh));
    let last = points[points.len() - 1];
    painter.line(points, Stroke::new(2.0, color));
    painter.circle_filled(last, 6.0, alpha(color, 0.25));
    painter.circle_filled(last, 3.0, color);
}

/// Escala da linha do tempo: nunca menor que 8 pontos, para ruído não virar drama.
fn range(values: &[f32]) -> (f32, f32) {
    let min = values.iter().copied().fold(f32::INFINITY, f32::min);
    let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let slack = ((0.08 - (max - min)) / 2.0).max(0.01);
    (min - slack, max + slack)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Glyph {
    Drop,
    Bars,
    Cycle,
    Clock,
    Sliders,
    Shield,
    Search,
    Close,
    Minimize,
    Maximize,
}

/// Ícones em traço, desenhados numa grade de 20 × 20.
pub fn glyph(painter: &Painter, center: Pos2, glyph: Glyph, color: Color32) {
    let stroke = Stroke::new(1.6, color);
    let at = |x: f32, y: f32| center + vec2(x, y);
    let segment = |a: Pos2, b: Pos2| painter.line_segment([a, b], stroke);
    let arc = |radius: f32, from: f32, to: f32| {
        let point = |i: i32| center + Vec2::angled(anim::lerp(from, to, i as f32 / 24.0)) * radius;
        painter.line((0..=24).map(point).collect(), stroke);
        point(24)
    };
    match glyph {
        Glyph::Drop => {
            let mut points: Vec<Pos2> = (0..=28)
                .map(|i| at(0.0, 2.2) + Vec2::angled(anim::lerp(-0.62, 3.76, i as f32 / 28.0)) * 5.8)
                .collect();
            points.push(at(0.0, -8.0));
            painter.add(Shape::closed_line(points, stroke));
        }
        Glyph::Bars => {
            segment(at(-7.0, -5.5), at(7.0, -5.5));
            segment(at(-7.0, 0.0), at(3.0, 0.0));
            segment(at(-7.0, 5.5), at(-1.5, 5.5));
        }
        Glyph::Cycle => {
            for turn in [0.0, std::f32::consts::PI] {
                let tip = arc(6.8, turn + 0.35, turn + 2.75);
                let back = Vec2::angled(turn + 2.75);
                segment(tip, tip + back * 3.4 + back.rot90() * 0.4);
                segment(tip, tip - back.rot90() * -3.3 - back * 0.6);
            }
        }
        Glyph::Clock => {
            painter.circle_stroke(center, 7.2, stroke);
            segment(at(0.0, -3.8), center);
            segment(center, at(2.8, 1.8));
        }
        Glyph::Sliders => {
            for (y, x) in [(-4.0, 2.5), (4.0, -2.5)] {
                segment(at(-7.5, y), at(x - 2.4, y));
                segment(at(x + 2.4, y), at(7.5, y));
                painter.circle_stroke(at(x, y), 2.4, stroke);
            }
        }
        Glyph::Shield => {
            let outline = [
                (0.0, -7.5),
                (6.2, -5.2),
                (6.0, 0.6),
                (3.8, 4.8),
                (0.0, 7.5),
                (-3.8, 4.8),
                (-6.0, 0.6),
                (-6.2, -5.2),
            ];
            painter.add(Shape::closed_line(outline.map(|(x, y)| at(x, y)).to_vec(), stroke));
        }
        Glyph::Search => {
            painter.circle_stroke(at(-1.2, -1.2), 5.0, stroke);
            segment(at(2.6, 2.6), at(6.5, 6.5));
        }
        Glyph::Close => {
            segment(at(-4.5, -4.5), at(4.5, 4.5));
            segment(at(-4.5, 4.5), at(4.5, -4.5));
        }
        Glyph::Minimize => {
            segment(at(-5.0, 0.0), at(5.0, 0.0));
        }
        Glyph::Maximize => {
            let square = Rect::from_center_size(center, Vec2::splat(9.0));
            painter.rect_stroke(square, 2.0, stroke, StrokeKind::Middle);
        }
    }
}

pub fn glyph_button(ui: &Ui, id: Id, rect: Rect, icon: Glyph, on: bool, label: &str) -> Response {
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, label));
    let hover = anim::toggle(ui.ctx(), id.with("h"), response.hovered(), SNAPPY);
    let t = anim::toggle(ui.ctx(), id.with("t"), on, SNAPPY);
    ui.painter().rect_filled(rect, RADIUS, alpha(theme::LINE, hover));
    let color = mix(mix(theme::FAINT, theme::TEXT, hover), theme::tide(0.0), t);
    glyph(ui.painter(), rect.center(), icon, color);
    focus_ring(ui, rect, RADIUS, &response);
    response.on_hover_text(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_timeline_keeps_a_calm_scale() {
        let (min, max) = range(&[0.5, 0.5]);
        assert!((max - min - 0.08).abs() < 1e-5);
        let (min, max) = range(&[0.2, 0.9]);
        assert!(min < 0.2 && max > 0.9);
    }
}
