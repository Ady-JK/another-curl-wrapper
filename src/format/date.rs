/// `YYYY-MM-DD` (UTC) for a Unix timestamp in seconds.
pub fn utc_date(unix_seconds: i64) -> String {
    let days = unix_seconds.div_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Days since 1970-01-01 to a proleptic Gregorian date (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_epoch_is_the_first_of_january_1970() {
        assert_eq!(utc_date(0), "1970-01-01");
    }

    #[test]
    fn known_timestamps_map_to_their_dates() {
        assert_eq!(utc_date(1_700_000_000), "2023-11-14");
        assert_eq!(utc_date(951_782_400), "2000-02-29"); // a leap day
        assert_eq!(utc_date(4_102_444_800), "2100-01-01");
    }

    #[test]
    fn times_before_the_epoch_work() {
        assert_eq!(utc_date(-1), "1969-12-31");
        assert_eq!(utc_date(-86_400 * 365), "1969-01-01");
    }

    #[test]
    fn the_time_of_day_does_not_change_the_date() {
        assert_eq!(
            utc_date(1_700_000_000 + 86_399 - 1_700_000_000 % 86_400),
            "2023-11-14"
        );
    }
}
