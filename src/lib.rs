//! Maré: limpador de memória para Windows.
//!
//! Biblioteca comum ao aplicativo e ao instalador.

mod core;
mod platform;
pub mod setup;
mod ui;

use crate::core::{cleaner, engine::Engine};
use platform::{
    autostart,
    instance::{Instance, Request},
    tray::Tray,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Assume o lugar da cópia anterior; o valor são os segundos já contados.
const SUCCEED_FLAG: &str = "--succeed=";

/// Pedidos de abrir e sair, vindos da bandeja ou de outra cópia do app.
pub(crate) struct Signals {
    wake: Mutex<Sender<()>>,
    window: Mutex<Option<eframe::egui::Context>>,
    quitting: AtomicBool,
}

impl Signals {
    /// Mostra a janela: traz a atual para a frente ou cria uma.
    pub fn open(&self) {
        use eframe::egui::ViewportCommand;
        if let Some(ctx) = &*self.window.lock().unwrap() {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.request_repaint();
        } else {
            let _ = self.wake.lock().unwrap().send(());
        }
    }

    pub fn quit(&self) {
        self.quitting.store(true, Ordering::Relaxed);
        if let Some(ctx) = &*self.window.lock().unwrap() {
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
            ctx.request_repaint();
        }
        let _ = self.wake.lock().unwrap().send(());
    }

    pub fn set_window(&self, ctx: Option<eframe::egui::Context>) {
        *self.window.lock().unwrap() = ctx;
    }
}

/// O aplicativo, do início ao fim.
pub fn run() {
    let mut args = std::env::args().skip(1).peekable();
    if args.peek().is_some_and(|arg| arg == cleaner::HELPER_FLAG) {
        std::process::exit(cleaner::helper_main(args.skip(1)));
    }
    let args: Vec<String> = args.collect();
    if let Some(code) = setup::handle_uninstall(&args) {
        std::process::exit(code);
    }
    let start_hidden = args.iter().any(|arg| arg == autostart::TRAY_FLAG);
    let succeeding = args
        .iter()
        .find_map(|arg| arg.strip_prefix(SUCCEED_FLAG)?.parse().ok())
        .map(Duration::from_secs);

    let instance = if succeeding.is_some() {
        Instance::succeed()
    } else {
        Instance::acquire()
    };
    let Some(instance) = instance else {
        return;
    };
    let (wake, requests) = mpsc::channel();
    let signals = Arc::new(Signals {
        wake: Mutex::new(wake),
        window: Mutex::new(None),
        quitting: AtomicBool::new(false),
    });
    let (engine, worker) = Engine::start(succeeding.unwrap_or_default());
    let tray = Tray::start(engine.clone(), signals.clone());
    instance.listen({
        let signals = signals.clone();
        move |request| match request {
            Request::Open => signals.open(),
            Request::Quit => signals.quit(),
        }
    });

    if start_hidden {
        // Só falha se todos os remetentes sumirem, e `signals` guarda um.
        let _ = requests.recv();
    }
    let quitting = || signals.quitting.load(Ordering::Relaxed);
    let opened = !quitting() && ui::run(&engine, &signals);
    signals.set_window(None);
    engine.detach();
    let stay = opened && !quitting() && engine.state().config.close_to_tray;
    while requests.try_recv().is_ok() {}

    engine.quit();
    let armed_at = worker.join();
    tray.stop();
    if stay && !quitting() {
        // Pediram para abrir enquanto encerrávamos? O sucessor já abre a janela.
        let reopen = requests.try_recv().is_ok();
        succeed(armed_at.map_or(0, |at| at.elapsed().as_secs()), reopen);
    }
}

/// Continua na bandeja num processo novo. O driver de vídeo não devolve a
/// memória da janela enquanto o processo vive; assim o app volta a poucos MB.
fn succeed(armed_secs: u64, show: bool) {
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let mut command = std::process::Command::new(program);
    command.arg(format!("{SUCCEED_FLAG}{armed_secs}"));
    if !show {
        command.arg(autostart::TRAY_FLAG);
    }
    if command.spawn().is_err() {
        platform::window::alert("O Maré não conseguiu continuar na bandeja. Abra o app novamente.");
    }
}
