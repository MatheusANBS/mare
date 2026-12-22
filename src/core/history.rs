//! Resultados das limpezas anteriores.

use super::config::CleanMode;
use serde::{Deserialize, Serialize};

const LIMIT: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trigger {
    Manual,
    Usage,
    Interval,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CleanRecord {
    /// Segundos desde 1970, em UTC.
    pub at: i64,
    pub mode: CleanMode,
    pub trigger: Trigger,
    pub used_before: u64,
    pub used_after: u64,
    /// Cache em espera esvaziado (só na limpeza profunda).
    pub cache: u64,
}

impl CleanRecord {
    pub fn freed(&self) -> u64 {
        self.used_before.saturating_sub(self.used_after)
    }
}

/// Do mais antigo para o mais recente.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct History {
    pub records: Vec<CleanRecord>,
}

impl History {
    pub fn push(&mut self, record: CleanRecord) {
        self.records.push(record);
        let excess = self.records.len().saturating_sub(LIMIT);
        self.records.drain(..excess);
    }

    pub fn total_freed(&self) -> u64 {
        self.records.iter().map(CleanRecord::freed).sum()
    }

    pub fn best(&self) -> u64 {
        self.records.iter().map(CleanRecord::freed).max().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(at: i64, before: u64, after: u64) -> CleanRecord {
        CleanRecord {
            at,
            mode: CleanMode::Quick,
            trigger: Trigger::Manual,
            used_before: before,
            used_after: after,
            cache: 0,
        }
    }

    #[test]
    fn growth_during_cleaning_counts_as_zero() {
        assert_eq!(record(0, 100, 130).freed(), 0);
    }

    #[test]
    fn keeps_only_the_latest_records() {
        let mut history = History::default();
        for i in 0..LIMIT as i64 + 5 {
            history.push(record(i, 10, 8));
        }
        assert_eq!(history.records.len(), LIMIT);
        assert_eq!(history.records[0].at, 5);
        assert_eq!(history.total_freed(), 2 * LIMIT as u64);
        assert_eq!(history.best(), 2);
    }
}
