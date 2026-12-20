//! Quiet hours suppress desktop attention while preserving the local inbox.
use super::*;
use chrono::NaiveTime;
use jiff::{tz::TimeZone, Timestamp};

fn config(v: &Value) -> Result<(bool, NaiveTime, NaiveTime, TimeZone)> {
    let enabled = v["enabled"]
        .as_bool()
        .context("Missing quiet hours setting")?;
    let start = NaiveTime::parse_from_str(field(v, "start", 5)?, "%H:%M")?;
    let end = NaiveTime::parse_from_str(field(v, "end", 5)?, "%H:%M")?;
    ensure!(
        start != end,
        "Quiet hours must have different start and end times"
    );
    let zone = TimeZone::get(field(v, "timezone", 100)?).context("Invalid IANA time zone")?;
    Ok((enabled, start, end, zone))
}
fn active(v: &Value, now: chrono::DateTime<chrono::Utc>) -> Result<bool> {
    let (enabled, start, end, zone) = config(v)?;
    use chrono::Timelike;
    let dt = zone.to_datetime(Timestamp::from_second(now.timestamp())?);
    let t = NaiveTime::from_hms_opt(dt.hour() as u32, dt.minute() as u32, 0)
        .context("Invalid local time")?;
    Ok(enabled
        && if start < end {
            t >= start && t < end
        } else {
            t >= start || t < end
        })
}
pub(super) fn dispatch(s: &Store, v: &Value, op: &str) -> Result<Value> {
    let default = json!({"enabled":false,"start":"22:00","end":"08:00","timezone":"UTC"});
    if op == "notification.quiet.set" {
        ensure!(v["confirm"] == true, "Confirm quiet hours");
        let (_, _, _, _) = config(v)?;
        let setting = json!({"enabled":v["enabled"],"start":v["start"],"end":v["end"],"timezone":v["timezone"]});
        s.set_setting("asuras.quiet_hours", &setting.to_string())?;
        return Ok(setting);
    }
    let setting: Value = s
        .setting("asuras.quiet_hours")?
        .map(|raw| serde_json::from_str(&raw))
        .transpose()?
        .unwrap_or(default);
    let quiet = active(&setting, chrono::Utc::now())?;
    let unread: i64 = s.conn.query_row(
        "SELECT count(*) FROM asura_notifications WHERE seen=0",
        [],
        |r| r.get(0),
    )?;
    Ok(json!({"settings":setting,"quiet":quiet,"attention_count":if quiet {0} else {unread}}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overnight_and_timezone_boundaries() {
        let c = json!({"enabled":true,"start":"22:00","end":"08:00","timezone":"Asia/Kolkata"});
        let at = |s: &str| {
            chrono::DateTime::parse_from_rfc3339(s)
                .unwrap()
                .with_timezone(&chrono::Utc)
        };
        assert!(active(&c, at("2026-12-21T16:30:00Z")).unwrap());
        assert!(!active(&c, at("2026-12-22T02:30:00Z")).unwrap());
        assert!(
            config(&json!({"enabled":true,"start":"22:00","end":"22:00","timezone":"UTC"}))
                .is_err()
        );
    }
}
