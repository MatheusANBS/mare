//! Preferências do usuário.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Abaixo disto o gatilho dispararia o tempo todo; acima, tarde demais.
pub const MIN_THRESHOLD: u32 = 40;
pub const MAX_THRESHOLD: u32 = 95;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CleanMode {
    #[default]
    Quick,
    Deep,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoConfig {
    pub enabled: bool,
    pub by_usage: bool,
    /// Porcentagem de uso que dispara a limpeza.
    pub threshold: u32,
    pub by_interval: bool,
    pub interval_min: u32,
}

impl Default for AutoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            by_usage: true,
            threshold: 80,
            by_interval: false,
            interval_min: 60,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub mode: CleanMode,
    pub auto: AutoConfig,
    /// Executáveis que nunca são limpos, em minúsculas.
    pub protected: BTreeSet<String>,
    pub close_to_tray: bool,
    pub reduce_motion: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            mode: CleanMode::Quick,
            auto: AutoConfig::default(),
            protected: BTreeSet::new(),
            close_to_tray: true,
            reduce_motion: false,
        }
    }
}

impl Config {
    /// Traz valores editados à mão de volta aos limites que a interface oferece.
    pub fn sanitized(mut self) -> Self {
        self.auto.threshold = self.auto.threshold.clamp(MIN_THRESHOLD, MAX_THRESHOLD);
        self.auto.interval_min = self.auto.interval_min.clamp(10, 240);
        self.protected = self.protected.iter().map(|p| p.to_lowercase()).collect();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::store;

    #[test]
    fn survives_a_round_trip_on_disk() {
        let dir = std::env::temp_dir().join(format!("mare-config-{}", std::process::id()));
        let path = dir.join("config.json");
        let mut config = Config::default();
        config.auto.threshold = 65;
        config.protected.insert("chrome.exe".into());
        store::save(&path, &config).unwrap();
        assert_eq!(store::load::<Config>(&path), config);

        std::fs::write(&path, b"{ quebrado").unwrap();
        assert_eq!(store::load::<Config>(&path), Config::default());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn accepts_files_from_versions_with_fewer_fields() {
        let config: Config = serde_json::from_str(r#"{"auto":{"enabled":true}}"#).unwrap();
        assert!(config.auto.enabled);
        assert_eq!(config.auto.threshold, 80);
        assert!(config.close_to_tray);
    }

    #[test]
    fn sanitizes_out_of_range_values() {
        let mut config = Config::default();
        config.auto.threshold = 3;
        config.auto.interval_min = 0;
        config.protected.insert("Chrome.EXE".into());
        let config = config.sanitized();
        assert_eq!(config.auto.threshold, 40);
        assert_eq!(config.auto.interval_min, 10);
        assert!(config.protected.contains("chrome.exe"));
    }
}
