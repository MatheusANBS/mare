//! Ajustes da janela que o egui não cobre.

use crate::core::wide;
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowThreadProcessId, SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
};

/// Cantos arredondados e borda discreta no Windows 11. Sem efeito no 10.
pub fn polish(title: &str, border: [u8; 3]) {
    let corner = DWMWCP_ROUND;
    let border = u32::from_le_bytes([border[0], border[1], border[2], 0]);
    // SAFETY: só mexemos em janela deste processo; os ponteiros são locais.
    unsafe {
        let window = FindWindowW(std::ptr::null(), wide(title).as_ptr());
        let mut owner = 0;
        GetWindowThreadProcessId(window, &mut owner);
        if window.is_null() || owner != GetCurrentProcessId() {
            return;
        }
        let set = |attribute: i32, value: *const std::ffi::c_void| {
            DwmSetWindowAttribute(window, attribute as u32, value, 4);
        };
        set(DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const corner).cast());
        set(DWMWA_BORDER_COLOR, (&raw const border).cast());
    }
}

/// O usuário desligou os efeitos de animação no Windows?
pub fn system_reduces_motion() -> bool {
    let mut enabled = 1i32;
    // SAFETY: a opção escreve um BOOL no ponteiro recebido.
    unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0);
    }
    enabled == 0
}

/// Aviso nativo, para quando a própria interface não pôde abrir.
pub fn alert(message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
    let (text, title) = (wide(message), wide("Maré"));
    // SAFETY: textos terminados em zero, vivos durante a chamada.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_ICONERROR) };
}
