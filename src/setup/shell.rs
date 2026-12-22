//! Pastas conhecidas, atalhos e registro do Windows.

use crate::core::wide;
use std::path::{Path, PathBuf};
use windows::core::{Interface, Result, GUID, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{IShellLinkW, SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{RegDeleteTreeW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, REG_SZ};

pub fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: o texto devolvido é copiado e liberado com a função indicada.
    unsafe {
        let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let path = raw.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(raw.as_ptr() as *const _));
        path
    }
}

/// Cria ou substitui o atalho `link` para `program`.
pub fn create_shortcut(link: &Path, program: &Path) -> Result<()> {
    let text = |path: &Path| wide(&path.to_string_lossy());
    let (target, file) = (text(program), text(link));
    let folder = program.parent().map(text).unwrap_or_default();
    let note = wide("Limpador de memória");
    // SAFETY: COM é iniciado e encerrado aqui; os textos vivem até o fim.
    unsafe {
        let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let create = || -> Result<()> {
            let shortcut: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            shortcut.SetPath(PCWSTR(target.as_ptr()))?;
            shortcut.SetWorkingDirectory(PCWSTR(folder.as_ptr()))?;
            shortcut.SetDescription(PCWSTR(note.as_ptr()))?;
            shortcut.SetIconLocation(PCWSTR(target.as_ptr()), 0)?;
            shortcut.cast::<IPersistFile>()?.Save(PCWSTR(file.as_ptr()), true)
        };
        let result = create();
        if started {
            CoUninitialize();
        }
        result
    }
}

pub fn write_text(key: &str, name: &str, value: &str) -> bool {
    let value = wide(value);
    write(key, name, REG_SZ, value.as_ptr().cast(), value.len() * 2)
}

pub fn write_number(key: &str, name: &str, value: u32) -> bool {
    write(key, name, REG_DWORD, (&raw const value).cast(), 4)
}

fn write(key: &str, name: &str, kind: u32, data: *const std::ffi::c_void, size: usize) -> bool {
    let (key, name) = (wide(key), wide(name));
    // SAFETY: quem chama garante `size` bytes válidos em `data`.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), kind, data, size as u32) == ERROR_SUCCESS }
}

#[cfg(test)]
pub fn key_exists(key: &str) -> bool {
    use std::ptr::null_mut;
    use windows_sys::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_SZ};
    let (key, name) = (wide(key), wide("DisplayName"));
    // SAFETY: textos terminados em zero; saídas opcionais omitidas.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            null_mut(),
        ) == ERROR_SUCCESS
    }
}

pub fn delete_key(key: &str) {
    // SAFETY: texto terminado em zero. Chave ausente não é problema.
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(key).as_ptr()) };
}
