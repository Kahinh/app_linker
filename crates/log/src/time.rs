//! Horodatage UTC ISO 8601 sans dépendance (algorithme « civil from days » de H. Hinnant).

use std::time::{SystemTime, UNIX_EPOCH};

/// `2026-12-03T22:16:05.123Z`.
pub(crate) fn now_utc() -> String {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format_utc(since.as_secs(), since.subsec_millis())
}

pub(crate) fn format_utc(secs: u64, millis: u32) -> String {
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rem = secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Date et heure au format MS-DOS (archives zip), en UTC : `(date, heure)`.
pub(crate) fn dos_now() -> (u16, u16) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    dos_datetime(secs)
}

pub(crate) fn dos_datetime(secs: u64) -> (u16, u16) {
    let (y, m, d) = civil_from_days(i64::try_from(secs / 86_400).unwrap_or(0));
    let rem = secs % 86_400;
    let year = u16::try_from((y - 1980).clamp(0, 127)).unwrap_or(0);
    let date = (year << 9) | (u16::try_from(m).unwrap_or(1) << 5) | u16::try_from(d).unwrap_or(1);
    let time =
        u16::try_from((rem / 3600) << 11 | (rem % 3600 / 60) << 5 | (rem % 60 / 2)).unwrap_or(0);
    (date, time)
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (
        y,
        u32::try_from(m).unwrap_or(1),
        u32::try_from(d).unwrap_or(1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_dates() {
        assert_eq!(format_utc(0, 0), "1970-01-01T00:00:00.000Z");
        assert_eq!(format_utc(951_782_400, 7), "2000-02-29T00:00:00.007Z");
        assert_eq!(format_utc(1_796_336_165, 123), "2026-12-03T22:16:05.123Z");
    }

    #[test]
    fn dos_dates() {
        // 2026-12-03 22:16:05 → année 46, mois 12, jour 3 ; 22 h 16, 5 s arrondies à 4.
        assert_eq!(
            dos_datetime(1_796_336_165),
            ((46 << 9) | (12 << 5) | 3, (22 << 11) | (16 << 5) | 2)
        );
        assert_eq!(
            dos_datetime(0).0,
            (1 << 5) | 1,
            "avant 1980 : borné au 1er janvier 1980"
        );
    }
}
