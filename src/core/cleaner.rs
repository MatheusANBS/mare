//! Limpeza da memória: rápida, por aplicativo e profunda (com elevação).

use super::processes::{self, OwnedHandle, ProcessId};
use super::wide;
use std::collections::BTreeSet;
use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::sync::atomic::{AtomicU32, Ordering};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_CANCELLED, ERROR_SUCCESS, HANDLE, LUID};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES,
    TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::System::ProcessStatus::EmptyWorkingSet;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, OpenProcessToken, WaitForSingleObject, INFINITE,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
};
use windows_sys::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};

pub const HELPER_FLAG: &str = "--deep-helper";

/// A lista de memória comprimida não é um programa: limpá-la só gera disco.
const ALWAYS_SKIPPED: [&str; 3] = ["memory compression", "registry", "secure system"];

/// Andamento lido pela interface enquanto a limpeza roda.
#[derive(Default)]
pub struct Progress {
    done: AtomicU32,
    total: AtomicU32,
}

impl Progress {
    fn begin(&self, total: usize) {
        self.done.store(0, Ordering::Relaxed);
        self.total.store(total as u32, Ordering::Relaxed);
    }

    fn step(&self) {
        self.done.fetch_add(1, Ordering::Relaxed);
    }

    #[cfg(feature = "tour")]
    pub fn simulate(&self, ratio: f32) {
        self.total.store(1000, Ordering::Relaxed);
        self.done
            .store((ratio.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
    }

    pub fn reset(&self) {
        self.begin(0);
    }

    /// De 0 a 1, ou `None` quando o andamento não é conhecido.
    pub fn ratio(&self) -> Option<f32> {
        let total = self.total.load(Ordering::Relaxed);
        (total > 0).then(|| self.done.load(Ordering::Relaxed) as f32 / total as f32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanError {
    /// O usuário recusou a permissão de administrador.
    Declined,
    /// A limpeza profunda não pôde ser concluída.
    Failed,
}

/// Devolve ao Windows a memória ociosa do processo. Não encerra nada.
pub fn trim(pid: u32) -> bool {
    processes::open(pid, PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION)
        // SAFETY: handle válido, aberto com os acessos que a função exige.
        .is_some_and(|process| unsafe { EmptyWorkingSet(process.0) } != 0)
}

fn eligible(process: &ProcessId, protected: &BTreeSet<String>) -> bool {
    !protected.contains(&process.exe) && !ALWAYS_SKIPPED.contains(&process.exe.as_str())
}

/// Limpa todos os processos acessíveis. Devolve quantos foram limpos.
pub fn quick(protected: &BTreeSet<String>, progress: &Progress) -> usize {
    let targets: Vec<_> = processes::list()
        .into_iter()
        .filter(|process| eligible(process, protected))
        .collect();
    progress.begin(targets.len());
    targets
        .iter()
        .filter(|process| {
            let trimmed = trim(process.pid);
            progress.step();
            trimmed
        })
        .count()
}

pub fn is_elevated() -> bool {
    // SAFETY: função sem parâmetros.
    unsafe { IsUserAnAdmin() != 0 }
}

/// Limpeza profunda. Devolve os bytes de cache esvaziados.
pub fn deep(protected: &BTreeSet<String>, progress: &Progress) -> Result<u64, CleanError> {
    if is_elevated() {
        quick(protected, progress);
        return purge_cache().ok_or(CleanError::Failed);
    }
    run_elevated_helper(protected)
}

// --- Auxiliar elevado -------------------------------------------------------
//
// O auxiliar é este mesmo executável, iniciado como administrador. Ele responde
// só pelo código de saída, então não precisa gravar arquivos com privilégio.

const SUCCESS_TAG: u32 = 0x1;
const HELPER_FAILED: u32 = 0xF;

fn encode_exit(cache_bytes: Option<u64>) -> u32 {
    match cache_bytes {
        Some(bytes) => (SUCCESS_TAG << 28) | ((bytes >> 20).min(0x0FFF_FFFF) as u32),
        None => HELPER_FAILED,
    }
}

fn decode_exit(code: u32) -> Result<u64, CleanError> {
    if code >> 28 == SUCCESS_TAG {
        Ok(u64::from(code & 0x0FFF_FFFF) << 20)
    } else {
        Err(CleanError::Failed)
    }
}

/// Ponto de entrada do auxiliar. `args` são os executáveis protegidos.
pub fn helper_main(args: impl Iterator<Item = String>) -> i32 {
    let protected = args.map(|exe| exe.to_lowercase()).collect();
    quick(&protected, &Progress::default());
    encode_exit(purge_cache()) as i32
}

/// Nomes de arquivo não podem conter aspas; qualquer outro caso é descartado.
fn helper_parameters(protected: &BTreeSet<String>) -> String {
    protected
        .iter()
        .filter(|exe| !exe.contains('"') && !exe.ends_with('\\'))
        .fold(HELPER_FLAG.to_owned(), |line, exe| format!("{line} \"{exe}\""))
}

fn run_elevated_helper(protected: &BTreeSet<String>) -> Result<u64, CleanError> {
    let program: Vec<u16> = std::env::current_exe()
        .map_err(|_| CleanError::Failed)?
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let verb = wide("runas");
    let parameters = wide(&helper_parameters(protected));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: verb.as_ptr(),
        lpFile: program.as_ptr(),
        lpParameters: parameters.as_ptr(),
        ..Default::default()
    };
    // SAFETY: os textos vivem até o fim da função e o handle recebido é fechado.
    unsafe {
        if ShellExecuteExW(&mut info) == 0 {
            return Err(match GetLastError() {
                ERROR_CANCELLED => CleanError::Declined,
                _ => CleanError::Failed,
            });
        }
        if info.hProcess.is_null() {
            return Err(CleanError::Failed);
        }
        let process = OwnedHandle(info.hProcess);
        WaitForSingleObject(process.0, INFINITE);
        let mut code = 0;
        if GetExitCodeProcess(process.0, &mut code) == 0 {
            return Err(CleanError::Failed);
        }
        decode_exit(code)
    }
}

// --- Cache em espera --------------------------------------------------------

const SYSTEM_MEMORY_LIST_INFORMATION: i32 = 80;
const FLUSH_MODIFIED_LIST: i32 = 3;
const PURGE_STANDBY_LIST: i32 = 4;

#[repr(C)]
#[derive(Default)]
struct MemoryListInformation {
    zero: usize,
    free: usize,
    modified: usize,
    modified_no_write: usize,
    bad: usize,
    standby_by_priority: [usize; 8],
    repurposed_by_priority: [usize; 8],
    modified_page_file: usize,
}

#[link(name = "ntdll")]
extern "system" {
    fn NtQuerySystemInformation(class: i32, info: *mut c_void, size: u32, returned: *mut u32) -> i32;
    fn NtSetSystemInformation(class: i32, info: *mut c_void, size: u32) -> i32;
}

fn standby_bytes() -> Option<u64> {
    let mut info = MemoryListInformation::default();
    let size = size_of::<MemoryListInformation>() as u32;
    // SAFETY: ponteiro e tamanho correspondem à mesma estrutura.
    let status = unsafe {
        NtQuerySystemInformation(
            SYSTEM_MEMORY_LIST_INFORMATION,
            (&raw mut info).cast(),
            size,
            std::ptr::null_mut(),
        )
    };
    (status >= 0).then(|| info.standby_by_priority.iter().sum::<usize>() as u64 * 4096)
}

fn memory_list_command(mut command: i32) -> bool {
    // SAFETY: a classe 80 recebe um inteiro de 32 bits com o comando.
    unsafe {
        NtSetSystemInformation(
            SYSTEM_MEMORY_LIST_INFORMATION,
            (&raw mut command).cast(),
            size_of::<i32>() as u32,
        ) >= 0
    }
}

fn enable_privilege(name: &str) -> bool {
    // SAFETY: estruturas locais válidas; o token é fechado ao sair.
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        let access = TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY;
        if OpenProcessToken(GetCurrentProcess(), access, &mut token) == 0 {
            return false;
        }
        let token = OwnedHandle(token);
        let mut luid = LUID::default();
        if LookupPrivilegeValueW(std::ptr::null(), wide(name).as_ptr(), &mut luid) == 0 {
            return false;
        }
        let privileges = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        // Pode "dar certo" sem conceder nada; só GetLastError diz a verdade.
        AdjustTokenPrivileges(token.0, 0, &privileges, 0, std::ptr::null_mut(), std::ptr::null_mut()) != 0
            && GetLastError() == ERROR_SUCCESS
    }
}

/// Grava páginas modificadas e esvazia o cache em espera. Exige administrador.
fn purge_cache() -> Option<u64> {
    if !enable_privilege("SeProfileSingleProcessPrivilege") {
        return None;
    }
    // Falhar aqui não impede a etapa seguinte: só haveria menos a esvaziar.
    memory_list_command(FLUSH_MODIFIED_LIST);
    let before = standby_bytes()?;
    if !memory_list_command(PURGE_STANDBY_LIST) {
        return None;
    }
    Some(before.saturating_sub(standby_bytes()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_code_round_trip() {
        let bytes = 3_500u64 << 20;
        assert_eq!(decode_exit(encode_exit(Some(bytes))), Ok(bytes));
        assert_eq!(decode_exit(encode_exit(Some(0))), Ok(0));
        assert_eq!(decode_exit(encode_exit(None)), Err(CleanError::Failed));
    }

    #[test]
    fn crashes_and_plain_exits_are_failures() {
        for code in [0, 1, 0xC000_0005, u32::MAX] {
            assert_eq!(decode_exit(code), Err(CleanError::Failed));
        }
    }

    #[test]
    fn protected_and_system_entries_are_skipped() {
        let protected = BTreeSet::from(["chrome.exe".to_owned()]);
        let process = |exe: &str| ProcessId {
            pid: 10,
            exe: exe.into(),
        };
        assert!(!eligible(&process("chrome.exe"), &protected));
        assert!(!eligible(&process("memory compression"), &protected));
        assert!(eligible(&process("notepad.exe"), &protected));
    }

    #[test]
    fn helper_parameters_are_quoted() {
        let protected = BTreeSet::from(["a b.exe".to_owned(), "x\" --y".to_owned()]);
        assert_eq!(helper_parameters(&protected), "--deep-helper \"a b.exe\"");
    }

    /// Limpa um processo filho de verdade e confere que ele encolheu e segue vivo.
    #[test]
    fn trims_a_real_process_without_killing_it() {
        use std::process::{Command, Stdio};
        let mut child = Command::new("cmd")
            .args(["/C", "pause"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let size = || {
            let handle = processes::open(child.id(), PROCESS_QUERY_LIMITED_INFORMATION).unwrap();
            processes::working_set(&handle).unwrap()
        };
        let before = size();
        let trimmed = trim(child.id());
        let after = size();
        let alive = child.try_wait().unwrap().is_none();
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(trimmed && alive);
        assert!(after < before, "antes {before}, depois {after}");
    }
}
