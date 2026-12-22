//! Janela do instalador: o orbe enche ao instalar e esvazia ao remover.

use super::files::{self, Places};
use super::{Options, Payload};
use crate::platform::{app_icon, window};
use crate::ui::anim::{self, Spring, LIQUID, SNAPPY, SOFT};
use crate::ui::widgets::{self, Glyph, Kind};
use crate::ui::{orb, reveal, theme};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Context, Id, Pos2, Rect, Role, Sense, Ui, ViewportCommand, WidgetInfo,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SIZE: [f32; 2] = [860.0, 560.0];
const ORB: Pos2 = pos2(250.0, 284.0);
const RADIUS: f32 = 158.0;
const LEFT: f32 = 484.0;
const WIDTH: f32 = 326.0;
/// Copiar um arquivo leva um piscar; a maré precisa de tempo para subir.
const MIN_WORKING: f64 = 2.6;
/// Nível em repouso, antes de começar.
const LOW: f32 = 0.20;
const HIGH: f32 = 0.72;
/// Abaixo do fundo do vidro, para não sobrar uma poça.
const EMPTY: f32 = -0.12;

#[derive(Clone, Copy)]
pub enum Job {
    Install(Payload),
    Uninstall,
}

#[derive(Clone, PartialEq)]
enum Stage {
    Ask,
    Working,
    Done,
    Failed(String),
}

/// Andamento escrito pela thread de trabalho.
#[derive(Default)]
struct Work {
    progress: f32,
    result: Option<Result<(), String>>,
}

/// Abre a janela e devolve o código de saída: 0 só se o trabalho terminou.
pub fn run(job: Job, places: Places) -> i32 {
    let title = match job {
        Job::Install(_) => "Instalar o Maré",
        Job::Uninstall => "Desinstalar o Maré",
    };
    let icon = egui::IconData {
        rgba: app_icon::render(64, 0.56, app_icon::tide_rgb(0.4)),
        width: 64,
        height: 64,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_icon(icon)
            .with_decorations(false)
            .with_resizable(false)
            .with_inner_size(SIZE),
        centered: true,
        ..Default::default()
    };
    let finished = Arc::new(Mutex::new(false));
    let flag = finished.clone();
    let result = eframe::run_native(
        "mare-setup",
        options,
        Box::new(move |cc| Ok(Box::new(Setup::new(cc, job, places, title, flag)))),
    );
    if let Err(error) = result {
        window::alert(&format!(
            "Não foi possível abrir a janela. Atualize o driver de vídeo.\n\n{error}"
        ));
        return 1;
    }
    let done = *finished.lock().unwrap_or_else(|e| e.into_inner());
    i32::from(!done)
}

struct Setup {
    job: Job,
    places: Places,
    title: &'static str,
    finished: Arc<Mutex<bool>>,
    orb: Option<orb::Orb>,
    updating: bool,
    options: Options,
    stage: Stage,
    since: f64,
    work: Arc<Mutex<Work>>,
    level: Spring,
    ring_at: f64,
    frames: u64,
    #[cfg(feature = "tour")]
    tour: Option<crate::ui::tour::Director>,
}

impl Setup {
    fn new(
        cc: &eframe::CreationContext<'_>,
        job: Job,
        places: Places,
        title: &'static str,
        finished: Arc<Mutex<bool>>,
    ) -> Self {
        theme::install(&cc.egui_ctx);
        anim::set_reduced(window::system_reduces_motion());
        let updating = places.installed();
        Self {
            job,
            title,
            finished,
            orb: cc.gl.as_deref().and_then(orb::Orb::new),
            updating,
            options: places.choices(),
            places,
            stage: Stage::Ask,
            since: 0.0,
            work: Arc::default(),
            level: Spring::at(0.0),
            ring_at: f64::NEG_INFINITY,
            frames: 0,
            #[cfg(feature = "tour")]
            tour: crate::ui::tour::Director::new(match job {
                Job::Install(_) => script::INSTALL,
                Job::Uninstall => script::UNINSTALL,
            }),
        }
    }

    fn installing(&self) -> bool {
        matches!(self.job, Job::Install(_))
    }

    fn enter(&mut self, stage: Stage, now: f64) {
        self.stage = stage;
        self.since = now;
    }

    fn start(&mut self, ctx: &Context, now: f64) {
        self.enter(Stage::Working, now);
        self.work = Arc::default();
        let (work, places, options, job) = (self.work.clone(), self.places.clone(), self.options, self.job);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let lock = || work.lock().unwrap_or_else(|e| e.into_inner());
            let report = |progress: f32| {
                lock().progress = progress;
                ctx.request_repaint();
            };
            let result = match job {
                Job::Install(payload) => files::install(&places, payload, options, &report),
                Job::Uninstall => files::uninstall(&places, options, &report),
            };
            lock().result = Some(result);
            ctx.request_repaint();
        });
    }

    /// Andamento mostrado: o real, sem passar do ritmo da animação.
    fn progress(&self, now: f64) -> f32 {
        let real = self.work.lock().unwrap_or_else(|e| e.into_inner()).progress;
        if anim::reduced() {
            return real;
        }
        real.min(((now - self.since) / (MIN_WORKING - 0.5)) as f32)
    }

    fn follow_work(&mut self, now: f64) {
        if self.stage != Stage::Working {
            return;
        }
        let failed = matches!(self.work.lock().unwrap_or_else(|e| e.into_inner()).result, Some(Err(_)));
        let least = if anim::reduced() || failed { 0.0 } else { MIN_WORKING };
        if now - self.since < least {
            return;
        }
        let result = self.work.lock().unwrap_or_else(|e| e.into_inner()).result.take();
        match result {
            Some(Ok(())) => {
                *self.finished.lock().unwrap_or_else(|e| e.into_inner()) = true;
                self.ring_at = now;
                self.enter(Stage::Done, now);
            }
            Some(Err(message)) => self.enter(Stage::Failed(message), now),
            None => {}
        }
    }

    fn accent(&self) -> Color32 {
        theme::tide(if self.installing() { 0.0 } else { 1.0 })
    }

    fn orb(&mut self, ui: &Ui, now: f64) {
        let ctx = ui.ctx();
        let working = self.stage == Stage::Working;
        let progress = self.progress(now);
        let target = match (&self.stage, self.installing()) {
            (Stage::Working, true) => anim::lerp(LOW, 1.0, progress),
            (Stage::Working, false) => anim::lerp(HIGH, EMPTY, progress),
            // O orbe pronto assenta num nível sereno, com a superfície à vista.
            (Stage::Done, true) => HIGH,
            (Stage::Done, false) => EMPTY,
            (_, true) => LOW,
            (_, false) => HIGH,
        };
        if anim::reduced() {
            self.level = Spring::at(target);
        } else {
            self.level
                .step(target, anim::delta(ctx), if working { SOFT } else { LIQUID });
        }
        let churn = anim::toggle(ctx, Id::unique("churn"), working, SOFT).clamp(0.0, 1.0);
        let pointer = ctx.input(|i| i.pointer.hover_pos()).unwrap_or(ORB);
        let toward = (pointer - ORB) / SIZE[0];
        let still = anim::reduced();
        let look = orb::Look {
            center: ORB,
            radius: RADIUS,
            time: if still { 12.0 } else { now as f32 },
            level: self.level.value.clamp(EMPTY, 1.05),
            color: self.accent(),
            tilt: 0.0,
            churn: if still { 0.0 } else { churn },
            ring: if still {
                1.0
            } else {
                ((now - self.ring_at) / 1.3).clamp(0.0, 1.0) as f32
            },
            detail: true,
            look: vec2(
                anim::spring(ctx, Id::unique("look-x"), toward.x, SOFT),
                anim::spring(ctx, Id::unique("look-y"), toward.y, SOFT),
            ),
        };
        match self.orb {
            Some(orb) => {
                ui.painter().add(orb.shape(look));
            }
            None => orb::fallback(ui.painter(), &look),
        }
        let shown = anim::toggle(ctx, Id::unique("percent"), working, SOFT).clamp(0.0, 1.0);
        // Some rápido, para dar lugar ao sinal de concluído.
        let shown = if working { shown } else { ((shown - 0.6) / 0.4).max(0.0) };
        if shown > 0.01 {
            let progress = if working { progress } else { 1.0 };
            orb::percent(ui.painter(), ORB, RADIUS, (progress * 100.0) as u32, shown);
        }
        let marked = anim::toggle(ctx, Id::unique("check"), self.stage == Stage::Done, LIQUID);
        if marked > 0.01 {
            check(ui.painter(), ORB, 46.0, marked);
        }
    }

    fn titlebar(&self, ui: &Ui) {
        let ctx = ui.ctx();
        let bar = Rect::from_min_size(Pos2::ZERO, vec2(SIZE[0], 46.0));
        if ui.interact(bar, Id::unique("bar"), Sense::drag()).drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        // Fechar no meio deixaria a instalação pela metade.
        if self.stage == Stage::Working {
            return;
        }
        let rect = Rect::from_min_size(pos2(SIZE[0] - 46.0, 0.0), vec2(46.0, 34.0));
        let id = Id::unique("close");
        let response = ui.interact(rect, id, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Fechar"));
        let hover = anim::toggle(ctx, id.with("h"), response.hovered() || response.has_focus(), SNAPPY);
        ui.painter()
            .rect_filled(rect, 0.0, theme::alpha(theme::tide(1.0), hover));
        widgets::glyph(
            ui.painter(),
            rect.center(),
            Glyph::Close,
            theme::mix(theme::MUTED, theme::INK, hover),
        );
        if response.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn heading(&self, ui: &mut Ui, title: &str, support: &str) {
        let area = Rect::from_min_size(pos2(LEFT, 118.0), vec2(WIDTH, 130.0));
        let (child, rect) = reveal(ui, area, self.since, 0);
        let painter = child.painter();
        let height = widgets::paragraph(painter, rect.min, WIDTH, title, theme::title(34.0), theme::TEXT);
        let below = rect.min + vec2(0.0, height + 10.0);
        widgets::paragraph(painter, below, WIDTH, support, theme::body(15.0), theme::MUTED);
    }

    fn choice(&self, ui: &mut Ui, index: usize, title: &str, on: bool) -> bool {
        let area = Rect::from_min_size(pos2(LEFT, 262.0 + 48.0 * index as f32), vec2(WIDTH, 48.0));
        let (child, rect) = reveal(ui, area, self.since, index + 1);
        if index > 0 {
            child.painter().hline(rect.x_range(), rect.top(), (1.0, theme::RAISED));
        }
        let at = rect.left_center();
        child
            .painter()
            .text(at, Align2::LEFT_CENTER, title, theme::strong(14.0), theme::TEXT);
        widgets::switch(&child, Id::unique(title), rect.right_center(), on, title)
    }

    fn action(&self, ui: &mut Ui, label: &str, busy: Option<f32>) -> bool {
        let area = Rect::from_min_size(pos2(LEFT, 384.0), vec2(WIDTH, 56.0));
        let since = if busy.is_some() { f64::NEG_INFINITY } else { self.since };
        let (child, rect) = reveal(ui, area, since, 3);
        widgets::primary(&child, Id::unique("action"), rect, label, self.accent(), busy).clicked()
    }

    fn secondary(&self, ui: &mut Ui, label: &str) {
        let area = Rect::from_min_size(pos2(LEFT, 452.0), vec2(WIDTH, 40.0));
        let (child, rect) = reveal(ui, area, self.since, 4);
        if widgets::button(&child, Id::unique("secondary"), rect, label, Kind::Quiet, true).clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn note(&self, ui: &mut Ui, text: &str) {
        let area = Rect::from_min_size(pos2(LEFT, 456.0), vec2(WIDTH, 40.0));
        let (child, rect) = reveal(ui, area, self.since, 4);
        widgets::paragraph(child.painter(), rect.min, WIDTH, text, theme::body(12.5), theme::FAINT);
    }

    fn panel(&mut self, ui: &mut Ui, now: f64) {
        let ctx = ui.ctx().clone();
        let installing = self.installing();
        match self.stage.clone() {
            Stage::Ask if installing => {
                let (title, support, label) = if self.updating {
                    let support = "Suas configurações e seu histórico continuam como estão.";
                    (
                        format!("Atualizar para {}", env!("CARGO_PKG_VERSION")),
                        support,
                        "Atualizar",
                    )
                } else {
                    (
                        "Maré".to_owned(),
                        "Veja a memória do seu PC e recupere o que está parado, sem fechar nada.",
                        "Instalar",
                    )
                };
                self.heading(ui, &title, support);
                if self.choice(ui, 0, "Atalho na área de trabalho", self.options.desktop) {
                    self.options.desktop ^= true;
                }
                if self.choice(ui, 1, "Iniciar com o Windows", self.options.autostart) {
                    self.options.autostart ^= true;
                }
                if self.action(ui, label, None) {
                    self.start(&ctx, now);
                }
                self.note(
                    ui,
                    "Instala só para você, sem pedir administrador. O Maré não usa a internet.",
                );
            }
            Stage::Ask => {
                self.heading(
                    ui,
                    "Remover o Maré?",
                    "O aplicativo e os atalhos saem deste computador.",
                );
                if self.choice(ui, 0, "Apagar ajustes e histórico", self.options.erase_data) {
                    self.options.erase_data ^= true;
                }
                if self.action(ui, "Desinstalar", None) {
                    self.start(&ctx, now);
                }
                self.secondary(ui, "Manter o Maré");
            }
            Stage::Working => {
                let (title, support, label) = if installing {
                    (
                        "Enchendo a maré",
                        "Copiando o aplicativo e criando os atalhos.",
                        "Instalando…",
                    )
                } else {
                    (
                        "Maré baixando",
                        "Removendo o aplicativo e os atalhos.",
                        "Desinstalando…",
                    )
                };
                self.heading(ui, title, support);
                let progress = self.progress(now);
                self.action(ui, label, Some(progress));
            }
            Stage::Done if installing => {
                self.heading(
                    ui,
                    "Tudo pronto",
                    "O Maré está no menu Iniciar. Com a janela fechada, ele fica ao lado do relógio.",
                );
                if self.action(ui, "Abrir o Maré", None) {
                    let mut command = std::process::Command::new(self.places.program());
                    match command.current_dir(&self.places.folder).spawn() {
                        Ok(_) => ctx.send_viewport_cmd(ViewportCommand::Close),
                        Err(error) => {
                            let message = format!("O Maré foi instalado, mas não abriu. {error}");
                            self.enter(Stage::Failed(message), now);
                        }
                    }
                }
                self.secondary(ui, "Fechar");
            }
            Stage::Done => {
                let support = if self.options.erase_data {
                    "O aplicativo, os atalhos, os ajustes e o histórico foram apagados."
                } else {
                    "Seus ajustes e seu histórico ficaram guardados, caso você volte."
                };
                self.heading(ui, "Maré removido", support);
                self.secondary(ui, "Fechar");
            }
            Stage::Failed(message) => {
                self.heading(ui, "Não deu certo", &message);
                if self.action(ui, "Tentar de novo", None) {
                    self.start(&ctx, now);
                }
                self.secondary(ui, "Fechar");
            }
        }
    }
}

#[cfg(feature = "tour")]
mod script {
    use crate::ui::tour::{Act, Script};

    pub const INSTALL: Script = &[
        (2.0, Act::To(787.0, 334.0)),
        (2.2, Act::Click),
        (3.2, Act::To(647.0, 412.0)),
        (3.5, Act::Click),
        (5.4, Act::To(700.0, 330.0)),
        (8.6, Act::To(647.0, 412.0)),
        (9.4, Act::End),
    ];
    pub const UNINSTALL: Script = &[
        (2.2, Act::To(647.0, 412.0)),
        (2.5, Act::Click),
        (4.2, Act::To(700.0, 330.0)),
        (8.0, Act::End),
    ];
}

impl eframe::App for Setup {
    #[cfg(feature = "tour")]
    fn raw_input_hook(&mut self, _ctx: &Context, raw: &mut egui::RawInput) {
        if let Some(director) = &mut self.tour {
            director.feed(raw);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        if self.frames == 0 {
            self.since = now;
        }
        if self.frames == 1 {
            window::polish(self.title, [theme::LINE.r(), theme::LINE.g(), theme::LINE.b()]);
        }
        self.frames += 1;
        // Alt+F4 também espera o trabalho terminar.
        if self.stage == Stage::Working && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        self.follow_work(now);

        ui.painter().rect_filled(ctx.viewport_rect(), 0.0, theme::BG);
        self.orb(ui, now);
        self.titlebar(ui);
        self.panel(ui, now);
        if !anim::reduced() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        #[cfg(feature = "tour")]
        if let Some(director) = &self.tour {
            director.shoot(&ctx);
        }
    }
}

/// Sinal de concluído que se desenha sozinho.
fn check(painter: &egui::Painter, center: Pos2, size: f32, t: f32) {
    let points = [
        center + vec2(-0.62, 0.02) * size,
        center + vec2(-0.18, 0.46) * size,
        center + vec2(0.66, -0.44) * size,
    ];
    let reach = t.clamp(0.0, 1.0);
    let middle = 0.34;
    let first = points[0].lerp(points[1], (reach / middle).min(1.0));
    let mut line = vec![points[0], first];
    if reach > middle {
        line.push(points[1].lerp(points[2], (reach - middle) / (1.0 - middle)));
    }
    for (offset, color) in [(3.0, theme::alpha(theme::BG, 0.4)), (0.0, theme::TEXT)] {
        let line: Vec<Pos2> = line.iter().map(|p| *p + vec2(0.0, offset)).collect();
        for &end in &line {
            painter.circle_filled(end, 5.0, color);
        }
        painter.line(line, egui::Stroke::new(10.0, color));
    }
}
