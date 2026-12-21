//! Per-agent restrictions can only narrow the built-in policy.
use super::*;

const EFFECTS: &[&str] = &["fs.apply", "artifact.export", "test.run"];

pub(super) fn get(s: &Store, agent: &str) -> Result<Value> {
    profile(s, agent)?;
    let raw = s.setting(&format!("asuras.policy.{agent}"))?;
    let value: Value = raw
        .map(|r| serde_json::from_str(&r))
        .transpose()?
        .unwrap_or_else(|| json!({"revision":0,"denied":[]}));
    Ok(value)
}

pub(super) fn set(s: &Store, v: &Value) -> Result<Value> {
    ensure!(v["confirm"] == true, "Confirm policy changes");
    let agent = field(v, "agent_id", 100)?;
    let denied: Vec<String> = serde_json::from_value(v["denied"].clone())?;
    let mut unique = std::collections::HashSet::new();
    ensure!(
        denied.iter().all(|n| n != "user.clarify"
            && (tools::NAMES.contains(&n.as_str()) || EFFECTS.contains(&n.as_str()))
            && unique.insert(n)),
        "Unknown or duplicate policy restriction"
    );
    let tx = s.conn.unchecked_transaction()?;
    let current = get(s, agent)?;
    let rev = current["revision"]
        .as_i64()
        .context("Invalid policy revision")?;
    ensure!(v["expected_revision"] == rev, "Policy changed; reload it");
    let next = json!({"revision":rev+1,"denied":denied});
    tx.execute("INSERT INTO settings VALUES (?1,?2,'portable') ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![format!("asuras.policy.{agent}"),next.to_string()])?;
    tx.commit()?;
    event(
        s,
        None,
        Some(agent),
        "policy.updated",
        json!({"revision":rev+1,"denied":denied}),
    )?;
    Ok(next)
}

pub(super) fn check(s: &Store, agent: &str, tool: &str) -> Result<i64> {
    let policy = get(s, agent)?;
    ensure!(
        !policy["denied"]
            .as_array()
            .context("Invalid policy")?
            .iter()
            .any(|v| v == tool),
        "Tool denied by agent policy: {tool}"
    );
    policy["revision"]
        .as_i64()
        .context("Invalid policy revision")
}

pub(super) fn verify(s: &Store, agent: &str, tool: &str, action: &Value) -> Result<()> {
    let revision = check(s, agent, tool)?;
    ensure!(
        action["policy_revision"].as_i64().unwrap_or(0) == revision,
        "Policy changed; request a new approval"
    );
    Ok(())
}
