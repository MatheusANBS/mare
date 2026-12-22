//! Processos em execução, agrupados por aplicativo.

use super::{from_wide, wide};
use std::collections::HashMap;
use std::ffi::c_void;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

/// Fecha o handle ao sair de escopo.
pub struct OwnedHandle(pub HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: só é construído com handles válidos dos quais somos donos.
        unsafe { CloseHandle(self.0) };
    }
}

pub fn open(pid: u32, access: u32) -> Option<OwnedHandle> {
    // SAFETY: chamada sem ponteiros; falha devolve nulo.
    let handle = unsafe { OpenProcess(access, 0, pid) };
    (!handle.is_null()).then(|| OwnedHandle(handle))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessId {
    pub pid: u32,
    /// Nome do executável em minúsculas.
    pub exe: String,
}

/// Todos os processos, sem os pseudoprocessos do sistema.
pub fn list() -> Vec<ProcessId> {
    let mut found = Vec::with_capacity(400);
    // SAFETY: `entry.dwSize` é preenchido como a API exige e o handle é fechado no fim.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return found;
        }
        let snapshot = OwnedHandle(snapshot);
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot.0, &mut entry) != 0;
        while more {
            if entry.th32ProcessID > 4 {
                found.push(ProcessId {
                    pid: entry.th32ProcessID,
                    exe: from_wide(&entry.szExeFile).to_lowercase(),
                });
            }
            more = Process32NextW(snapshot.0, &mut entry) != 0;
        }
    }
    found
}

pub fn working_set(process: &OwnedHandle) -> Option<u64> {
    let mut counters = PROCESS_MEMORY_COUNTERS::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    // SAFETY: ponteiro e tamanho correspondem à mesma estrutura.
    let ok = unsafe { GetProcessMemoryInfo(process.0, &mut counters, size) } != 0;
    ok.then_some(counters.WorkingSetSize as u64)
}

fn image_path(process: &OwnedHandle) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: `length` informa a capacidade real do buffer.
    let ok = unsafe { QueryFullProcessImageNameW(process.0, 0, buffer.as_mut_ptr(), &mut length) };
    (ok != 0).then(|| String::from_utf16_lossy(&buffer[..length as usize]))
}

/// Executável da janela em primeiro plano.
pub fn foreground_exe() -> Option<String> {
    let mut pid = 0;
    // SAFETY: a janela pode ser nula; nesse caso `pid` continua zero.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
    let path = image_path(&open(pid, PROCESS_QUERY_LIMITED_INFORMATION)?)?;
    Some(path.rsplit('\\').next()?.to_lowercase())
}

/// Nome amigável gravado no executável ("Google Chrome").
fn description(path: &str) -> Option<String> {
    let path = wide(path);
    // SAFETY: os ponteiros devolvidos por VerQueryValueW apontam para `data`,
    // que vive até o fim do bloco, e os tamanhos são conferidos antes do uso.
    unsafe {
        let size = GetFileVersionInfoSizeW(path.as_ptr(), std::ptr::null_mut());
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(path.as_ptr(), 0, size, data.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let query = |key: &str| -> Option<(*const u16, usize)> {
            let mut value: *mut c_void = std::ptr::null_mut();
            let mut length = 0u32;
            let ok = VerQueryValueW(data.as_ptr().cast(), wide(key).as_ptr(), &mut value, &mut length);
            (ok != 0 && !value.is_null() && length > 0).then_some((value as *const u16, length as usize))
        };
        let (translation, bytes) = query("\\VarFileInfo\\Translation")?;
        if bytes < 4 {
            return None;
        }
        let (language, codepage) = (translation.read_unaligned(), translation.add(1).read_unaligned());
        let (text, length) = query(&format!(
            "\\StringFileInfo\\{language:04x}{codepage:04x}\\FileDescription"
        ))?;
        let text = from_wide(std::slice::from_raw_parts(text, length));
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    }
}

#[derive(Clone, Debug)]
pub struct AppGroup {
    /// Executável em minúsculas; identifica o grupo.
    pub exe: String,
    pub name: String,
    pub path: Option<String>,
    pub pids: Vec<u32>,
    pub bytes: u64,
}

/// Lista aplicativos e guarda os nomes amigáveis já lidos do disco.
#[derive(Default)]
pub struct Sampler {
    names: HashMap<String, String>,
}

impl Sampler {
    /// Aplicativos por consumo, do maior para o menor.
    pub fn sample(&mut self) -> Vec<AppGroup> {
        let mut groups: HashMap<String, AppGroup> = HashMap::new();
        for ProcessId { pid, exe } in list() {
            let Some(process) = open(pid, PROCESS_QUERY_LIMITED_INFORMATION) else {
                continue;
            };
            let Some(bytes) = working_set(&process) else {
                continue;
            };
            let group = groups.entry(exe.clone()).or_insert_with(|| {
                let path = image_path(&process);
                AppGroup {
                    name: self.friendly_name(&exe, path.as_deref()),
                    exe,
                    path,
                    pids: Vec::new(),
                    bytes: 0,
                }
            });
            group.pids.push(pid);
            group.bytes += bytes;
        }
        let mut groups: Vec<_> = groups.into_values().collect();
        groups.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.exe.cmp(&b.exe)));
        groups
    }

    fn friendly_name(&mut self, exe: &str, path: Option<&str>) -> String {
        let fallback = || exe.strip_suffix(".exe").unwrap_or(exe).to_owned();
        let Some(path) = path else {
            return fallback();
        };
        self.names
            .entry(path.to_owned())
            .or_insert_with(|| description(path).unwrap_or_else(fallback))
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_this_very_process() {
        let me = std::process::id();
        assert!(list().iter().any(|p| p.pid == me));
        let groups = Sampler::default().sample();
        let mine = groups.iter().find(|g| g.pids.contains(&me)).unwrap();
        assert!(mine.bytes > 0);
        assert!(mine.path.is_some());
        assert!(groups.windows(2).all(|w| w[0].bytes >= w[1].bytes));
    }

    #[test]
    fn reads_the_friendly_name_of_a_windows_program() {
        let root = std::env::var("SystemRoot").unwrap();
        assert!(description(&format!("{root}\\explorer.exe")).is_some());
        assert!(description("C:\\nao\\existe.exe").is_none());
    }
}
