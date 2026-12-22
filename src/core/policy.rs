//! Decide quando a limpeza automática deve acontecer.

use super::config::AutoConfig;
use super::history::Trigger;
use std::time::Duration;

/// Pausa mínima entre limpezas por uso. Se a última não bastou para sair do
/// limite, insistir só prejudicaria os programas abertos: espera bem mais.
const COOLDOWN: Duration = Duration::from_secs(5 * 60);
const COOLDOWN_INEFFECTIVE: Duration = Duration::from_secs(20 * 60);

pub struct Situation {
    pub used_ratio: f32,
    /// Tempo desde a última limpeza, se já houve alguma nesta sessão.
    pub since_clean: Option<Duration>,
    /// Tempo desde que o app abriu ou o automático foi alterado.
    pub since_armed: Duration,
    /// A última limpeza deixou o uso abaixo do limite?
    pub last_was_enough: bool,
}

pub fn decide(auto: &AutoConfig, now: &Situation) -> Option<Trigger> {
    if !auto.enabled {
        return None;
    }
    if auto.by_usage && now.used_ratio * 100.0 >= auto.threshold as f32 {
        let cooldown = if now.last_was_enough {
            COOLDOWN
        } else {
            COOLDOWN_INEFFECTIVE
        };
        if now.since_clean.is_none_or(|elapsed| elapsed >= cooldown) {
            return Some(Trigger::Usage);
        }
    }
    let interval = Duration::from_secs(u64::from(auto.interval_min) * 60);
    let waited = now
        .since_clean
        .map_or(now.since_armed, |elapsed| elapsed.min(now.since_armed));
    (auto.by_interval && waited >= interval).then_some(Trigger::Interval)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auto() -> AutoConfig {
        AutoConfig {
            enabled: true,
            by_usage: true,
            threshold: 80,
            by_interval: true,
            interval_min: 30,
        }
    }

    fn at(used_ratio: f32, since_clean_min: Option<u64>, armed_min: u64) -> Situation {
        Situation {
            used_ratio,
            since_clean: since_clean_min.map(|m| Duration::from_secs(m * 60)),
            since_armed: Duration::from_secs(armed_min * 60),
            last_was_enough: true,
        }
    }

    #[test]
    fn disabled_never_fires() {
        let auto = AutoConfig {
            enabled: false,
            ..auto()
        };
        assert_eq!(decide(&auto, &at(0.99, None, 999)), None);
    }

    #[test]
    fn fires_at_the_threshold() {
        assert_eq!(decide(&auto(), &at(0.79, None, 0)), None);
        assert_eq!(decide(&auto(), &at(0.80, None, 0)), Some(Trigger::Usage));
    }

    #[test]
    fn respects_the_cooldown() {
        assert_eq!(decide(&auto(), &at(0.9, Some(4), 100)), None);
        assert_eq!(decide(&auto(), &at(0.9, Some(5), 100)), Some(Trigger::Usage));
    }

    #[test]
    fn backs_off_when_cleaning_was_not_enough() {
        let mut now = at(0.9, Some(10), 100);
        now.last_was_enough = false;
        assert_eq!(decide(&auto(), &now), None);
        now.since_clean = Some(Duration::from_secs(20 * 60));
        assert_eq!(decide(&auto(), &now), Some(Trigger::Usage));
    }

    #[test]
    fn interval_counts_from_the_latest_event() {
        assert_eq!(decide(&auto(), &at(0.2, None, 29)), None);
        assert_eq!(decide(&auto(), &at(0.2, None, 30)), Some(Trigger::Interval));
        assert_eq!(decide(&auto(), &at(0.2, Some(10), 300)), None);
        assert_eq!(decide(&auto(), &at(0.2, Some(300), 2)), None);
    }
}
