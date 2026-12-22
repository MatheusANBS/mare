//! Processos: consumo por aplicativo, proteção e limpeza individual.

use crate::core::{format, processes::AppGroup};
use crate::ui::{anim, heading, theme, widgets, App, View, MARGIN};
use eframe::egui::{self, pos2, vec2, Align2, Id, Rect, ScrollArea, TextEdit, Ui, UiBuilder};
use widgets::{Glyph, Kind};

const ROW: f32 = 60.0;

impl App {
    pub fn processes(&mut self, ui: &mut Ui, content: Rect, view: &View) {
        let since = self.entered;
        let support = "Limpar recolhe a memória ociosa do aplicativo, sem fechar nada. O escudo deixa um aplicativo de fora de todas as limpezas.";
        let top = heading(ui, content, since, "Processos", support);

        let field = Rect::from_min_size(
            pos2(content.right() - MARGIN - 240.0, content.top() + 16.0),
            vec2(240.0, 38.0),
        );
        ui.painter().rect_filled(field, 10.0, theme::SURFACE);
        widgets::glyph(
            ui.painter(),
            field.left_center() + vec2(20.0, 0.0),
            Glyph::Search,
            theme::FAINT,
        );
        let hint = egui::RichText::new("Buscar aplicativo").color(theme::FAINT);
        let edit = TextEdit::singleline(&mut self.search)
            .hint_text(hint)
            .font(theme::body(14.0))
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .desired_width(190.0);
        let inner = Rect::from_center_size(field.center() + vec2(14.0, 0.0), vec2(192.0, 20.0));
        let typed = ui.put(inner, edit);
        if typed.has_focus() {
            let stroke = egui::Stroke::new(1.5, theme::tide(0.0));
            ui.painter().rect_stroke(field, 10.0, stroke, egui::StrokeKind::Inside);
        }

        let query = self.search.trim().to_lowercase();
        let apps: Vec<_> = view
            .apps
            .iter()
            .filter(|app| query.is_empty() || app.name.to_lowercase().contains(&query) || app.exe.contains(&query))
            .collect();
        let list = Rect::from_min_max(pos2(content.left(), top), content.max);
        if apps.is_empty() {
            let text = if view.apps.is_empty() {
                "Lendo os processos…"
            } else {
                "Nenhum aplicativo com esse nome"
            };
            ui.painter().text(
                list.center_top() + vec2(0.0, 80.0),
                Align2::CENTER_CENTER,
                text,
                theme::body(15.0),
                theme::MUTED,
            );
            return;
        }

        let most = view.apps.first().map_or(1, |app| app.bytes.max(1));
        let mut budget = 3;
        let mut child = ui.new_child(UiBuilder::new().id_salt("list").max_rect(list));
        ScrollArea::vertical()
            .auto_shrink(false)
            .show_viewport(&mut child, |ui, visible| {
                let origin = ui.min_rect().min;
                ui.set_height(apps.len() as f32 * ROW + 24.0);
                for (index, app) in apps.iter().enumerate() {
                    let target = index as f32 * ROW;
                    if target + ROW * 2.0 < visible.top() || target - ROW > visible.bottom() {
                        continue;
                    }
                    // Quem muda de posição no ranking desliza até o novo lugar.
                    let id = Id::unique(("app", &app.exe));
                    let y = anim::spring(ui.ctx(), id.with("y"), target, anim::SOFT);
                    let order = ((target - visible.top()) / ROW).max(0.0) as usize + 1;
                    let seen = anim::entrance(ui.ctx(), since, order);
                    let row = Rect::from_min_size(
                        pos2(origin.x + MARGIN - 12.0, origin.y + y + 14.0 * (1.0 - seen)),
                        vec2(content.width() - MARGIN * 2.0 + 24.0, ROW),
                    );
                    let mut line = ui.new_child(UiBuilder::new().id_salt(id).max_rect(row));
                    line.multiply_opacity(seen);
                    self.app_row(&line, row, app, most, view, &mut budget);
                }
            });
    }

    fn app_row(&mut self, ui: &Ui, row: Rect, app: &AppGroup, most: u64, view: &View, budget: &mut u32) {
        let id = Id::unique(("app", &app.exe));
        let over = ui.rect_contains_pointer(row);
        let hover = anim::toggle(ui.ctx(), id.with("over"), over, anim::SNAPPY);
        let painter = ui.painter();
        painter.rect_filled(row.shrink2(vec2(0.0, 2.0)), 12.0, theme::alpha(theme::SURFACE, hover));

        let middle = row.center().y;
        let icon = Rect::from_center_size(pos2(row.left() + 28.0, middle), vec2(28.0, 28.0));
        self.paint_icon(ui, icon, app, budget);

        let clean = Rect::from_center_size(pos2(row.right() - 50.0, middle), vec2(76.0, 34.0));
        let shield = Rect::from_center_size(pos2(clean.left() - 26.0, middle), vec2(34.0, 34.0));
        let amount = shield.left() - 18.0;
        let bar_width = 130.0;
        let bar_left = amount - 84.0 - bar_width;
        let text_left = row.left() + 56.0;
        let width = bar_left - text_left - 20.0;
        widgets::line(
            painter,
            pos2(text_left, middle - 9.0),
            width,
            &app.name,
            theme::strong(14.0),
            theme::TEXT,
        );
        let detail = format!(
            "{}, {}",
            app.exe,
            format::count(app.pids.len(), "processo", "processos")
        );
        widgets::line(
            painter,
            pos2(text_left, middle + 10.0),
            width,
            &detail,
            theme::body(12.0),
            theme::FAINT,
        );

        let share = anim::spring(ui.ctx(), id.with("share"), app.bytes as f32 / most as f32, anim::SOFT);
        let track = Rect::from_min_size(pos2(bar_left, middle - 2.5), vec2(bar_width, 5.0));
        painter.rect_filled(track, 2.5, theme::RAISED);
        let bar = Rect::from_min_size(track.min, vec2((bar_width * share).clamp(5.0, bar_width), 5.0));
        painter.rect_filled(bar, 2.5, theme::tide(self.level.value));
        painter.text(
            pos2(amount, middle),
            Align2::RIGHT_CENTER,
            format::bytes(app.bytes),
            theme::figure(15.0),
            theme::TEXT,
        );

        let protected = view.config.protected.contains(&app.exe);
        let hint = if protected {
            "Protegido das limpezas"
        } else {
            "Proteger das limpezas"
        };
        if widgets::glyph_button(ui, id.with("shield"), shield, Glyph::Shield, protected, hint).clicked() {
            self.engine.update_config(|config| {
                if !config.protected.remove(&app.exe) {
                    config.protected.insert(app.exe.clone());
                }
            });
        }
        if widgets::button(ui, id.with("clean"), clean, "Limpar", Kind::Quiet, !protected).clicked() {
            self.engine.clean_app(&app.exe);
        }
    }
}
