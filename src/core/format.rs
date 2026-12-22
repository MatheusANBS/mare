//! Números no padrão brasileiro.

const MB: f64 = 1024.0 * 1024.0;
const GB: f64 = MB * 1024.0;

/// "9,8 GB" ou "320 MB".
pub fn bytes(value: u64) -> String {
    let value = value as f64;
    if value >= 999.5 * MB {
        format!("{:.1} GB", value / GB).replace('.', ",")
    } else {
        format!("{:.0} MB", value / MB)
    }
}

pub fn percent(ratio: f32) -> String {
    format!("{:.0}%", ratio * 100.0)
}

/// "1 processo", "3 processos".
pub fn count(n: usize, singular: &str, plural: &str) -> String {
    format!("{n} {}", if n == 1 { singular } else { plural })
}

/// "15 min", "1 h", "1 h 30".
pub fn minutes(total: u32) -> String {
    match (total / 60, total % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m:02}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes_in_portuguese() {
        assert_eq!(bytes(0), "0 MB");
        assert_eq!(bytes(320 * 1024 * 1024), "320 MB");
        assert_eq!(bytes((9.8 * GB) as u64), "9,8 GB");
    }

    #[test]
    fn never_shows_a_thousand_megabytes() {
        assert_eq!(bytes(1023 * 1024 * 1024), "1,0 GB");
    }

    #[test]
    fn formats_minutes_and_counts() {
        assert_eq!(minutes(15), "15 min");
        assert_eq!(minutes(60), "1 h");
        assert_eq!(minutes(95), "1 h 35");
        assert_eq!(count(1, "processo", "processos"), "1 processo");
        assert_eq!(count(0, "processo", "processos"), "0 processos");
    }
}
