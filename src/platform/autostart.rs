//! Início com o Windows, pela chave Run do usuário (sem administrador).

use crate::core::wide;
use std::path::Path;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};

const KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
pub const NAME: &str = "Mare";
pub const TRAY_FLAG: &str = "--tray";

pub fn is_enabled() -> bool {
    exists(NAME)
}

pub fn exists(name: &str) -> bool {
    // SAFETY: textos terminados em zero; saída opcional omitida.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(KEY).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        ) == ERROR_SUCCESS
    }
}

/// Devolve se a mudança foi aceita pelo Windows.
pub fn set(enabled: bool) -> bool {
    if enabled {
        std::env::current_exe().is_ok_and(|program| register(NAME, &program))
    } else {
        unregister(NAME)
    }
}

pub fn unregister(name: &str) -> bool {
    // SAFETY: textos terminados em zero.
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(KEY).as_ptr(), wide(name).as_ptr()) == ERROR_SUCCESS }
}

pub fn register(name: &str, program: &Path) -> bool {
    let (key, name) = (wide(KEY), wide(name));
    let command = wide(&format!("\"{}\" {TRAY_FLAG}", program.display()));
    // SAFETY: o tamanho informado é o do próprio texto, em bytes.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            REG_SZ,
            command.as_ptr().cast(),
            (command.len() * 2) as u32,
        ) == ERROR_SUCCESS
    }
}
