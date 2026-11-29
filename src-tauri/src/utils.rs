use chrono::Local;

pub fn get_timestamp() -> String {
    Local::now().format("%Y%m%d-%H%M%S").to_string()
}

pub fn date_to_iso(date: &str) -> String {
    date.replacen(" ", "T", 1) + "Z"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_to_iso_marks_stored_utc_date_as_iso() {
        assert_eq!(date_to_iso("2026-11-29 12:34:56"), "2026-11-29T12:34:56Z");
    }

    #[test]
    fn timestamp_has_the_expected_format() {
        let ts = get_timestamp();

        let bytes = ts.as_bytes();
        assert_eq!(bytes.len(), 15, "timestamp: {ts}");
        assert_eq!(bytes[8], b'-', "timestamp: {ts}");
        assert!(bytes[..8].iter().all(u8::is_ascii_digit), "timestamp: {ts}");
        assert!(bytes[9..].iter().all(u8::is_ascii_digit), "timestamp: {ts}");
    }
}
