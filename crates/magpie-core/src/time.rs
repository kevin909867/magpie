/// Milliseconds since the Unix epoch, the single timestamp format used by the database.
pub fn now_ms() -> i64 {
    let nanos = time::OffsetDateTime::now_utc().unix_timestamp_nanos();
    (nanos / 1_000_000) as i64
}

/// Convert epoch milliseconds into a UTC offset date-time.
pub fn from_ms(ms: i64) -> time::OffsetDateTime {
    time::OffsetDateTime::from_unix_timestamp_nanos((ms as i128) * 1_000_000)
        .unwrap_or(time::OffsetDateTime::UNIX_EPOCH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_now() {
        let ms = now_ms();
        assert!(ms > 1_700_000_000_000);
        let dt = from_ms(ms);
        assert_eq!(dt.unix_timestamp_nanos() / 1_000_000, ms as i128);
    }
}
