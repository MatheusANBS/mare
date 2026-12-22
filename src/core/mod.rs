//! Regras do produto e acesso à memória do Windows. Não conhece a interface.

pub mod cleaner;
pub mod config;
pub mod engine;
pub mod format;
pub mod history;
pub mod memory;
pub mod policy;
pub mod processes;
pub mod store;

/// Converte para UTF-16 terminado em zero, como a API do Windows espera.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Lê um buffer UTF-16 até o primeiro zero.
pub fn from_wide(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}
