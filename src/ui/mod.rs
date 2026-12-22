//! Interface: janela, navegação e o orbe que acompanha o usuário entre telas.

pub(crate) mod anim;
pub(crate) mod orb;
mod pages;
pub(crate) mod theme;
#[cfg(feature = "tour")]
pub(crate) mod tour;
pub(crate) mod widgets;

use crate::core::config::{CleanMode, Config};
use crate::core::engine::{Activity, Engine, Outcome, State};
use crate::core::history::{CleanRecord, History};
use crate::core::memory::MemorySnapshot;
use crate::core::processes::AppGroup;
use crate::core::{cleaner::CleanError, format};
use crate::platform::{app_icon, autostart, icons, window};
use crate::Signals;
use anim::{Spring, LIQUID, SNAPPY, SOFT};
use eframe::egui::{
    self, pos2, vec2, Align2, Context, CursorIcon, Id, Pos2, Rect, ResizeDirection, Role, Sense, TextureHandle, Ui,
    UiBuilder, Vec2, ViewportCommand, WidgetInfo,
};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use widgets::Glyph;

const TITLE: &str = "Maré";
const TITLEBAR: f32 = 46.0;
const RAIL: f32 = 208.0;
const MARGIN: f32 = 40.0;
/// Uma limpeza rápida demais pareceria um erro: a animação dura ao menos isto.
const MIN_CLEANING: f64 = 1.6;
const RESULT_VISIBLE: f64 = 16.0;
const TOAST_VISIBLE: f64 = 4.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Processes,
    Automatic,
    History,
    Settings,
}

const PAGES: [(Page, &str, Glyph); 5] = [
    (Page::Home, "Início", Glyph::Drop),
    (Page::Processes, "Processos", Glyph::Bars),
    (Page::Automatic, "Automático", Glyph::Cycle),
    (Page::History, "Histórico", Glyph::Clock),
    (Page::Settings, "Ajustes", Glyph::Sliders),
];

/// Abre a janela e espera ela fechar. Devolve se foi possível abrir.
pub fn run(engine: &Arc<Engine>, signals: &Arc<Signals>) -> bool {
    let icon = egui::IconData {
        rgba: app_icon::render(64, 0.56, app_icon::tide_rgb(0.4)),
        width: 64,
        height: 64,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(TITLE)
            .with_icon(icon)
            .with_decorations(false)
            .with_inner_size([1080.0, 720.0])
            .with_min_inner_size([960.0, 660.0]),
        centered: true,
        ..Default::default()
    };
    let (engine, signals) = (engine.clone(), signals.clone());
    let result = eframe::run_native(
        "mare",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, engine, signals)))),
    );
    if let Err(error) = &result {
        window::alert(&format!(
            "Não foi possível abrir a janela. Atualize o driver de vídeo e tente de novo.\n\n{error}"
        ));
    }
    result.is_ok()
}

/// Cópia do estado do motor usada durante um quadro.
struct View {
    memory: MemorySnapshot,
    timeline: Vec<f32>,
    apps: Arc<Vec<AppGroup>>,
    activity: Activity,
    config: Config,
    history: History,
}

impl From<&State> for View {
    fn from(state: &State) -> Self {
        Self {
            memory: state.memory,
            timeline: state.timeline.iter().copied().collect(),
            apps: state.apps.clone(),
            activity: state.activity,
            config: state.config.clone(),
            history: state.history.clone(),
        }
    }
}

struct Toast {
    text: String,
    born: f64,
}

struct App {
    engine: Arc<Engine>,
    orb: Option<orb::Orb>,
    page: Page,
    /// Momento em que a tela atual abriu.
    entered: f64,
    frames: u64,

    level: Spring,
    tilt: Spring,
    window_at: Option<Pos2>,
    cleaning_since: Option<f64>,
    ring_at: f64,
    seen_outcome: u64,
    pending: Option<Outcome>,
    result: Option<(CleanRecord, f64)>,
    toasts: Vec<Toast>,

    search: String,
    icons: HashMap<String, Option<TextureHandle>>,
    autostart: bool,
    confirm_clear: Option<f64>,
    system_reduced: bool,
    #[cfg(feature = "tour")]
    tour: tour::Tour,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, engine: Arc<Engine>, signals: Arc<Signals>) -> Self {
        theme::install(&cc.egui_ctx);
        let ctx = cc.egui_ctx.clone();
        engine.attach(Box::new(move || ctx.request_repaint()));
        signals.set_window(Some(cc.egui_ctx.clone()));
        // Resultados de limpezas feitas com a janela fechada não são novidade aqui.
        let seen_outcome = engine.state().outcome.as_ref().map_or(0, |(order, _)| *order);
        Self {
            engine,
            orb: cc.gl.as_deref().and_then(orb::Orb::new),
            page: Page::Home,
            entered: 0.0,
            frames: 0,
            level: Spring::at(0.0),
            tilt: Spring::default(),
            window_at: None,
            cleaning_since: None,
            ring_at: f64::NEG_INFINITY,
            seen_outcome,
            pending: None,
            result: None,
            toasts: Vec::new(),
            search: String::new(),
            icons: HashMap::new(),
            autostart: autostart::is_enabled(),
            confirm_clear: None,
            system_reduced: window::system_reduces_motion(),
            #[cfg(feature = "tour")]
            tour: tour::Tour::default(),
        }
    }

    fn go(&mut self, page: Page, now: f64) {
        if self.page != page {
            self.page = page;
            self.entered = now;
            self.confirm_clear = None;
        }
    }

    fn toast(&mut self, text: impl Into<String>, now: f64) {
        self.toasts.push(Toast {
            text: text.into(),
            born: now,
        });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }

    fn start_cleaning(&mut self, mode: CleanMode) {
        self.result = None;
        #[cfg(feature = "tour")]
        if self.tour_clean() {
            return;
        }
        self.engine.clean(mode);
    }

    /// A limpeza está em curso, na prática ou ainda na animação.
    fn is_cleaning(&self) -> bool {
        self.cleaning_since.is_some()
    }

    /// Liga os acontecimentos do motor à coreografia da tela.
    fn follow_engine(&mut self, view: &View, now: f64) {
        let news = self.engine.state().outcome.clone();
        if let Some((order, outcome)) = news.filter(|(order, _)| *order > self.seen_outcome) {
            self.seen_outcome = order;
            match outcome {
                Outcome::AppCleaned { name, freed } => {
                    self.toast(format!("{name}: {} liberados", format::bytes(freed)), now);
                }
                Outcome::AppDenied { name } => {
                    self.toast(format!("O Windows não permite limpar {name} sem administrador"), now);
                }
                other => {
                    self.pending = Some(other);
                    self.cleaning_since.get_or_insert(now);
                }
            }
        }
        if view.activity != Activity::Idle {
            self.cleaning_since.get_or_insert(now);
        }
        let Some(since) = self.cleaning_since else {
            return;
        };
        let least = if anim::reduced() { 0.0 } else { MIN_CLEANING };
        let failed = matches!(self.pending, Some(Outcome::Failed(_)));
        if view.activity != Activity::Idle || (now - since < least && !failed) {
            return;
        }
        self.cleaning_since = None;
        match self.pending.take() {
            Some(Outcome::Cleaned(record)) => {
                self.ring_at = now;
                if self.page != Page::Home {
                    self.toast(format!("{} liberados", format::bytes(record.freed())), now);
                }
                self.result = Some((record, now));
            }
            Some(Outcome::Failed(CleanError::Declined)) => {
                self.toast(
                    "Limpeza profunda cancelada: ela precisa da permissão de administrador",
                    now,
                );
            }
            Some(Outcome::Failed(CleanError::Failed)) => {
                self.toast("A limpeza profunda não foi concluída. Tente a rápida", now);
            }
            _ => {}
        }
    }

    // --- Moldura --------------------------------------------------------------

    fn titlebar(&mut self, ui: &mut Ui, full: Rect) {
        let ctx = ui.ctx().clone();
        let bar = Rect::from_min_size(full.min, vec2(full.width(), TITLEBAR));
        let drag = ui.interact(bar, Id::unique("titlebar"), Sense::click_and_drag());
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        } else if drag.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let buttons = [
            (Glyph::Close, "Fechar", ViewportCommand::Close),
            (Glyph::Maximize, "Maximizar", ViewportCommand::Maximized(!maximized)),
            (Glyph::Minimize, "Minimizar", ViewportCommand::Minimized(true)),
        ];
        for (index, (icon, label, command)) in buttons.into_iter().enumerate() {
            let width = 46.0;
            let min = pos2(bar.right() - width * (index + 1) as f32, bar.top());
            let rect = Rect::from_min_size(min, vec2(width, 34.0));
            let id = Id::unique(("window", label));
            let response = ui.interact(rect, id, Sense::click());
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
            let hover = anim::toggle(&ctx, id.with("h"), response.hovered() || response.has_focus(), SNAPPY);
            let color = if icon == Glyph::Close {
                theme::tide(1.0)
            } else {
                theme::LINE
            };
            ui.painter().rect_filled(rect, 0.0, theme::alpha(color, hover));
            let lit = if icon == Glyph::Close { theme::INK } else { theme::TEXT };
            widgets::glyph(ui.painter(), rect.center(), icon, theme::mix(theme::MUTED, lit, hover));
            if response.clicked() {
                ctx.send_viewport_cmd(command);
            }
        }
    }

    /// Bordas de redimensionamento, já que a janela não usa a moldura do Windows.
    fn resize_edges(&self, ctx: &Context, full: Rect) {
        const GRIP: f32 = 5.0;
        let (pointer, pressed, maximized) = ctx.input(|i| {
            let maximized = i.viewport().maximized.unwrap_or(false);
            (i.pointer.hover_pos(), i.pointer.primary_pressed(), maximized)
        });
        let Some(at) = pointer.filter(|_| !maximized) else {
            return;
        };
        let (left, right) = (at.x < full.left() + GRIP, at.x > full.right() - GRIP);
        let (top, bottom) = (at.y < full.top() + GRIP, at.y > full.bottom() - GRIP);
        let (direction, cursor) = match (left, right, top, bottom) {
            (true, _, true, _) => (ResizeDirection::NorthWest, CursorIcon::ResizeNwSe),
            (_, true, _, true) => (ResizeDirection::SouthEast, CursorIcon::ResizeNwSe),
            (_, true, true, _) => (ResizeDirection::NorthEast, CursorIcon::ResizeNeSw),
            (true, _, _, true) => (ResizeDirection::SouthWest, CursorIcon::ResizeNeSw),
            (true, ..) => (ResizeDirection::West, CursorIcon::ResizeHorizontal),
            (_, true, ..) => (ResizeDirection::East, CursorIcon::ResizeHorizontal),
            (_, _, true, _) => (ResizeDirection::North, CursorIcon::ResizeVertical),
            (.., true) => (ResizeDirection::South, CursorIcon::ResizeVertical),
            _ => return,
        };
        ctx.set_cursor_icon(cursor);
        if pressed {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }

    fn rail(&mut self, ui: &mut Ui, full: Rect, view: &View, now: f64) {
        let painter = ui.painter().clone();
        painter.text(
            full.min + vec2(28.0, 30.0),
            Align2::LEFT_CENTER,
            TITLE,
            theme::title(21.0),
            theme::TEXT,
        );
        let top = full.top() + 74.0;
        let (row, gap) = (42.0, 4.0);
        let current = PAGES.iter().position(|(page, ..)| *page == self.page).unwrap_or(0) as f32;
        // Dois lados com molas de rigidez diferente: o marcador estica ao viajar.
        let ctx = ui.ctx().clone();
        let lead = anim::spring(&ctx, Id::unique("nav-lead"), current, SNAPPY);
        let trail = anim::spring(&ctx, Id::unique("nav-trail"), current, SOFT);
        let y = |t: f32| top + t * (row + gap);
        let marker = Rect::from_min_max(
            pos2(full.left() + 16.0, y(lead.min(trail))),
            pos2(full.left() + RAIL - 8.0, y(lead.max(trail)) + row),
        );
        painter.rect_filled(marker, 11.0, theme::SURFACE);

        for (index, (page, label, icon)) in PAGES.into_iter().enumerate() {
            let rect = Rect::from_min_size(pos2(full.left() + 16.0, y(index as f32)), vec2(RAIL - 24.0, row));
            let id = Id::unique(("nav", index));
            let response = ui
                .interact(rect, id, Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let selected = page == self.page;
            response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, label));
            let lit = anim::toggle(&ctx, id.with("s"), selected, SNAPPY);
            let hover = anim::toggle(&ctx, id.with("h"), response.hovered() || response.has_focus(), SNAPPY);
            let color = theme::mix(theme::MUTED, theme::TEXT, lit.max(hover * 0.7));
            let accent = theme::mix(color, theme::tide(self.level.value), lit);
            let nudge = 3.0 * hover * (1.0 - lit);
            let middle = rect.left_center();
            widgets::glyph(&painter, middle + vec2(22.0 + nudge, 0.0), icon, accent);
            painter.text(
                middle + vec2(44.0 + nudge, 0.0),
                Align2::LEFT_CENTER,
                label,
                theme::strong(14.0),
                color,
            );
            if page == Page::Automatic && view.config.auto.enabled {
                painter.circle_filled(rect.right_center() - vec2(16.0, 0.0), 3.5, theme::tide(0.0));
            }
            if response.clicked() {
                self.go(page, now);
            }
        }
    }

    /// Posição do orbe grande, na tela inicial.
    fn home_orb(content: Rect) -> (Pos2, f32) {
        let stage = Rect::from_min_max(
            content.min,
            pos2(content.right() - pages::home::PANEL, content.bottom()),
        );
        let radius = (stage.width() * 0.40).min(stage.height() * 0.33);
        (stage.center() - vec2(0.0, 10.0), radius)
    }

    fn orb(&mut self, ui: &Ui, full: Rect, content: Rect, now: f64) {
        let ctx = ui.ctx();
        let (big, big_radius) = Self::home_orb(content);
        let small = pos2(full.left() + RAIL / 2.0, full.bottom() - 92.0);
        let travel = anim::toggle(ctx, Id::unique("orb-travel"), self.page == Page::Home, SOFT);
        let center = small.lerp(big, travel);
        let radius = anim::lerp(44.0, big_radius, travel).max(20.0);

        let cleaning = self.is_cleaning();
        let churn = anim::toggle(ctx, Id::unique("orb-churn"), cleaning, SOFT).clamp(0.0, 1.0);
        let pointer = ctx.input(|i| i.pointer.hover_pos()).unwrap_or(center);
        let toward = (pointer - center) / full.width();
        let look = vec2(
            anim::spring(ctx, Id::unique("look-x"), toward.x, SOFT),
            anim::spring(ctx, Id::unique("look-y"), toward.y, SOFT),
        );
        let ring = if anim::reduced() {
            1.0
        } else {
            ((now - self.ring_at) / 1.3).clamp(0.0, 1.0) as f32
        };
        let shape = orb::Look {
            center,
            radius,
            time: if anim::reduced() { 12.0 } else { (now % 3600.0) as f32 },
            level: self.level.value,
            color: theme::tide(self.level.value),
            tilt: self.tilt.value,
            churn: if anim::reduced() { 0.0 } else { churn },
            ring,
            detail: travel > 0.5,
            look,
        };
        match self.orb {
            Some(orb) => {
                ui.painter().add(orb.shape(shape));
            }
            None => orb::fallback(ui.painter(), &shape),
        }

        let painter = ui.painter();
        let grand = ((travel - 0.7) / 0.3).clamp(0.0, 1.0);
        let percent = (self.level.value * 100.0).round().clamp(0.0, 100.0) as u32;
        if grand > 0.0 {
            orb::percent(painter, center, big_radius, percent, grand);
        }
        let tiny = 1.0 - (travel / 0.3).clamp(0.0, 1.0);
        if tiny > 0.0 {
            let below = small + vec2(0.0, 62.0);
            let text = format!("{percent}% em uso");
            painter.text(
                below,
                Align2::CENTER_CENTER,
                text,
                theme::strong(13.0),
                theme::alpha(theme::MUTED, tiny),
            );
        }
    }

    /// O líquido balança quando a janela é arrastada.
    fn slosh(&mut self, ctx: &Context) {
        let at = ctx.input(|i| i.viewport().outer_rect).map(|r| r.min);
        let moved = match (at, self.window_at) {
            (Some(now), Some(before)) => (now.x - before.x).clamp(-60.0, 60.0),
            _ => 0.0,
        };
        self.window_at = at;
        if anim::reduced() {
            self.tilt = Spring::default();
            return;
        }
        self.tilt.velocity = (self.tilt.velocity + moved * 0.05).clamp(-3.0, 3.0);
        if self.tilt.step(0.0, anim::delta(ctx), LIQUID) {
            ctx.request_repaint();
        }
        self.tilt.value = self.tilt.value.clamp(-0.4, 0.4);
    }

    fn toasts(&mut self, ui: &Ui, content: Rect, now: f64) {
        self.toasts.retain(|toast| now - toast.born < TOAST_VISIBLE);
        let ctx = ui.ctx();
        let layer = egui::LayerId::new(egui::Order::Foreground, Id::unique("toasts"));
        let painter = ctx.layer_painter(layer);
        for (index, toast) in self.toasts.iter().rev().enumerate() {
            let age = now - toast.born;
            let seen = if anim::reduced() {
                1.0
            } else {
                anim::ease_out((age / 0.35) as f32) * ((TOAST_VISIBLE - age) / 0.3).clamp(0.0, 1.0) as f32
            };
            let galley = painter.layout(
                toast.text.clone(),
                theme::strong(13.5),
                theme::TEXT,
                content.width() - 120.0,
            );
            let size = galley.size() + vec2(36.0, 22.0);
            let bottom = content.bottom() - 28.0 - index as f32 * 52.0 + 18.0 * (1.0 - seen);
            let rect = Rect::from_min_size(pos2(content.center().x - size.x / 2.0, bottom - size.y), size);
            painter.rect(
                rect,
                12.0,
                theme::alpha(theme::RAISED, seen),
                egui::Stroke::new(1.0, theme::alpha(theme::LINE, seen)),
                egui::StrokeKind::Inside,
            );
            painter.galley_with_override_text_color(
                rect.min + vec2(18.0, 11.0),
                galley,
                theme::alpha(theme::TEXT, seen),
            );
        }
        if !self.toasts.is_empty() {
            ctx.request_repaint();
        }
    }

    /// Ícone do programa. Carrega poucos por quadro para não travar a rolagem.
    fn icon(&mut self, ctx: &Context, path: &str, budget: &mut u32) -> Option<TextureHandle> {
        if let Some(known) = self.icons.get(path) {
            return known.clone();
        }
        if *budget == 0 {
            ctx.request_repaint();
            return None;
        }
        *budget -= 1;
        let texture = icons::extract(path).map(|pixels| {
            let image = egui::ColorImage::from_rgba_unmultiplied([icons::SIZE; 2], &pixels);
            ctx.load_texture(path, image, egui::TextureOptions::LINEAR)
        });
        self.icons.insert(path.to_owned(), texture.clone());
        texture
    }

    /// Ícone do aplicativo ou, sem ícone, a inicial do nome.
    fn paint_icon(&mut self, ui: &Ui, rect: Rect, app: &AppGroup, budget: &mut u32) {
        let texture = app.path.as_deref().and_then(|path| self.icon(ui.ctx(), path, budget));
        if let Some(texture) = texture {
            egui::Image::new(&texture).paint_at(ui, rect);
            return;
        }
        let painter = ui.painter();
        painter.rect_filled(rect, rect.width() * 0.28, theme::RAISED);
        let initial = app.name.chars().next().unwrap_or('?').to_uppercase().to_string();
        let font = theme::strong(rect.width() * 0.46);
        painter.text(rect.center(), Align2::CENTER_CENTER, initial, font, theme::MUTED);
    }

    /// Ritmo de redesenho do líquido: cheio em destaque, mínimo quando ninguém olha.
    fn pace(&self, ctx: &Context) {
        if anim::reduced() {
            return;
        }
        let (focused, minimized) = ctx.input(|i| {
            let viewport = i.viewport();
            (viewport.focused.unwrap_or(true), viewport.minimized.unwrap_or(false))
        });
        let fps = match (minimized, focused, self.page) {
            (true, ..) => return,
            (_, false, _) => 24.0,
            (_, true, Page::Home) => 60.0,
            _ => 30.0,
        };
        let fps = if self.is_cleaning() { 60.0 } else { fps };
        ctx.request_repaint_after(Duration::from_secs_f32(1.0 / fps));
    }
}

impl eframe::App for App {
    #[cfg(feature = "tour")]
    fn raw_input_hook(&mut self, _ctx: &Context, raw: &mut egui::RawInput) {
        self.tour_input(raw);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        if self.frames == 0 {
            self.entered = now;
        }
        if self.frames == 1 {
            window::polish(TITLE, [theme::LINE.r(), theme::LINE.g(), theme::LINE.b()]);
        }
        self.frames += 1;

        let mut view = View::from(&*self.engine.state());
        anim::set_reduced(view.config.reduce_motion || self.system_reduced);
        #[cfg(feature = "tour")]
        self.tour_view(&mut view, now);
        #[cfg(not(feature = "tour"))]
        let _ = &mut view;
        self.follow_engine(&view, now);

        // Durante a limpeza o nível espera: ele desce de uma vez, no final.
        if !self.is_cleaning() {
            if anim::reduced() {
                self.level = Spring::at(view.memory.ratio());
            } else if self.level.step(view.memory.ratio(), anim::delta(&ctx), LIQUID) {
                ctx.request_repaint();
            }
        }
        self.slosh(&ctx);

        let full = ctx.viewport_rect();
        let content = Rect::from_min_max(full.min + vec2(RAIL, TITLEBAR), full.max);
        ui.painter().rect_filled(full, 0.0, theme::BG);
        self.titlebar(ui, full);
        self.orb(ui, full, content, now);
        self.rail(ui, full, &view, now);

        let mut page = ui.new_child(UiBuilder::new().id_salt(self.page as u8).max_rect(content));
        page.set_clip_rect(content);
        match self.page {
            Page::Home => self.home(&mut page, content, &view, now),
            Page::Processes => self.processes(&mut page, content, &view),
            Page::Automatic => self.automatic(&mut page, content, &view),
            Page::History => self.history(&mut page, content, &view, now),
            Page::Settings => self.settings(&mut page, content, &view, now),
        }
        self.toasts(ui, content, now);
        self.resize_edges(&ctx, full);
        self.pace(&ctx);
        #[cfg(feature = "tour")]
        self.tour_frame(&ctx);
    }
}

/// Título e apoio no topo de uma tela. Devolve o y onde o conteúdo começa.
fn heading(ui: &Ui, content: Rect, since: f64, title: &str, support: &str) -> f32 {
    let seen = anim::entrance(ui.ctx(), since, 0);
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(seen);
    let at = pos2(content.left() + MARGIN, content.top() + 14.0 + 12.0 * (1.0 - seen));
    let height = widgets::paragraph(&painter, at, 400.0, title, theme::title(30.0), theme::TEXT);
    let width = (content.width() - MARGIN * 2.0).min(620.0);
    let below = at + vec2(0.0, height + 6.0);
    let support = widgets::paragraph(&painter, below, width, support, theme::body(14.0), theme::MUTED);
    content.top() + 14.0 + height + 6.0 + support + 26.0
}

/// Filho que surge deslizando, na ordem `index`.
pub(crate) fn reveal(ui: &mut Ui, rect: Rect, since: f64, index: usize) -> (Ui, Rect) {
    let seen = anim::entrance(ui.ctx(), since, index);
    let rect = rect.translate(Vec2::new(0.0, 16.0 * (1.0 - seen)));
    let mut child = ui.new_child(UiBuilder::new().id_salt(("reveal", index)).max_rect(rect));
    child.multiply_opacity(seen);
    (child, rect)
}
