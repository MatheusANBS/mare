//! Instalação e desinstalação, só para o usuário atual e sem administrador.

mod files;
mod shell;
mod window;

use files::Places;

const UNINSTALL: &str = "--uninstall";
/// Segunda etapa: já rodando de uma cópia temporária, com o app liberado.
const UNINSTALL_NOW: &str = "--uninstall-now";
const SILENT: &str = "--silent";

#[derive(Clone, Copy)]
struct Options {
    desktop: bool,
    autostart: bool,
    /// Na desinstalação: apagar também configurações e histórico.
    erase_data: bool,
}

/// O aplicativo comprimido dentro do instalador.
#[derive(Clone, Copy)]
pub struct Payload {
    pub compressed: &'static [u8],
    pub size: usize,
}

/// Ponto de entrada do instalador. Devolve o código de saída.
pub fn install(payload: Payload) -> i32 {
    let Some(places) = Places::current() else {
        crate::platform::window::alert("O Windows não informou as pastas do usuário.");
        return 1;
    };
    if std::env::args().any(|arg| arg == SILENT) {
        let options = places.choices();
        return i32::from(files::install(&places, payload, options, &|_| {}).is_err());
    }
    window::run(window::Job::Install(payload), places)
}

/// Trata os argumentos de desinstalação do próprio app, se houver.
pub(crate) fn handle_uninstall(args: &[String]) -> Option<i32> {
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    if has(UNINSTALL_NOW) {
        let places = Places::current()?;
        return Some(if has(SILENT) {
            let options = Options {
                desktop: false,
                autostart: false,
                erase_data: false,
            };
            i32::from(files::uninstall(&places, options, &|_| {}).is_err())
        } else {
            window::run(window::Job::Uninstall, places)
        });
    }
    has(UNINSTALL).then(|| i32::from(!leave_and_uninstall(has(SILENT))))
}

/// Um programa em uso não pode se apagar: continua a partir de uma cópia.
fn leave_and_uninstall(silent: bool) -> bool {
    let copy = files::temporary_uninstaller();
    let started = std::env::current_exe()
        .and_then(|program| std::fs::copy(program, &copy))
        .and_then(|_| {
            let mut command = std::process::Command::new(&copy);
            command.arg(UNINSTALL_NOW).current_dir(std::env::temp_dir());
            if silent {
                command.arg(SILENT);
            }
            command.spawn()
        });
    if started.is_err() && !silent {
        crate::platform::window::alert("Não foi possível iniciar a desinstalação. Tente de novo.");
    }
    started.is_ok()
}
