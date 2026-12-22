//! Automático: quando limpar sem ser chamado.

use crate::core::config::{Config, MAX_THRESHOLD, MIN_THRESHOLD};
use crate::core::format;
use crate::ui::{heading, reveal, theme, widgets, App, View, MARGIN};
use eframe::egui::{pos2, vec2, Align2, Id, Rect, Ui};
use widgets::Slider;

const INTERVALS: [u32; 10] = [10, 15, 20, 30, 45, 60, 90, 120, 180, 240];
/// O trilho vai de 0% a 100%, de 5 em 5, na mesma escala do uso atual.
const PERCENT_STEPS: usize = 21;

struct Trigger<'a> {
    title: &'a str,
    support: String,
    value: String,
    on: bool,
}

impl App {
    pub fn automatic(&mut self, ui: &mut Ui, content: Rect, view: &View) {
        let since = self.entered;
        let auto = &view.config.auto;
        let support = "O Maré faz a limpeza rápida sozinho e poupa o aplicativo que você está usando no momento.";
        let top = heading(ui, content, since, "Automático", support);
        let width = content.width() - MARGIN * 2.0;
        let left = content.left() + MARGIN;

        let (child, rect) = reveal(ui, Rect::from_min_size(pos2(left, top), vec2(width, 84.0)), since, 1);
        let painter = child.painter();
        widgets::card(painter, rect);
        let title = if auto.enabled {
            "Limpeza automática ligada"
        } else {
            "Limpeza automática desligada"
        };
        let state = match (auto.enabled, auto.by_usage, auto.by_interval) {
            (false, ..) => "Nada acontece sem você pedir.".to_owned(),
            (_, false, false) => "Escolha pelo menos um gatilho abaixo.".to_owned(),
            (_, true, false) => format!("Limpa ao chegar a {}% de uso.", auto.threshold),
            (_, false, true) => format!("Limpa a cada {}.", format::minutes(auto.interval_min)),
            (_, true, true) => format!(
                "Limpa ao chegar a {}% de uso ou a cada {}.",
                auto.threshold,
                format::minutes(auto.interval_min)
            ),
        };
        let middle = rect.left_center() + vec2(24.0, 0.0);
        painter.text(
            middle - vec2(0.0, 11.0),
            Align2::LEFT_CENTER,
            title,
            theme::strong(16.0),
            theme::TEXT,
        );
        painter.text(
            middle + vec2(0.0, 12.0),
            Align2::LEFT_CENTER,
            state,
            theme::body(13.5),
            theme::MUTED,
        );
        let knob = rect.right_center() - vec2(24.0, 0.0);
        if widgets::switch(&child, Id::unique("auto"), knob, auto.enabled, "Limpeza automática") {
            self.change(|c| c.auto.enabled = !c.auto.enabled);
        }

        let ratio = view.memory.ratio();
        let area = Rect::from_min_size(pos2(left, top + 100.0), vec2(width, 150.0));
        let (child, rect) = reveal(ui, area, since, 2);
        let usage = Trigger {
            title: "Por uso",
            support: format!(
                "Agora em {}. A barra mostra o uso atual, o botão marca o limite.",
                format::percent(ratio)
            ),
            value: format!("{}%", auto.threshold),
            on: auto.by_usage,
        };
        if trigger(&child, rect, "usage", &usage) {
            self.change(|c| c.auto.by_usage = !c.auto.by_usage);
        }
        let slider = Slider {
            label: "Limite de uso, em porcentagem",
            step: (auto.threshold / 5) as usize,
            steps: PERCENT_STEPS,
            meter: Some((ratio, theme::tide(ratio))),
            enabled: auto.by_usage,
        };
        if let Some(step) = widgets::slider(&child, Id::unique("threshold"), track(rect), slider) {
            self.change(|c| {
                c.auto.threshold = (5 * step as u32).clamp(MIN_THRESHOLD, MAX_THRESHOLD);
                c.auto.by_usage = true;
            });
        }

        let area = area.translate(vec2(0.0, 166.0));
        let (child, rect) = reveal(ui, area, since, 3);
        let interval = Trigger {
            title: "Por tempo",
            support: "Limpa de tempos em tempos, com a memória cheia ou não.".to_owned(),
            value: format::minutes(auto.interval_min),
            on: auto.by_interval,
        };
        if trigger(&child, rect, "interval", &interval) {
            self.change(|c| c.auto.by_interval = !c.auto.by_interval);
        }
        let step = INTERVALS
            .iter()
            .position(|&m| m >= auto.interval_min)
            .unwrap_or(INTERVALS.len() - 1);
        let slider = Slider {
            label: "Intervalo entre limpezas",
            step,
            steps: INTERVALS.len(),
            meter: None,
            enabled: auto.by_interval,
        };
        if let Some(step) = widgets::slider(&child, Id::unique("every"), track(rect), slider) {
            self.change(|c| {
                c.auto.interval_min = INTERVALS[step];
                c.auto.by_interval = true;
            });
        }

        let note = Rect::from_min_size(pos2(left, area.bottom() + 18.0), vec2(width, 40.0));
        let (child, rect) = reveal(ui, note, since, 4);
        let text = if view.config.close_to_tray {
            "Continua funcionando na bandeja quando você fecha a janela. Entre duas limpezas por uso, espera pelo menos 5 minutos."
        } else {
            "Só funciona com a janela aberta. Para continuar depois de fechar, ligue \"Manter na bandeja\" em Ajustes."
        };
        widgets::paragraph(child.painter(), rect.min, width, text, theme::body(13.0), theme::FAINT);
    }

    pub fn change(&self, change: impl FnOnce(&mut Config)) {
        self.engine.update_config(change);
    }
}

fn track(card: Rect) -> Rect {
    Rect::from_min_max(
        pos2(card.left() + 32.0, card.bottom() - 52.0),
        pos2(card.right() - 32.0, card.bottom() - 16.0),
    )
}

/// Cartão de gatilho. Devolve `true` se o interruptor foi acionado.
fn trigger(ui: &Ui, rect: Rect, id: &str, trigger: &Trigger<'_>) -> bool {
    let painter = ui.painter();
    widgets::card(painter, rect);
    let at = rect.min + vec2(24.0, 32.0);
    painter.text(at, Align2::LEFT_CENTER, trigger.title, theme::strong(16.0), theme::TEXT);
    let below = at + vec2(0.0, 24.0);
    widgets::line(
        painter,
        below,
        rect.width() - 220.0,
        &trigger.support,
        theme::body(13.0),
        theme::MUTED,
    );
    let knob = pos2(rect.right() - 24.0, at.y + 8.0);
    let color = if trigger.on { theme::TEXT } else { theme::FAINT };
    painter.text(
        knob - vec2(66.0, 0.0),
        Align2::RIGHT_CENTER,
        &trigger.value,
        theme::figure(24.0),
        color,
    );
    widgets::switch(ui, Id::unique(id), knob, trigger.on, trigger.title)
}
