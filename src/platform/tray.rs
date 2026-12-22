//! Ícone na bandeja, numa thread própria para funcionar com a janela fechada.

use super::app_icon;
use crate::core::engine::{Activity, Engine};
use crate::core::format;
use crate::Signals;
use std::sync::mpsc;
use std::sync::Arc;
use std::thread::JoinHandle;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PostThreadMessageW, SetTimer, TranslateMessage, MSG, WM_QUIT, WM_TIMER,
};

const REFRESH_MS: u32 = 2000;

pub struct Tray {
    thread_id: u32,
    thread: JoinHandle<()>,
}

impl Tray {
    pub fn start(engine: Arc<Engine>, signals: Arc<Signals>) -> Self {
        let (sender, receiver) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            // SAFETY: função sem parâmetros.
            let _ = sender.send(unsafe { GetCurrentThreadId() });
            run(engine, signals);
        });
        let thread_id = receiver.recv().unwrap_or(0);
        Self { thread_id, thread }
    }

    /// Remove o ícone e espera a thread terminar.
    pub fn stop(self) {
        // SAFETY: mensagem sem ponteiros para uma thread nossa.
        if unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) } != 0 {
            let _ = self.thread.join();
        }
    }
}

fn run(engine: Arc<Engine>, signals: Arc<Signals>) {
    let open = MenuItem::with_id("open", "Abrir o Maré", true, None);
    let clean = MenuItem::with_id("clean", "Limpar agora", true, None);
    let auto = CheckMenuItem::with_id("auto", "Limpeza automática", true, false, None);
    let quit = MenuItem::with_id("quit", "Sair", true, None);
    let menu = Menu::new();
    let _ = menu.append_items(&[&open, &clean, &auto, &PredefinedMenuItem::separator(), &quit]);

    {
        let (engine, signals) = (engine.clone(), signals.clone());
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| match event.id().as_ref() {
            "open" => signals.open(),
            "clean" => engine.clean(Default::default()),
            "auto" => engine.update_config(|c| c.auto.enabled = !c.auto.enabled),
            "quit" => signals.quit(),
            _ => {}
        })));
    }
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            signals.open();
        }
    }));

    let Ok(tray) = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
    else {
        return;
    };

    let mut shown = None;
    refresh(&engine, &tray, &auto, &mut shown);
    // SAFETY: laço de mensagens padrão; `message` é preenchida por GetMessageW.
    unsafe {
        SetTimer(std::ptr::null_mut(), 0, REFRESH_MS, None);
        let mut message = MSG::default();
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
            if message.message == WM_TIMER && message.hwnd.is_null() {
                refresh(&engine, &tray, &auto, &mut shown);
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

/// Redesenha só quando algo visível mudou.
fn refresh(engine: &Engine, tray: &TrayIcon, auto: &CheckMenuItem, shown: &mut Option<(u32, bool, bool)>) {
    let (ratio, cleaning, enabled) = {
        let state = engine.state();
        let cleaning = state.activity != Activity::Idle;
        (state.memory.ratio(), cleaning, state.config.auto.enabled)
    };
    let now = ((ratio * 100.0).round() as u32, cleaning, enabled);
    if *shown == Some(now) {
        return;
    }
    *shown = Some(now);
    if let Ok(icon) = Icon::from_rgba(app_icon::render(32, ratio, app_icon::tide_rgb(ratio)), 32, 32) {
        let _ = tray.set_icon(Some(icon));
    }
    let status = if cleaning {
        "limpando…".into()
    } else {
        format!("{} em uso", format::percent(ratio))
    };
    let _ = tray.set_tooltip(Some(format!("Maré: {status}")));
    auto.set_checked(enabled);
}
