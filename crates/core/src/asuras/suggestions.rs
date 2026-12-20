//! Suggestions are derived only from local task history and never activate work.
use super::*;

pub(super) fn dispatch(s: &Store, v: &Value, op: &str) -> Result<Value> {
    let agent = field(v, "agent_id", 100)?;
    profile(s, agent)?;
    let timestamp = chrono::Utc::now().timestamp();
    if op == "suggestion.mute" {
        ensure!(v["confirm"] == true, "Confirm suggestion preference");
        let muted = v["muted"].as_bool().context("Missing mute preference")?;
        if muted {
            s.conn.execute(
                "INSERT OR REPLACE INTO asura_suggestion_preferences VALUES (?1,'mute',?2)",
                params![agent, i64::MAX],
            )?;
        } else {
            s.conn.execute("DELETE FROM asura_suggestion_preferences WHERE agent_id=?1 AND suggestion_key='mute'",[agent])?;
        }
        return Ok(json!({"muted":muted}));
    }
    if op == "suggestion.dismiss" {
        ensure!(v["confirm"] == true, "Confirm dismissal");
        let key = field(v, "key", 64)?;
        ensure!(
            key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()),
            "Invalid suggestion key"
        );
        s.conn.execute(
            "INSERT OR REPLACE INTO asura_suggestion_preferences VALUES (?1,?2,?3)",
            params![agent, key, timestamp + 30 * 86400],
        )?;
        return Ok(json!({"dismissed":true}));
    }
    let muted: bool = s.conn.query_row("SELECT EXISTS(SELECT 1 FROM asura_suggestion_preferences WHERE agent_id=?1 AND suggestion_key='mute')",[agent],|r|r.get(0))?;
    if muted {
        return Ok(json!({"muted":true,"suggestions":[]}));
    }
    // Exclude routine-generated runs and retries to avoid suggesting a feedback loop.
    let candidates = rows(
        s,
        "SELECT t.objective, count(DISTINCT substr(r.created_at,1,10)) AS days
        FROM asura_tasks t JOIN asura_runs r ON r.task_id=t.id
        WHERE t.agent_id=?1 AND r.status='succeeded' AND r.parent_id IS NULL AND r.retry_of IS NULL
        AND r.created_at>=?2 AND NOT EXISTS(SELECT 1 FROM asura_triggers g WHERE g.run_id=r.id)
        AND t.mode='live'
        GROUP BY t.objective HAVING count(DISTINCT substr(r.created_at,1,10))>=2
        ORDER BY max(r.created_at) DESC LIMIT 20",
        &[
            &agent,
            &(chrono::Utc::now() - chrono::Duration::days(30)).to_rfc3339(),
        ],
    )?;
    let mut result = Vec::new();
    for item in candidates.as_array().context("Invalid history")? {
        let objective = item["objective"].as_str().context("Missing objective")?;
        if reject_secrets(objective).is_err() {
            continue;
        }
        let existing: bool=s.conn.query_row("SELECT EXISTS(SELECT 1 FROM asura_routines WHERE agent_id=?1 AND objective=?2 AND deleted_at IS NULL)",params![agent,objective],|r|r.get(0))?;
        if existing {
            continue;
        }
        let key = digest(format!("repeat:{objective}").as_bytes());
        let dismissed: bool=s.conn.query_row("SELECT EXISTS(SELECT 1 FROM asura_suggestion_preferences WHERE agent_id=?1 AND suggestion_key=?2 AND dismissed_until>?3)",params![agent,key,timestamp],|r|r.get(0))?;
        if !dismissed {
            result.push(json!({"key":key,"objective":objective,"days":item["days"],"reason":"Completed on multiple days. Review a routine draft if useful."}));
        }
    }
    Ok(json!({"muted":false,"suggestions":result}))
}
