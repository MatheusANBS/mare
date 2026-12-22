//! Grava as animações da documentação. Só existe com `--features tour`.
//!
//! `MARE_RECORD=arquivo.mkv` move um cursor pela interface e clica de verdade,
//! com relógio próprio (30 quadros por segundo, seja qual for o PC) e dados de
//! exemplo, para nenhuma imagem mostrar os programas de quem grava.
//! Use `scripts/gravar-midia.ps1`.

use super::{anim, theme, App, View};
use crate::core::config::CleanMode;
use crate::core::engine::{Activity, Outcome, TIMELINE};
use crate::core::history::{CleanRecord, History, Trigger};
use crate::core::memory::MemorySnapshot;
use crate::core::processes::AppGroup;
use eframe::egui::{
    self, pos2, vec2, Color32, Context, Event, Id, Key, Modifiers, PointerButton, Pos2, RawInput, ScreenshotCallback,
    Stroke, ViewportCommand,
};
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

const FPS: f64 = 30.0;
const GB: f64 = (1u64 << 30) as f64;

#[derive(Clone, Copy)]
pub enum Act {
    /// Leva o cursor até o ponto, chegando no instante marcado.
    To(f32, f32),
    Click,
    Press,
    Release,
    Type(&'static str),
    Erase,
    End,
}

/// Roteiro: instante, em segundos, e ação.
pub type Script = &'static [(f64, Act)];

pub struct Director {
    script: Script,
    next: usize,
    frame: u64,
    cursor: Pos2,
    leg: (f64, Pos2, f64, Pos2),
    pressed_at: f64,
    ended: bool,
    encoder: Arc<Mutex<Option<Child>>>,
}

impl Director {
    /// `None` quando ninguém pediu gravação.
    pub fn new(script: Script) -> Option<Self> {
        std::env::var_os("MARE_RECORD")?;
        let start = pos2(620.0, 640.0);
        Some(Self {
            script,
            next: 0,
            frame: 0,
            cursor: start,
            leg: (0.0, start, 0.0, start),
            pressed_at: f64::NEG_INFINITY,
            ended: false,
            encoder: Arc::default(),
        })
    }

    /// Troca a entrada real pela do roteiro.
    pub fn feed(&mut self, raw: &mut RawInput) {
        let now = self.frame as f64 / FPS;
        self.frame += 1;
        raw.time = Some(now);
        raw.predicted_dt = (1.0 / FPS) as f32;
        raw.events.clear();

        let (from, a, to, b) = self.leg;
        let t = if to > from {
            ((now - from) / (to - from)).clamp(0.0, 1.0) as f32
        } else {
            1.0
        };
        self.cursor = a.lerp(b, t * t * (3.0 - 2.0 * t));
        raw.events.push(Event::PointerMoved(self.cursor));

        while let Some((at, act)) = self.script.get(self.next).copied() {
            if let Act::To(x, y) = act {
                // O movimento começa logo que a ação anterior termina.
                let begin = self.next.checked_sub(1).map_or(0.0, |i| self.script[i].0);
                if now < begin.max(at - 0.75) {
                    break;
                }
                self.leg = (now, self.cursor, at, pos2(x, y));
                self.next += 1;
                continue;
            }
            if now < at {
                break;
            }
            self.next += 1;
            match act {
                Act::To(..) => {}
                Act::Click => {
                    self.button(raw, true);
                    self.pressed_at = now;
                    self.button(raw, false);
                }
                Act::Press => {
                    self.pressed_at = now;
                    self.button(raw, true);
                }
                Act::Release => self.button(raw, false),
                Act::Type(text) => raw.events.push(Event::Text(text.into())),
                Act::Erase => {
                    for pressed in [true, false] {
                        raw.events.push(Event::Key {
                            key: Key::Backspace,
                            physical_key: None,
                            pressed,
                            repeat: false,
                            modifiers: Modifiers::NONE,
                        });
                    }
                }
                Act::End => self.ended = true,
            }
        }
    }

    fn button(&self, raw: &mut RawInput, pressed: bool) {
        raw.events.push(Event::PointerButton {
            pos: self.cursor,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }

    /// Desenha o cursor e grava o quadro.
    pub fn shoot(&self, ctx: &Context) {
        if self.ended {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("cursor")));
        let since = (self.frame as f64 / FPS - self.pressed_at) as f32;
        if (0.0..0.45).contains(&since) {
            let t = anim::ease_out(since / 0.45);
            painter.circle_stroke(
                self.cursor,
                6.0 + 18.0 * t,
                Stroke::new(2.0, theme::alpha(theme::TEXT, 1.0 - t)),
            );
        }
        // Convexo em duas partes, porque o egui só preenche polígonos convexos.
        let at = |x: f32, y: f32| self.cursor + vec2(x, y);
        let head = vec![at(0.0, 0.0), at(12.6, 12.6), at(0.0, 17.8)];
        let outline = Stroke::new(2.4, Color32::from_black_alpha(170));
        painter.add(egui::Shape::closed_line(head.clone(), outline));
        painter.add(egui::Shape::convex_polygon(head, Color32::WHITE, Stroke::NONE));

        let encoder = self.encoder.clone();
        let callback = ScreenshotCallback::new(move |image| {
            let [width, height] = image.resolution();
            let mut encoder = encoder.lock().unwrap();
            let child = encoder.get_or_insert_with(|| encode(width, height));
            child
                .stdin
                .as_mut()
                .unwrap()
                .write_all(image.as_raw())
                .expect("ffmpeg parou");
        });
        ctx.send_viewport_cmd(ViewportCommand::Screenshot(callback));
        ctx.request_repaint();
    }
}

impl Drop for Director {
    fn drop(&mut self) {
        if let Some(mut child) = self.encoder.lock().unwrap().take() {
            drop(child.stdin.take());
            let _ = child.wait();
        }
    }
}

/// Vídeo intermediário sem perdas.
fn encode(width: usize, height: usize) -> Child {
    let size = format!("{width}x{height}");
    let rate = FPS.to_string();
    Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &size,
            "-r",
            &rate,
        ])
        .args(["-i", "-", "-c:v", "libx264rgb", "-preset", "ultrafast", "-qp", "0"])
        .arg(std::env::var_os("MARE_RECORD").unwrap())
        .stdin(Stdio::piped())
        .spawn()
        .expect("ffmpeg precisa estar no PATH")
}

// --- Roteiro e dados do aplicativo --------------------------------------------

const SCRIPT: Script = &[
    (2.6, Act::To(875.0, 360.0)),
    (3.0, Act::Click),
    (4.4, Act::To(760.0, 620.0)),
    (9.6, Act::To(92.0, 141.0)),
    (9.9, Act::Click),
    (12.0, Act::To(900.0, 81.0)),
    (12.2, Act::Click),
    (12.5, Act::Type("e")),
    (12.7, Act::Type("d")),
    (12.9, Act::Type("i")),
    (14.2, Act::Erase),
    (14.3, Act::Erase),
    (14.4, Act::Erase),
    (15.3, Act::To(938.0, 199.0)),
    (15.5, Act::Click),
    (17.2, Act::To(92.0, 187.0)),
    (17.4, Act::Click),
    (18.7, Act::To(993.0, 192.0)),
    (18.9, Act::Click),
    (19.8, Act::To(862.0, 367.0)),
    (20.0, Act::Press),
    (20.8, Act::To(790.0, 367.0)),
    (21.1, Act::Release),
    (22.3, Act::To(92.0, 233.0)),
    (22.5, Act::Click),
    (24.3, Act::To(640.0, 200.0)),
    (26.0, Act::To(92.0, 279.0)),
    (26.2, Act::Click),
    (28.4, Act::To(92.0, 95.0)),
    (28.6, Act::Click),
    (31.0, Act::End),
];

const CLEANING: f64 = 2.3;
const BEFORE: f64 = 13.6;
const AFTER: f64 = 8.9;

pub struct Tour {
    director: Option<Director>,
    history: History,
    clean_at: Option<f64>,
    reported: bool,
}

impl Default for Tour {
    fn default() -> Self {
        Self {
            director: Director::new(SCRIPT),
            history: sample_history(),
            clean_at: None,
            reported: false,
        }
    }
}

impl App {
    pub(super) fn tour_input(&mut self, raw: &mut RawInput) {
        if let Some(director) = &mut self.tour.director {
            director.feed(raw);
        }
    }

    pub(super) fn tour_frame(&mut self, ctx: &Context) {
        if let Some(director) = &self.tour.director {
            director.shoot(ctx);
        }
    }

    /// Durante a gravação nada é limpo de verdade. Devolve se assumiu o pedido.
    pub(super) fn tour_clean(&mut self) -> bool {
        self.tour.clean_at = Some(f64::NAN);
        self.tour.director.is_some()
    }

    pub(super) fn tour_view(&mut self, view: &mut View, now: f64) {
        if self.tour.director.is_none() {
            return;
        }
        self.autostart = false;
        if self.tour.clean_at.is_some_and(f64::is_nan) {
            self.tour.clean_at = Some(now);
        }
        let elapsed = self.tour.clean_at.map(|at| now - at);
        let used = match elapsed {
            Some(t) if t > CLEANING => AFTER + 0.35 * (1.0 - (-(t - CLEANING) / 9.0).exp()),
            _ => BEFORE + 0.05 * (now * 0.8).sin(),
        };
        view.memory = MemorySnapshot {
            total: (16.0 * GB) as u64,
            available: ((16.0 - used) * GB) as u64,
        };
        // Uso variado que termina exatamente no valor mostrado no orbe.
        let busy = |back: f64| {
            let wave = |at: f64| 0.05 * (at * 0.17).sin() + 0.03 * (at * 0.40 + 1.0).sin();
            BEFORE / 16.0 - 0.0008 * back + wave(now - back) - wave(now)
        };
        view.timeline = (0..TIMELINE)
            .map(|i| {
                let back = (TIMELINE - 1 - i) as f64;
                match elapsed {
                    Some(t) if t - back > CLEANING => (used / 16.0) as f32,
                    _ => busy(back) as f32,
                }
            })
            .collect();
        view.apps = Arc::new(sample_apps(elapsed.is_some_and(|t| t > CLEANING), now));
        view.activity = match elapsed {
            Some(t) if t < CLEANING => {
                self.engine.progress.simulate((t / (CLEANING - 0.6)) as f32);
                Activity::Cleaning(CleanMode::Quick)
            }
            _ => Activity::Idle,
        };
        if elapsed.is_some_and(|t| t >= CLEANING) && !self.tour.reported {
            self.tour.reported = true;
            let record = record(0, BEFORE, AFTER, Trigger::Manual, CleanMode::Quick);
            self.tour.history.push(record.clone());
            self.pending = Some(Outcome::Cleaned(record));
        }
        view.history = self.tour.history.clone();
    }
}

fn record(minutes_ago: i64, before: f64, after: f64, trigger: Trigger, mode: CleanMode) -> CleanRecord {
    CleanRecord {
        at: chrono::Utc::now().timestamp() - minutes_ago * 60,
        mode,
        trigger,
        used_before: (before * GB) as u64,
        used_after: (after * GB) as u64,
        cache: 0,
    }
}

fn sample_history() -> History {
    let records = (1..=26)
        .rev()
        .map(|i| {
            let x = f64::from(i);
            let before = 12.4 + 1.6 * (x * 1.7).sin();
            let freed = 2.2 + 1.5 * (x * 2.3).sin() + 0.6 * (x * 0.9).cos();
            let (trigger, mode) = match i % 4 {
                0 => (Trigger::Manual, CleanMode::Deep),
                1 => (Trigger::Usage, CleanMode::Quick),
                2 => (Trigger::Manual, CleanMode::Quick),
                _ => (Trigger::Interval, CleanMode::Quick),
            };
            record(i64::from(i) * 173, before, before - freed, trigger, mode)
        })
        .collect();
    History { records }
}

/// Aplicativos genéricos e programas que vêm com o Windows.
fn sample_apps(cleaned: bool, now: f64) -> Vec<AppGroup> {
    let windows = std::env::var("SystemRoot").unwrap_or_default();
    let samples = [
        ("Navegador", "navegador.exe", "", 24, 3.10),
        ("Editor de vídeo", "editor-video.exe", "", 3, 2.35),
        ("Editor de código", "editor-codigo.exe", "", 14, 1.72),
        ("Bate-papo", "bate-papo.exe", "", 6, 0.94),
        ("Explorador de Arquivos", "explorer.exe", "explorer.exe", 1, 0.41),
        ("Música", "musica.exe", "", 5, 0.38),
        (
            "Gerenciador de Tarefas",
            "taskmgr.exe",
            "System32\\Taskmgr.exe",
            1,
            0.19,
        ),
        ("Conexão Remota", "mstsc.exe", "System32\\mstsc.exe", 1, 0.15),
        ("Prompt de Comando", "cmd.exe", "System32\\cmd.exe", 2, 0.08),
        ("Mapa de Caracteres", "charmap.exe", "System32\\charmap.exe", 1, 0.04),
    ];
    let share = if cleaned { 0.42 } else { 1.0 };
    let mut apps: Vec<_> = samples
        .into_iter()
        .enumerate()
        .map(|(i, (name, exe, path, count, size))| AppGroup {
            exe: exe.into(),
            name: name.into(),
            path: (!path.is_empty()).then(|| format!("{windows}\\{path}")),
            pids: (0..count).collect(),
            bytes: (size * share * (1.0 + 0.02 * (now * 0.5 + i as f64).sin()) * GB) as u64,
        })
        .collect();
    apps.sort_by_key(|app| std::cmp::Reverse(app.bytes));
    apps
}
