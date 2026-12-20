//! Five-field calendar schedules evaluated in the requested IANA time zone.
use anyhow::{ensure, Context, Result};
use jiff::{tz::TimeZone, Timestamp};
fn mask(field: &str, min: u8, max: u8) -> Result<u64> {
    let mut bits = 0u64;
    for item in field.split(',') {
        let (range, step) = if let Some((r, n)) = item.split_once('/') {
            (r, n.parse::<u8>().context("Invalid cron step")?)
        } else {
            (item, 1)
        };
        ensure!(step > 0, "Invalid cron step");
        let (lo, hi) = if range == "*" {
            (min, max)
        } else if let Some((a, b)) = range.split_once('-') {
            (a.parse::<u8>()?, b.parse::<u8>()?)
        } else {
            let n = range.parse::<u8>()?;
            (n, if item.contains('/') { max } else { n })
        };
        ensure!(lo >= min && hi <= max && lo <= hi, "Invalid cron range");
        for n in (lo..=hi).step_by(step as usize) {
            bits |= 1u64 << n;
        }
    }
    Ok(bits)
}
pub fn next(expression: &str, zone: &str, after: i64) -> Result<i64> {
    let fields: Vec<_> = expression.split_whitespace().collect();
    ensure!(
        fields.len() == 5 && expression.len() <= 200 && zone.len() <= 100,
        "Expected five cron fields and an IANA time zone"
    );
    let tz = TimeZone::get(zone).context("Unknown time zone")?;
    let masks = [
        mask(fields[0], 0, 59)?,
        mask(fields[1], 0, 23)?,
        mask(fields[2], 1, 31)?,
        mask(fields[3], 1, 12)?,
        mask(fields[4], 0, 6)?,
    ];
    let mut t = after.div_euclid(60) * 60 + 60;
    // Bound work and reject schedules with no occurrence in the next year.
    for _ in 0..=527040 {
        let dt = tz.to_datetime(Timestamp::from_second(t)?);
        let hit = |i: usize, n: i8| masks[i] & (1u64 << (n as u8)) != 0;
        let day = hit(2, dt.day());
        let weekday = hit(4, dt.weekday().to_sunday_zero_offset());
        let day_match = if fields[2] == "*" || fields[4] == "*" {
            day && weekday
        } else {
            day || weekday
        };
        if hit(0, dt.minute()) && hit(1, dt.hour()) && hit(3, dt.month()) && day_match {
            return Ok(t);
        }
        t += 60;
    }
    anyhow::bail!("No occurrence within one year")
}
pub fn key(zone: &str, t: i64) -> Result<String> {
    let tz = TimeZone::get(zone)?;
    Ok(tz.to_datetime(Timestamp::from_second(t)?).to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weekday_and_zone() {
        let t = chrono::DateTime::parse_from_rfc3339("2026-12-20T00:00:00Z")
            .unwrap()
            .timestamp();
        let n = next("0 18 * * 1-5", "Asia/Kolkata", t).unwrap();
        assert_eq!(
            chrono::DateTime::from_timestamp(n, 0).unwrap().to_rfc3339(),
            "2026-12-21T12:30:00+00:00"
        );
        assert!(next("99 * * * *", "UTC", t).is_err());
        assert!(next("* * * * *", "Invalid/Zone", t).is_err());
    }
    #[test]
    fn repeated_dst_has_same_key() {
        let a = chrono::DateTime::parse_from_rfc3339("2026-11-01T05:30:00Z")
            .unwrap()
            .timestamp();
        assert_eq!(
            key("America/New_York", a).unwrap(),
            key("America/New_York", a + 3600).unwrap()
        );
    }
}
