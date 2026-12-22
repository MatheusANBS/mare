//! Motor do app: mede, limpa e aplica o automático numa thread própria.

use super::cleaner::{self, CleanError, Progress};
use super::config::{CleanMode, Config};
use super::history::{CleanRecord, History, Trigger};
use super::memory::MemorySnapshot;
use super::policy::{self, Situation};
use super::processes::{self, AppGroup, Sampler};
use super::store;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Dois minutos de leituras, uma por segundo.
pub const TIMELINE: usize = 120;
const TICK_OPEN: Duration = Duration::from_secs(1);
const TICK_BACKGROUND: Duration = Duration::from_secs(4);
/// Tempo para o Windows contabilizar a memória devolvida antes de medir.
const SETTLE: Duration = Duration::from_millis(700);

#[derive(Clone, Debug)]
pub enum Outcome {
    Cleaned(CleanRecord),
    AppCleaned { name: String, freed: u64 },
    AppDenied { name: String },
    Failed(CleanError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Idle,
    Cleaning(CleanMode),
}

pub struct State {
    pub memory: MemorySnapshot,
    pub timeline: VecDeque<f32>,
    pub apps: Arc<Vec<AppGroup>>,
    pub activity: Activity,
    /// Último resultado e seu número de ordem, para a interface notar novidades.
    pub outcome: Option<(u64, Outcome)>,
    pub config: Config,
    pub history: History,
    unsaved: bool,
}

enum Command {
    Clean(CleanMode),
    CleanApp(String),
    ConfigChanged { auto_changed: bool },
    ClearHistory,
    Interface(bool),
    Quit,
}

type Listener = Box<dyn Fn() + Send>;

pub struct Engine {
    state: Mutex<State>,
    commands: Sender<Command>,
    listener: Mutex<Option<Listener>>,
    pub progress: Progress,
}

impl Engine {
    /// `armed_for`: há quanto tempo o automático já contava, se este processo
    /// continua o trabalho de outro.
    pub fn start(armed_for: Duration) -> (Arc<Self>, JoinHandle<Instant>) {
        let dir = store::data_dir();
        let (commands, inbox) = mpsc::channel();
        let memory = MemorySnapshot::read().unwrap_or_default();
        let engine = Arc::new(Self {
            state: Mutex::new(State {
                memory,
                timeline: VecDeque::from([memory.ratio()]),
                apps: Arc::default(),
                activity: Activity::Idle,
                outcome: None,
                config: store::load::<Config>(&dir.join("config.json")).sanitized(),
                history: store::load(&dir.join("historico.json")),
                unsaved: false,
            }),
            commands,
            listener: Mutex::new(None),
            progress: Progress::default(),
        });
        let worker = Worker::new(engine.clone(), dir, armed_for);
        let thread = std::thread::Builder::new()
            .name("motor".into())
            .spawn(move || worker.run(&inbox))
            .expect("criar a thread do motor");
        (engine, thread)
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        // Um pânico em outra thread não corrompe estes dados simples.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn send(&self, command: Command) {
        // Só falha durante o encerramento, quando já não importa.
        let _ = self.commands.send(command);
    }

    pub fn clean(&self, mode: CleanMode) {
        let mut state = self.state();
        if state.activity == Activity::Idle {
            // Marca já aqui para a interface reagir no mesmo quadro.
            state.activity = Activity::Cleaning(mode);
            self.progress.reset();
            self.send(Command::Clean(mode));
        }
    }

    pub fn clean_app(&self, exe: &str) {
        self.send(Command::CleanApp(exe.to_owned()));
    }

    pub fn clear_history(&self) {
        self.send(Command::ClearHistory);
    }

    pub fn update_config(&self, change: impl FnOnce(&mut Config)) {
        let mut state = self.state();
        let before = state.config.clone();
        change(&mut state.config);
        if state.config != before {
            state.unsaved = true;
            let auto_changed = state.config.auto != before.auto;
            self.send(Command::ConfigChanged { auto_changed });
        }
    }

    /// Com a janela aberta, mede mais vezes e avisa `listener` a cada mudança.
    pub fn attach(&self, listener: Listener) {
        *self.listener.lock().unwrap_or_else(|e| e.into_inner()) = Some(listener);
        self.send(Command::Interface(true));
    }

    pub fn detach(&self) {
        *self.listener.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.send(Command::Interface(false));
    }

    pub fn quit(&self) {
        self.send(Command::Quit);
    }

    fn notify(&self) {
        if let Some(listener) = &*self.listener.lock().unwrap_or_else(|e| e.into_inner()) {
            listener();
        }
    }
}

struct Worker {
    engine: Arc<Engine>,
    dir: PathBuf,
    sampler: Sampler,
    interface_open: bool,
    ticks: u64,
    last_tick: Instant,
    outcomes: u64,
    armed_at: Instant,
    cleaned_at: Option<Instant>,
    last_was_enough: bool,
}

impl Worker {
    fn new(engine: Arc<Engine>, dir: PathBuf, armed_for: Duration) -> Self {
        let now = Instant::now();
        // A pausa entre limpezas vale mesmo que o app tenha sido reaberto.
        let (cleaned_at, last_was_enough) = {
            let state = engine.state();
            let last = state.history.records.last();
            let cleaned_at = last.and_then(|record| {
                let elapsed = u64::try_from(chrono::Utc::now().timestamp() - record.at).ok()?;
                now.checked_sub(Duration::from_secs(elapsed))
            });
            let limit = state.memory.total as f64 * f64::from(state.config.auto.threshold) / 100.0;
            (cleaned_at, last.is_none_or(|record| (record.used_after as f64) < limit))
        };
        Self {
            engine,
            dir,
            sampler: Sampler::default(),
            interface_open: false,
            ticks: 0,
            last_tick: Instant::now(),
            outcomes: 0,
            armed_at: now.checked_sub(armed_for).unwrap_or(now),
            cleaned_at,
            last_was_enough,
        }
    }

    /// Devolve desde quando o automático conta, para um sucessor continuar.
    fn run(mut self, inbox: &Receiver<Command>) -> Instant {
        let mut next_tick = Instant::now();
        loop {
            let wait = next_tick.saturating_duration_since(Instant::now());
            match inbox.recv_timeout(wait) {
                Ok(Command::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(command) => {
                    if self.handle(command) {
                        next_tick = Instant::now();
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.tick();
                    let period = if self.interface_open {
                        TICK_OPEN
                    } else {
                        TICK_BACKGROUND
                    };
                    next_tick = Instant::now() + period;
                }
            }
        }
        self.save_config();
        self.armed_at
    }

    /// Devolve `true` quando vale medir de novo imediatamente.
    fn handle(&mut self, command: Command) -> bool {
        match command {
            Command::Clean(mode) => self.clean(mode, Trigger::Manual),
            Command::CleanApp(exe) => self.clean_app(&exe),
            Command::ConfigChanged { auto_changed } => {
                if auto_changed {
                    self.armed_at = Instant::now();
                }
                return false;
            }
            Command::ClearHistory => {
                self.engine.state().history = History::default();
                self.save_history();
            }
            Command::Interface(open) => {
                self.interface_open = open;
                self.ticks = 0;
            }
            Command::Quit => unreachable!("tratado em run"),
        }
        true
    }

    fn tick(&mut self) {
        if let Some(memory) = MemorySnapshot::read() {
            let mut state = self.engine.state();
            state.memory = memory;
            // Em segundo plano mede-se menos: repete a leitura para manter a escala
            // de uma por segundo.
            let seconds = self.last_tick.elapsed().as_secs_f32().round() as usize;
            self.last_tick = Instant::now();
            for _ in 0..seconds.clamp(1, TIMELINE) {
                state.timeline.push_back(memory.ratio());
            }
            while state.timeline.len() > TIMELINE {
                state.timeline.pop_front();
            }
        }
        if self.interface_open && self.ticks.is_multiple_of(2) {
            self.refresh_apps();
        }
        self.ticks += 1;
        self.save_config();
        self.run_automation();
        self.engine.notify();
    }

    fn refresh_apps(&mut self) {
        let apps = Arc::new(self.sampler.sample());
        self.engine.state().apps = apps;
    }

    fn run_automation(&mut self) {
        let (auto, used_ratio) = {
            let state = self.engine.state();
            if state.activity != Activity::Idle {
                return;
            }
            (state.config.auto.clone(), state.memory.ratio())
        };
        let situation = Situation {
            used_ratio,
            since_clean: self.cleaned_at.map(|at| at.elapsed()),
            since_armed: self.armed_at.elapsed(),
            last_was_enough: self.last_was_enough,
        };
        if let Some(trigger) = policy::decide(&auto, &situation) {
            // Nunca profunda: um pedido de administrador do nada assustaria.
            self.clean(CleanMode::Quick, trigger);
        }
    }

    fn clean(&mut self, mode: CleanMode, trigger: Trigger) {
        let mut protected = {
            let mut state = self.engine.state();
            state.activity = Activity::Cleaning(mode);
            state.config.protected.clone()
        };
        if trigger != Trigger::Manual {
            // Quem está em uso agora não deve engasgar.
            protected.extend(processes::foreground_exe());
        }
        self.engine.notify();

        let before = MemorySnapshot::read().unwrap_or_default();
        let result = match mode {
            CleanMode::Quick => {
                cleaner::quick(&protected, &self.engine.progress);
                Ok(0)
            }
            CleanMode::Deep => cleaner::deep(&protected, &self.engine.progress),
        };
        let outcome = match result {
            Ok(cache) => {
                std::thread::sleep(SETTLE);
                let after = MemorySnapshot::read().unwrap_or(before);
                let record = CleanRecord {
                    at: chrono::Utc::now().timestamp(),
                    mode,
                    trigger,
                    used_before: before.used(),
                    used_after: after.used(),
                    cache,
                };
                self.cleaned_at = Some(Instant::now());
                let mut state = self.engine.state();
                state.memory = after;
                state.history.push(record.clone());
                self.last_was_enough = after.ratio() * 100.0 < state.config.auto.threshold as f32;
                drop(state);
                self.save_history();
                Outcome::Cleaned(record)
            }
            Err(error) => Outcome::Failed(error),
        };
        self.engine.progress.reset();
        self.engine.state().activity = Activity::Idle;
        self.publish(outcome);
    }

    fn clean_app(&mut self, exe: &str) {
        let measure = |sampler: &mut Sampler| sampler.sample().into_iter().find(|app| app.exe == exe);
        let Some(app) = measure(&mut self.sampler) else {
            return;
        };
        let trimmed = app.pids.iter().filter(|&&pid| cleaner::trim(pid)).count();
        let outcome = if trimmed == 0 {
            Outcome::AppDenied { name: app.name }
        } else {
            let after = measure(&mut self.sampler).map_or(0, |app| app.bytes);
            Outcome::AppCleaned {
                name: app.name,
                freed: app.bytes.saturating_sub(after),
            }
        };
        self.ticks = 0;
        self.publish(outcome);
    }

    fn publish(&mut self, outcome: Outcome) {
        self.outcomes += 1;
        self.engine.state().outcome = Some((self.outcomes, outcome));
        self.engine.notify();
    }

    fn save_config(&self) {
        let config = {
            let mut state = self.engine.state();
            if !std::mem::take(&mut state.unsaved) {
                return;
            }
            state.config.clone()
        };
        if store::save(&self.dir.join("config.json"), &config).is_err() {
            // Tenta de novo na próxima medição.
            self.engine.state().unsaved = true;
        }
    }

    fn save_history(&self) {
        let history = self.engine.state().history.clone();
        // Perder uma linha do histórico não justifica interromper o usuário.
        let _ = store::save(&self.dir.join("historico.json"), &history);
    }
}
