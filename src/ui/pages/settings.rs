//! Ajustes.

use crate::platform::autostart;
use crate::ui::{heading, reveal, theme, widgets, App, View, MARGIN};
use eframe::egui::{pos2, vec2, Align2, Id, Rect, ScrollArea, Ui, UiBuilder};
use widgets::Glyph;

const ROW: f32 = 74.0;

impl App {
    pub fn settings(&mut self, ui: &mut Ui, content: Rect, view: &View, now: f64) {
        let since = self.entered;
        let top = heading(ui, content, since, "Ajustes", "As mudanças valem na hora.");
        let area = Rect::from_min_max(pos2(content.left(), top), content.max);
        let mut child = ui.new_child(UiBuilder::new().id_salt("settings").max_rect(area));
        ScrollArea::vertical().auto_shrink(false).show(&mut child, |ui| {
            let origin = ui.min_rect().min + vec2(MARGIN, 0.0);
            let width = content.width() - MARGIN * 2.0;

            let config = &view.config;
            let motion = if self.system_reduced {
                "O Windows já está com os efeitos de animação desligados."
            } else {
                "Troca o líquido e os deslizes por mudanças diretas."
            };
            let options = [
                (
                    "Iniciar com o Windows",
                    "Abre direto na bandeja, sem mostrar a janela.",
                    self.autostart,
                ),
                (
                    "Manter na bandeja",
                    "Fechar a janela deixa o Maré ao lado do relógio.",
                    config.close_to_tray,
                ),
                ("Reduzir animações", motion, config.reduce_motion || self.system_reduced),
            ];
            let card = Rect::from_min_size(origin, vec2(width, ROW * options.len() as f32));
            let (child, card) = reveal(ui, card, since, 1);
            widgets::card(child.painter(), card);
            for (index, (title, support, on)) in options.into_iter().enumerate() {
                let row = Rect::from_min_size(card.min + vec2(0.0, ROW * index as f32), vec2(width, ROW));
                if index > 0 {
                    child
                        .painter()
                        .hline(row.left() + 24.0..=row.right() - 24.0, row.top(), (1.0, theme::LINE));
                }
                let at = row.left_center() + vec2(24.0, 0.0);
                child.painter().text(
                    at - vec2(0.0, 10.0),
                    Align2::LEFT_CENTER,
                    title,
                    theme::strong(14.5),
                    theme::TEXT,
                );
                child.painter().text(
                    at + vec2(0.0, 11.0),
                    Align2::LEFT_CENTER,
                    support,
                    theme::body(13.0),
                    theme::MUTED,
                );
                let knob = row.right_center() - vec2(24.0, 0.0);
                if widgets::switch(&child, Id::unique(title), knob, on, title) {
                    match index {
                        0 => self.toggle_autostart(now),
                        1 => self.change(|c| c.close_to_tray = !c.close_to_tray),
                        _ if self.system_reduced => {}
                        _ => self.change(|c| c.reduce_motion = !c.reduce_motion),
                    }
                }
            }

            let at = pos2(origin.x, origin.y + ROW * 3.0 + 32.0);
            let bottom = self.protected(ui, at, width, view);

            let version = format!(
                "Maré {}. Configurações e histórico ficam só neste computador, e o app não usa a internet.",
                env!("CARGO_PKG_VERSION")
            );
            let (child, rect) = reveal(
                ui,
                Rect::from_min_size(pos2(origin.x, bottom + 32.0), vec2(width, 40.0)),
                since,
                3,
            );
            widgets::paragraph(
                child.painter(),
                rect.min,
                width,
                &version,
                theme::body(13.0),
                theme::FAINT,
            );
            ui.set_height(bottom + 100.0 - origin.y);
        });
    }

    fn toggle_autostart(&mut self, now: f64) {
        if autostart::set(!self.autostart) {
            self.autostart = !self.autostart;
        } else {
            self.toast("O Windows não permitiu mudar a inicialização", now);
        }
    }

    /// Etiquetas dos aplicativos protegidos. Devolve o y do fim do bloco.
    fn protected(&mut self, ui: &mut Ui, at: eframe::egui::Pos2, width: f32, view: &View) -> f32 {
        let (child, area) = reveal(ui, Rect::from_min_size(at, vec2(width, 60.0)), self.entered, 2);
        let painter = child.painter();
        painter.text(
            area.min,
            Align2::LEFT_TOP,
            "Aplicativos protegidos",
            theme::strong(16.0),
            theme::TEXT,
        );
        let mut pen = area.min + vec2(0.0, 36.0);
        if view.config.protected.is_empty() {
            let text = "Nenhum. Use o escudo na tela Processos para deixar um aplicativo de fora das limpezas.";
            return pen.y + widgets::paragraph(painter, pen, width, text, theme::body(13.5), theme::MUTED);
        }
        for exe in &view.config.protected {
            let galley = painter.layout_no_wrap(exe.clone(), theme::body(13.5), theme::TEXT);
            let size = vec2(galley.size().x + 52.0, 36.0);
            if pen.x > area.left() && pen.x + size.x > area.right() {
                pen = pos2(area.left(), pen.y + 44.0);
            }
            let chip = Rect::from_min_size(pen, size);
            painter.rect_filled(chip, 10.0, theme::SURFACE);
            painter.galley(
                chip.left_center() + vec2(14.0, -galley.size().y / 2.0),
                galley,
                theme::TEXT,
            );
            let remove = Rect::from_center_size(chip.right_center() - vec2(18.0, 0.0), vec2(28.0, 28.0));
            let label = format!("Deixar de proteger {exe}");
            if widgets::glyph_button(&child, Id::unique(("chip", exe)), remove, Glyph::Close, false, &label).clicked() {
                self.change(|c| {
                    c.protected.remove(exe);
                });
            }
            pen.x += size.x + 8.0;
        }
        pen.y + 36.0
    }
}
