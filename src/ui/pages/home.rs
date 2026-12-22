//! Início: estado da memória, limpeza e resultado.

use crate::core::config::CleanMode;
use crate::core::engine::TIMELINE;
use crate::core::format;
use crate::ui::{anim, reveal, theme, widgets, App, Page, View, MARGIN, RESULT_VISIBLE};
use eframe::egui::{pos2, vec2, Align2, CursorIcon, Id, Rect, Role, Sense, Ui, WidgetInfo};

/// Largura do painel à direita do orbe.
pub const PANEL: f32 = 330.0 + MARGIN;

const BLOCKS: [f32; 5] = [100.0, 84.0, 56.0, 92.0, 132.0];
const GAP: f32 = 24.0;

impl App {
    pub fn home(&mut self, ui: &mut Ui, content: Rect, view: &View, now: f64) {
        let height = BLOCKS.iter().sum::<f32>() + GAP * (BLOCKS.len() - 1) as f32;
        let gap = GAP - ((height + 30.0 - content.height()) / 4.0).clamp(0.0, 14.0);
        let height = BLOCKS.iter().sum::<f32>() + gap * 4.0;
        let left = content.right() - PANEL;
        let mut y = content.top() + ((content.height() - height) / 2.0 - 10.0).max(0.0);
        let mut block = |index: usize| {
            let rect = Rect::from_min_size(pos2(left, y), vec2(PANEL - MARGIN, BLOCKS[index]));
            y += BLOCKS[index] + gap;
            rect
        };
        let since = self.entered;
        let color = theme::tide(self.level.value);

        let (child, rect) = reveal(ui, block(0), since, 1);
        self.headline(&child, rect, view, now);

        let cleaning = self.is_cleaning();
        let (child, rect) = reveal(ui, block(1), since, 2);
        self.mode_picker(&child, rect, view, !cleaning);

        let (child, rect) = reveal(ui, block(2), since, 3);
        let busy = cleaning.then(|| self.engine.progress.ratio().unwrap_or(0.5));
        let label = match (cleaning, view.config.mode) {
            (false, _) => "Limpar memória",
            (true, CleanMode::Quick) => "Limpando…",
            (true, CleanMode::Deep) => "Limpando a fundo…",
        };
        if widgets::primary(&child, Id::unique("clean"), rect, label, color, busy).clicked() {
            self.start_cleaning(view.config.mode);
        }

        let (child, rect) = reveal(ui, block(3), since, 4);
        let painter = child.painter();
        let caption = |at, align, text: &str| {
            painter.text(at, align, text, theme::body(12.5), theme::FAINT);
        };
        let full = view.timeline.len() >= TIMELINE;
        let period = if full { "Últimos 2 minutos" } else { "Desde a abertura" };
        caption(rect.left_top(), Align2::LEFT_TOP, period);
        let low = view.timeline.iter().copied().fold(1.0, f32::min);
        let high = view.timeline.iter().copied().fold(0.0, f32::max);
        let span = format!("{} a {}", format::percent(low), format::percent(high));
        caption(rect.right_top(), Align2::RIGHT_TOP, &span);
        let chart = Rect::from_min_max(rect.min + vec2(0.0, 26.0), rect.max);
        widgets::sparkline(painter, chart, &view.timeline, color);

        let (child, rect) = reveal(ui, block(4), since, 5);
        self.top_apps(&child, rect, view, now);
    }

    fn headline(&mut self, ui: &Ui, rect: Rect, view: &View, now: f64) {
        if self.result.as_ref().is_some_and(|(_, at)| now - at > RESULT_VISIBLE) {
            self.result = None;
        }
        let painter = ui.painter();
        let (title, support, color) = if let Some((record, at)) = &self.result {
            // O número sobe junto com a maré que desce.
            let t = if anim::reduced() {
                1.0
            } else {
                anim::ease_out(((now - at) / 1.4) as f32)
            };
            let freed = record.freed();
            let shown = (freed as f64 * f64::from(t)) as u64;
            let mut support = format!(
                "O uso foi de {} para {}.",
                format::bytes(record.used_before),
                format::bytes(record.used_after)
            );
            if record.mode == CleanMode::Deep {
                support += &format!(" {} de cache esvaziados.", format::bytes(record.cache));
            }
            support += " Parte volta conforme você usa os programas.";
            let title = if freed < 10 << 20 {
                "Já estava tudo limpo".to_owned()
            } else {
                format!("{} liberados", format::bytes(shown))
            };
            (title, support, theme::tide(0.0))
        } else {
            let ratio = view.memory.ratio();
            let title = match ratio {
                r if r < 0.60 => "Memória folgada",
                r if r < 0.78 => "Uso normal",
                r if r < 0.90 => "Memória enchendo",
                _ => "Quase no limite",
            };
            let support = format!(
                "{} de {} em uso. {} disponíveis para seus programas.",
                format::bytes(view.memory.used()),
                format::bytes(view.memory.total),
                format::bytes(view.memory.available)
            );
            (title.to_owned(), support, theme::TEXT)
        };
        let height = widgets::paragraph(painter, rect.min, rect.width(), &title, theme::title(30.0), color);
        let below = rect.min + vec2(0.0, height + 8.0);
        widgets::paragraph(painter, below, rect.width(), &support, theme::body(14.0), theme::MUTED);
    }

    fn mode_picker(&mut self, ui: &Ui, rect: Rect, view: &View, enabled: bool) {
        let bar = Rect::from_min_size(rect.min, vec2(rect.width(), 40.0));
        let selected = usize::from(view.config.mode == CleanMode::Deep);
        if let Some(index) = widgets::segmented(ui, Id::unique("mode"), bar, &["Rápida", "Profunda"], selected, enabled)
        {
            let mode = if index == 1 { CleanMode::Deep } else { CleanMode::Quick };
            self.engine.update_config(|config| config.mode = mode);
        }
        let text = match view.config.mode {
            CleanMode::Quick => "Recolhe a memória ociosa dos programas abertos.",
            CleanMode::Deep => "Também esvazia o cache do Windows. Pede permissão de administrador.",
        };
        let at = bar.left_bottom() + vec2(2.0, 10.0);
        widgets::paragraph(ui.painter(), at, rect.width(), text, theme::body(12.5), theme::FAINT);
    }

    fn top_apps(&mut self, ui: &Ui, rect: Rect, view: &View, now: f64) {
        let painter = ui.painter();
        painter.text(
            rect.min,
            Align2::LEFT_TOP,
            "Quem mais usa",
            theme::body(12.5),
            theme::FAINT,
        );
        let most = view.apps.first().map_or(1, |app| app.bytes.max(1));
        let mut budget = 1;
        for (index, app) in view.apps.iter().take(3).enumerate() {
            let row = Rect::from_min_size(
                rect.min + vec2(0.0, 24.0 + 36.0 * index as f32),
                vec2(rect.width(), 34.0),
            );
            let icon = Rect::from_center_size(row.left_center() + vec2(10.0, 0.0), vec2(20.0, 20.0));
            self.paint_icon(ui, icon, app, &mut budget);
            let middle = row.left_center() + vec2(32.0, -4.0);
            widgets::line(
                painter,
                middle,
                row.width() - 110.0,
                &app.name,
                theme::body(13.5),
                theme::TEXT,
            );
            let bytes = format::bytes(app.bytes);
            painter.text(
                row.right_center() - vec2(0.0, 4.0),
                Align2::RIGHT_CENTER,
                bytes,
                theme::figure(14.0),
                theme::MUTED,
            );
            let share = app.bytes as f32 / most as f32;
            let share = anim::spring(ui.ctx(), Id::unique(("top", index)), share, anim::SOFT);
            let track = Rect::from_min_max(
                pos2(row.left() + 32.0, row.bottom() - 6.0),
                pos2(row.right(), row.bottom() - 3.0),
            );
            painter.rect_filled(track, 1.5, theme::SURFACE);
            let bar = Rect::from_min_size(track.min, vec2(track.width() * share.clamp(0.01, 1.0), 3.0));
            painter.rect_filled(bar, 1.5, theme::alpha(theme::tide(self.level.value), 0.7));
        }
        let response = ui
            .interact(rect, Id::unique("top-apps"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Ver todos os processos"));
        if response.clicked() {
            self.go(Page::Processes, now);
        }
    }
}
