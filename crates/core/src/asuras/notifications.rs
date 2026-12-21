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
    if op.starts_with("notification.desktop") {
        let enabled = s.setting("asuras.desktop_notifications")?.as_deref() == Some("true");
        match op {
            "notification.desktop" => return Ok(json!({"enabled":enabled})),
            "notification.desktop.set" => {
                ensure!(v["confirm"] == true, "Confirm desktop notification setting");
                let enabled = v["enabled"].as_bool().context("Missing enabled setting")?;
                s.set_setting(
                    "asuras.desktop_notifications",
                    if enabled { "true" } else { "false" },
                )?;
                return Ok(json!({"enabled":enabled}));
            }
            "notification.desktop.pending" => {
                let quiet: Option<Value> = s
                    .setting("asuras.quiet_hours")?
                    .map(|raw| serde_json::from_str(&raw))
                    .transpose()?;
                if !enabled
                    || quiet
                        .as_ref()
                        .map(|q| active(q, chrono::Utc::now()))
                        .transpose()?
                        .unwrap_or(false)
                {
                    return Ok(json!([]));
                }
                let mut stmt = s.conn.prepare("SELECT n.id FROM asura_notifications n LEFT JOIN asura_notification_delivery d ON d.notification_id=n.id WHERE n.seen=0 AND d.notification_id IS NULL ORDER BY n.created_at LIMIT 100")?;
                let ids = stmt
                    .query_map([], |r| r.get::<_, String>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                return Ok(json!(ids));
            }
            "notification.desktop.delivered" => {
                let ids = v["ids"].as_array().context("Missing notification IDs")?;
                ensure!(ids.len() <= 100, "Too many notification IDs");
                for id in ids {
                    let id = id.as_str().context("Invalid notification ID")?;
                    ensure!(id.len() <= 100, "Invalid notification ID");
                    s.conn.execute("INSERT OR IGNORE INTO asura_notification_delivery SELECT id, ?2 FROM asura_notifications WHERE id=?1", rusqlite::params![id, now()])?;
                }
                return Ok(json!({"ok":true}));
            }
            _ => bail!("Unknown desktop notification operation"),
        }
    }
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
    fn desktop_delivery_is_opt_in_and_deduplicated() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys=ON; CREATE TABLE settings(key TEXT PRIMARY KEY,value TEXT NOT NULL,scope TEXT NOT NULL); CREATE TABLE asura_notifications(id TEXT PRIMARY KEY,seen INTEGER NOT NULL,created_at TEXT NOT NULL); INSERT INTO asura_notifications VALUES ('one',0,'2026-12-21');").unwrap();
        conn.execute_batch(include_str!(
            "../../../../migrations/014_notification_delivery.sql"
        ))
        .unwrap();
        let s = Store { conn };
        let call = |op, v| dispatch(&s, &v, op).unwrap();
        assert_eq!(call("notification.desktop.pending", json!({})), json!([]));
        assert!(dispatch(&s, &json!({"enabled":true}), "notification.desktop.set").is_err());
        call(
            "notification.desktop.set",
            json!({"enabled":true,"confirm":true}),
        );
        assert_eq!(
            call("notification.desktop.pending", json!({})),
            json!(["one"])
        );
        call("notification.desktop.delivered", json!({"ids":["one"]}));
        call("notification.desktop.delivered", json!({"ids":["one"]}));
        assert_eq!(call("notification.desktop.pending", json!({})), json!([]));
        s.conn
            .execute("DELETE FROM asura_notifications WHERE id='one'", [])
            .unwrap();
        let count: i64 = s
            .conn
            .query_row(
                "SELECT count(*) FROM asura_notification_delivery",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }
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
