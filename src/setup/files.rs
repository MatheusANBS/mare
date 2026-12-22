//! O que a instalação cria e o que a desinstalação remove.

use super::{shell, Options, Payload, SILENT, UNINSTALL};
use crate::core::store;
use crate::platform::{autostart, instance};
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io};
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_UserProgramFiles};

const PROGRAM: &str = "mare.exe";
const LINK: &str = "Maré.lnk";

#[derive(Clone)]
pub struct Places {
    pub folder: PathBuf,
    start_menu: PathBuf,
    desktop: PathBuf,
    data: PathBuf,
    /// Chave em "Aplicativos instalados".
    registry: String,
    autostart: String,
}

impl Places {
    pub fn current() -> Option<Self> {
        // Ensaio visual: nada sai da pasta indicada.
        #[cfg(feature = "tour")]
        if let Some(root) = std::env::var_os("MARE_SETUP_SANDBOX") {
            return Some(Self::sandbox(Path::new(&root)));
        }
        Some(Self {
            folder: shell::known_folder(&FOLDERID_UserProgramFiles)?.join("Mare"),
            start_menu: shell::known_folder(&FOLDERID_Programs)?.join(LINK),
            desktop: shell::known_folder(&FOLDERID_Desktop)?.join(LINK),
            data: store::data_dir(),
            registry: "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Mare".into(),
            autostart: autostart::NAME.into(),
        })
    }

    #[cfg(any(test, feature = "tour"))]
    fn sandbox(root: &Path) -> Self {
        let name = format!("Mare-Ensaio-{}", root.file_name().unwrap_or_default().display());
        Self {
            folder: root.join("Programs\\Mare"),
            start_menu: root.join("Menu\\Maré.lnk"),
            desktop: root.join("Desktop\\Maré.lnk"),
            data: root.join("Dados"),
            registry: format!("Software\\{name}"),
            autostart: name,
        }
    }

    pub fn program(&self) -> PathBuf {
        self.folder.join(PROGRAM)
    }

    pub fn installed(&self) -> bool {
        self.program().is_file()
    }

    /// Numa atualização valem as escolhas atuais; na primeira vez, o padrão.
    pub fn choices(&self) -> Options {
        Options {
            desktop: !self.installed() || self.on_desktop(),
            autostart: self.starts_with_windows(),
            erase_data: false,
        }
    }

    fn starts_with_windows(&self) -> bool {
        autostart::exists(&self.autostart)
    }

    fn on_desktop(&self) -> bool {
        self.desktop.is_file()
    }
}

/// Cópia usada para remover o app; não dá para apagar o programa em uso.
pub fn temporary_uninstaller() -> PathBuf {
    std::env::temp_dir().join("Mare-Desinstalar.exe")
}

type Result<T = ()> = std::result::Result<T, String>;

const STILL_OPEN: &str = "O Maré ainda está aberto. Feche-o pela bandeja e tente de novo.";

/// Instala ou atualiza. `report` recebe o andamento, de 0 a 1.
pub fn install(places: &Places, payload: Payload, options: Options, report: &dyn Fn(f32)) -> Result {
    let program = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(payload.compressed, payload.size)
        .ok()
        .filter(|data| data.len() == payload.size)
        .ok_or("O instalador está corrompido. Baixe o arquivo novamente.")?;
    report(0.3);

    if !instance::close_running() {
        return Err(STILL_OPEN.into());
    }
    report(0.45);

    // Grava ao lado e troca no fim: uma falha não estraga a versão atual.
    let fresh = places.folder.join("mare.novo");
    fs::create_dir_all(&places.folder)
        .and_then(|()| fs::write(&fresh, &program))
        .map_err(|e| format!("Não foi possível gravar em {}. {e}", places.folder.display()))?;
    if let Err(error) = patiently(|| fs::rename(&fresh, places.program())) {
        let _ = fs::remove_file(&fresh);
        return Err(if error.kind() == io::ErrorKind::PermissionDenied {
            STILL_OPEN.into()
        } else {
            format!("Não foi possível substituir a versão anterior. {error}")
        });
    }
    report(0.75);

    shortcut(&places.start_menu, &places.program())?;
    if options.desktop {
        shortcut(&places.desktop, &places.program())?;
    } else {
        remove(&places.desktop)?;
    }
    if options.autostart {
        if !autostart::register(&places.autostart, &places.program()) {
            return Err("O Windows não permitiu iniciar o Maré junto com ele. Desmarque essa opção.".into());
        }
    } else {
        autostart::unregister(&places.autostart);
    }
    report(0.9);

    register(places, program.len())?;
    let _ = fs::remove_file(temporary_uninstaller());
    report(1.0);
    Ok(())
}

fn shortcut(link: &Path, program: &Path) -> Result {
    link.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .map_err(|e| e.to_string())
        .and_then(|()| shell::create_shortcut(link, program).map_err(|e| e.message()))
        .map_err(|e| format!("Não foi possível criar o atalho. {e}"))
}

/// Entrada em Configurações > Aplicativos instalados.
fn register(places: &Places, size: usize) -> Result {
    let program = places.program().display().to_string();
    let key = &places.registry;
    let uninstall = format!("\"{program}\" {UNINSTALL}");
    let texts = [
        ("DisplayName", "Maré"),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("DisplayIcon", &program),
        ("InstallLocation", &places.folder.display().to_string()),
        ("UninstallString", &uninstall),
        ("QuietUninstallString", &format!("{uninstall} {SILENT}")),
    ];
    let numbers = [
        ("EstimatedSize", (size / 1024) as u32),
        ("NoModify", 1),
        ("NoRepair", 1),
    ];
    let written = texts.iter().all(|(name, value)| shell::write_text(key, name, value))
        && numbers
            .iter()
            .all(|(name, value)| shell::write_number(key, name, *value));
    written
        .then_some(())
        .ok_or_else(|| "Não foi possível registrar o Maré nos aplicativos instalados.".into())
}

/// Remove só o que a instalação criou. Pastas saem apenas se ficarem vazias.
pub fn uninstall(places: &Places, options: Options, report: &dyn Fn(f32)) -> Result {
    if !instance::close_running() {
        return Err(STILL_OPEN.into());
    }
    report(0.3);
    patiently(|| ignore_missing(fs::remove_file(places.program()))).map_err(|_| STILL_OPEN)?;
    let _ = fs::remove_dir(&places.folder);
    report(0.6);
    remove(&places.start_menu)?;
    remove(&places.desktop)?;
    autostart::unregister(&places.autostart);
    if options.erase_data {
        for name in ["config.json", "config.tmp", "historico.json", "historico.tmp"] {
            remove(&places.data.join(name))?;
        }
        let _ = fs::remove_dir(&places.data);
    }
    report(0.9);
    // Por último: se algo falhar antes, ainda dá para tentar pelo Windows.
    shell::delete_key(&places.registry);
    report(1.0);
    Ok(())
}

fn remove(path: &Path) -> Result {
    ignore_missing(fs::remove_file(path)).map_err(|e| format!("Não foi possível remover {}. {e}", path.display()))
}

fn ignore_missing(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// O Windows demora um instante para liberar um programa que acabou de fechar.
fn patiently(mut action: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    for _ in 0..25 {
        if action().is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    action()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_cycle_leaves_nothing_but_foreign_files() {
        let root = std::env::temp_dir().join(format!("mare-setup-{}", std::process::id()));
        let places = Places::sandbox(&root);
        let content = b"programa de mentira".repeat(100);
        let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&content, 6).leak();
        let payload = Payload {
            compressed,
            size: content.len(),
        };
        let options = Options {
            desktop: true,
            autostart: true,
            erase_data: false,
        };

        assert!(!places.installed() && places.choices().desktop && !places.choices().autostart);
        install(&places, payload, options, &|_| {}).unwrap();
        assert_eq!(fs::read(places.program()).unwrap(), content);
        assert!(places.start_menu.is_file() && places.on_desktop() && places.starts_with_windows());
        assert!(shell::key_exists(&places.registry));

        assert!(places.choices().desktop && places.choices().autostart);

        // Atualizar respeita as novas escolhas.
        install(
            &places,
            payload,
            Options {
                desktop: false,
                autostart: false,
                ..options
            },
            &|_| {},
        )
        .unwrap();
        assert!(!places.on_desktop() && !places.starts_with_windows() && places.installed());

        assert!(!places.choices().desktop && !places.choices().autostart);

        fs::create_dir_all(&places.data).unwrap();
        fs::write(places.data.join("config.json"), "{}").unwrap();
        fs::write(places.folder.join("do-usuario.txt"), "meu").unwrap();
        uninstall(&places, options, &|_| {}).unwrap();
        assert!(!places.installed() && !places.start_menu.exists());
        assert!(!shell::key_exists(&places.registry));
        assert!(places.data.join("config.json").exists());
        assert!(places.folder.join("do-usuario.txt").exists());

        uninstall(
            &places,
            Options {
                erase_data: true,
                ..options
            },
            &|_| {},
        )
        .unwrap();
        assert!(!places.data.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn corrupted_payload_touches_nothing() {
        let root = std::env::temp_dir().join(format!("mare-corrompido-{}", std::process::id()));
        let options = Options {
            desktop: true,
            autostart: false,
            erase_data: false,
        };
        let payload = Payload {
            compressed: b"lixo",
            size: 10,
        };
        assert!(install(&Places::sandbox(&root), payload, options, &|_| {}).is_err());
        assert!(!root.exists());
    }
}
