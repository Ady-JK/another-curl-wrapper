use std::time::Duration;

/// Human-readable size: `17 B`, `18.6 KB`, `1.2 MB`.
pub fn format_size(bytes: usize) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    let value = bytes as f64;
    if value < KB {
        format!("{bytes} B")
    } else if value < MB {
        format!("{:.1} KB", value / KB)
    } else {
        format!("{:.1} MB", value / MB)
    }
}

/// Human-readable duration: `0.4 ms`, `4.2 ms`, `184 ms`, `1.84 s`.
pub fn format_duration(duration: Duration) -> String {
    let millis = duration.as_secs_f64() * 1000.0;
    if millis < 10.0 {
        format!("{millis:.1} ms")
    } else if millis < 1000.0 {
        format!("{millis:.0} ms")
    } else {
        format!("{:.2} s", millis / 1000.0)
    }
}

/// A signed change in milliseconds: `+12 ms`, `−500 ms`, `0 ms`.
pub fn format_delta_ms(delta: i64) -> String {
    match delta {
        0 => "0 ms".to_owned(),
        positive if positive > 0 => format!("+{positive} ms"),
        negative => format!("−{} ms", negative.unsigned_abs()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_scale_through_units() {
        assert_eq!(format_size(17), "17 B");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(5 * 1024 * 1024), "5.0 MB");
    }

    #[test]
    fn durations_use_precision_that_fits_their_size() {
        assert_eq!(format_duration(Duration::from_micros(400)), "0.4 ms");
        assert_eq!(format_duration(Duration::from_micros(4_200)), "4.2 ms");
        assert_eq!(format_duration(Duration::from_millis(184)), "184 ms");
        assert_eq!(format_duration(Duration::from_millis(1840)), "1.84 s");
    }

    #[test]
    fn deltas_carry_their_sign() {
        assert_eq!(format_delta_ms(12), "+12 ms");
        assert_eq!(format_delta_ms(-500), "−500 ms");
        assert_eq!(format_delta_ms(0), "0 ms");
    }
}
