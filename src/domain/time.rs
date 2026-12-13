use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Tempo relativo curto ("3h", "2d") em relação a agora.
pub fn ago(ts: i64) -> String {
    ago_from(now(), ts)
}

pub fn ago_from(now: i64, ts: i64) -> String {
    if ts == 0 {
        return String::new();
    }
    let d = (now - ts).max(0);
    match d {
        0..60 => "agora".into(),
        60..3600 => format!("{}min", d / 60),
        3600..86400 => format!("{}h", d / 3600),
        86400..2_592_000 => format!("{}d", d / 86400),
        2_592_000..31_536_000 => format!("{}m", d / 2_592_000),
        _ => format!("{}a", d / 31_536_000),
    }
}

#[cfg(test)]
mod tests {
    use super::ago_from;

    #[test]
    fn buckets() {
        let n = 1_000_000_000;
        assert_eq!(ago_from(n, 0), "");
        assert_eq!(ago_from(n, n - 5), "agora");
        assert_eq!(ago_from(n, n + 50), "agora", "relógio adiantado não gera negativo");
        assert_eq!(ago_from(n, n - 120), "2min");
        assert_eq!(ago_from(n, n - 3 * 3600), "3h");
        assert_eq!(ago_from(n, n - 2 * 86400), "2d");
        assert_eq!(ago_from(n, n - 65 * 86400), "2m");
        assert_eq!(ago_from(n, n - 800 * 86400), "2a");
    }
}
