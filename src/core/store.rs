//! Gravação de JSON em `%APPDATA%\Mare`.

use serde::{de::DeserializeOwned, Serialize};
use std::path::{Path, PathBuf};
use std::{fs, io};

/// Pasta de dados. `MARE_DATA_DIR` permite usar outra pasta em testes.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("MARE_DATA_DIR") {
        return dir.into();
    }
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Mare")
}

/// Arquivo ausente ou corrompido volta ao padrão: o app sempre precisa abrir.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    fs::read(path)
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default()
}

/// Grava num arquivo temporário e troca, para nunca deixar um JSON pela metade.
pub fn save<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(value)?)?;
    fs::rename(temporary, path)
}
