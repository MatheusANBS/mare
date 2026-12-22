//! Histórico das limpezas.

use crate::core::config::CleanMode;
use crate::core::format;
use crate::core::history::{CleanRecord, Trigger};
use crate::ui::{anim, heading, reveal, theme, widgets, App, Page, View, MARGIN};
use chrono::{DateTime, Local};
use eframe::egui::{pos2, vec2, Align2, Id, Rect, ScrollArea, Sense, Ui, UiBuilder};
use widgets::Kind;

const BARS: usize = 30;
const ROW: f32 = 52.0;

fn moment(record: &CleanRecord) -> String {
    let Some(at) = DateTime::from_timestamp(record.at, 0).map(|utc| utc.with_timezone(&Local)) else {
        return String::new();
    };
    let days = (Local::now().date_naive() - at.date_naive()).num_days();
    match days {
        0 => at.format("Hoje, %H:%M").to_string(),
        1 => at.format("Ontem, %H:%M").to_string(),
        _ => at.format("%d/%m, %H:%M").to_string(),
    }
}

fn origin(record: &CleanRecord) -> &'static str {
    match (record.trigger, record.mode) {
        (Trigger::Manual, CleanMode::Quick) => "Rápida",
        (Trigger::Manual, CleanMode::Deep) => "Profunda",
        (Trigger::Usage, _) => "Automática, por uso",
        (Trigger::Interval, _) => "Automática, por tempo",
    }
}

impl App {
    pub fn history(&mut self, ui: &mut Ui, content: Rect, view: &View, now: f64) {
        let since = self.entered;
        let records = &view.history.records;
        let support = if records.is_empty() {
            "Cada limpeza aparece aqui com o que foi medido antes e depois.".to_owned()
        } else {
            let count = format::count(records.len(), "limpeza", "limpezas");
            let (total, best) = (
                format::bytes(view.history.total_freed()),
                format::bytes(view.history.best()),
            );
            format!("{count}, {total} liberados no total. A maior liberou {best}.")
        };
        let top = heading(ui, content, since, "Histórico", &support);
        let (left, right) = (content.left() + MARGIN, content.right() - MARGIN);

        if records.is_empty() {
            let area = Rect::from_min_size(pos2(left, top + 90.0), vec2(right - left, 130.0));
            let (child, rect) = reveal(ui, area, since, 1);
            child.painter().text(
                rect.center_top(),
                Align2::CENTER_TOP,
                "Nenhuma limpeza ainda",
                theme::title(22.0),
                theme::TEXT,
            );
            let button = Rect::from_center_size(rect.center_top() + vec2(0.0, 70.0), vec2(200.0, 40.0));
            if widgets::button(
                &child,
                Id::unique("first"),
                button,
                "Fazer a primeira",
                Kind::Quiet,
                true,
            )
            .clicked()
            {
                self.go(Page::Home, now);
                self.start_cleaning(CleanMode::Quick);
            }
            return;
        }

        self.clear_button(ui, content, now);

        let (child, chart) = reveal(
            ui,
            Rect::from_min_size(pos2(left, top), vec2(right - left, 110.0)),
            since,
            1,
        );
        let best = view.history.best().max(1) as f32;
        let slot = chart.width() / BARS as f32;
        let recent = &records[records.len().saturating_sub(BARS)..];
        for (index, record) in recent.iter().enumerate() {
            let grow = anim::entrance(ui.ctx(), since + index as f64 * 0.018, 1);
            let height = (record.freed() as f32 / best * chart.height() * grow).max(4.0);
            let x = chart.left() + slot * index as f32;
            let bar = Rect::from_min_max(
                pos2(x + 2.0, chart.bottom() - height),
                pos2(x + (slot - 2.0).min(30.0), chart.bottom()),
            );
            let id = Id::unique(("bar", record.at, index));
            let area = Rect::from_min_max(pos2(x, chart.top()), pos2(x + slot, chart.bottom()));
            let response = child.interact(area, id, Sense::hover());
            let lit = anim::toggle(ui.ctx(), id.with("h"), response.hovered(), anim::SNAPPY);
            let color = theme::mix(theme::alpha(theme::tide(0.0), 0.55), theme::tide(0.0), lit);
            child.painter().rect_filled(bar, 4.0, color);
            response.on_hover_text(format!(
                "{}: {} liberados",
                moment(record),
                format::bytes(record.freed())
            ));
        }

        let list = Rect::from_min_max(pos2(content.left(), chart.bottom() + 18.0), content.max);
        let mut child = ui.new_child(UiBuilder::new().id_salt("records").max_rect(list));
        ScrollArea::vertical()
            .auto_shrink(false)
            .show_rows(&mut child, ROW, records.len(), |ui, rows| {
                let first = rows.start;
                for index in rows {
                    let record = &records[records.len() - 1 - index];
                    let (_, slot) = ui.allocate_space(vec2(content.width(), ROW));
                    let seen = anim::entrance(ui.ctx(), since, index - first + 2);
                    let row = Rect::from_min_max(
                        pos2(left, slot.top() + 14.0 * (1.0 - seen)),
                        pos2(right, slot.bottom() + 14.0 * (1.0 - seen)),
                    );
                    let mut painter = ui.painter().clone();
                    painter.multiply_opacity(seen);
                    painter.hline(left..=right, row.top(), (1.0, theme::SURFACE));
                    let text = |x: f32, align, text: String, font, color| {
                        painter.text(pos2(x, row.center().y), align, text, font, color);
                    };
                    text(
                        left,
                        Align2::LEFT_CENTER,
                        moment(record),
                        theme::strong(13.5),
                        theme::TEXT,
                    );
                    text(
                        left + 150.0,
                        Align2::LEFT_CENTER,
                        origin(record).into(),
                        theme::body(13.5),
                        theme::MUTED,
                    );
                    let change = format!(
                        "de {} para {}",
                        format::bytes(record.used_before),
                        format::bytes(record.used_after)
                    );
                    text(
                        right - 130.0,
                        Align2::RIGHT_CENTER,
                        change,
                        theme::figure(14.0),
                        theme::FAINT,
                    );
                    text(
                        right,
                        Align2::RIGHT_CENTER,
                        format::bytes(record.freed()),
                        theme::figure(17.0),
                        theme::tide(0.0),
                    );
                }
            });
    }

    /// Apagar pede um segundo clique, porque não há como desfazer.
    fn clear_button(&mut self, ui: &Ui, content: Rect, now: f64) {
        if self.confirm_clear.is_some_and(|at| now - at > 4.0) {
            self.confirm_clear = None;
        }
        let asking = self.confirm_clear.is_some();
        let (label, kind) = if asking {
            ("Apagar mesmo?", Kind::Danger)
        } else {
            ("Apagar histórico", Kind::Quiet)
        };
        let rect = Rect::from_min_size(
            pos2(content.right() - MARGIN - 140.0, content.top() + 16.0),
            vec2(140.0, 38.0),
        );
        if widgets::button(ui, Id::unique("clear"), rect, label, kind, true).clicked() {
            if asking {
                self.engine.clear_history();
                self.confirm_clear = None;
            } else {
                self.confirm_clear = Some(now);
            }
        }
        if asking {
            ui.ctx().request_repaint_after_secs(0.5);
        }
    }
}
