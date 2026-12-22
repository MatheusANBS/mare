//! Uma única cópia do app por usuário. Abrir de novo traz a janela existente.

use crate::core::{store, wide};
use std::time::Duration;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows_sys::Win32::System::Threading::{
    CreateEventW, OpenEventW, SetEvent, WaitForMultipleObjects, EVENT_MODIFY_STATE, INFINITE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};

pub enum Request {
    Open,
    Quit,
}

pub struct Instance {
    event: HANDLE,
    quit: HANDLE,
}

// SAFETY: um handle de evento pode ser usado por qualquer thread.
unsafe impl Send for Instance {}

impl Instance {
    /// Espera a cópia anterior sair e assume o lugar dela.
    pub fn succeed() -> Option<Self> {
        for _ in 0..100 {
            if let Some(instance) = Self::claim(false) {
                return Some(instance);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        None
    }

    /// `None` se outra cópia já está aberta; ela é avisada para se mostrar.
    pub fn acquire() -> Option<Self> {
        Self::claim(true)
    }

    fn claim(call_existing: bool) -> Option<Self> {
        // SAFETY: o evento vive enquanto o processo viver.
        unsafe {
            let event = CreateEventW(std::ptr::null(), 0, 0, event_name("").as_ptr());
            if !event.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
                if call_existing {
                    AllowSetForegroundWindow(ASFW_ANY);
                    SetEvent(event);
                }
                CloseHandle(event);
                return None;
            }
            let quit = CreateEventW(std::ptr::null(), 0, 0, event_name("|sair").as_ptr());
            Some(Self { event, quit })
        }
    }

    /// Repassa os pedidos de outras cópias e do instalador.
    pub fn listen(self, handle: impl Fn(Request) + Send + 'static) {
        if self.event.is_null() || self.quit.is_null() {
            return;
        }
        std::thread::spawn(move || {
            let instance = self;
            let events = [instance.event, instance.quit];
            loop {
                // SAFETY: os handles pertencem a `instance`, viva durante o laço.
                match unsafe { WaitForMultipleObjects(2, events.as_ptr(), 0, INFINITE) } {
                    0 => handle(Request::Open),
                    1 => handle(Request::Quit),
                    _ => return,
                }
            }
        });
    }
}

/// Nomes de evento não aceitam barras. Outra pasta de dados é outra instância.
fn event_name(suffix: &str) -> Vec<u16> {
    let folder = store::data_dir()
        .to_string_lossy()
        .to_lowercase()
        .replace(['\\', '/'], "|");
    wide(&format!("Local\\Mare.{folder}{suffix}"))
}

/// Pede que o app aberto saia e espera. Devolve se ele não está mais rodando.
pub fn close_running() -> bool {
    for _ in 0..200 {
        // SAFETY: handles conferidos e fechados aqui mesmo.
        unsafe {
            let running = OpenEventW(EVENT_MODIFY_STATE, 0, event_name("").as_ptr());
            if running.is_null() {
                return true;
            }
            CloseHandle(running);
            let quit = OpenEventW(EVENT_MODIFY_STATE, 0, event_name("|sair").as_ptr());
            if !quit.is_null() {
                SetEvent(quit);
                CloseHandle(quit);
            }
        }
        std::thread::sleep(Duration::from_millis(75));
    }
    false
}
