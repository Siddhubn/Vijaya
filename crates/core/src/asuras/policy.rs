//! Per-agent restrictions can only narrow the built-in policy.
use super::*;

const EFFECTS: &[&str] = &["fs.apply", "artifact.export", "test.run"];

pub(super) fn get(s: &Store, agent: &str) -> Result<Value> {
    profile(s, agent)?;
    let raw = s.setting(&format!("asuras.policy.{agent}"))?;
    let value: Value = raw
        .map(|r| serde_json::from_str(&r))
        .transpose()?
        .unwrap_or_else(|| json!({"revision":0,"denied":[],"ask":[]}));
    Ok(value)
}

pub(super) fn set(s: &Store, v: &Value) -> Result<Value> {
    ensure!(v["confirm"] == true, "Confirm policy changes");
    let agent = field(v, "agent_id", 100)?;
    let denied: Vec<String> = serde_json::from_value(v["denied"].clone())?;
    let ask: Vec<String> =
        serde_json::from_value(v.get("ask").cloned().unwrap_or_else(|| json!([])))?;
    let mut unique = std::collections::HashSet::new();
    ensure!(
        denied.iter().all(|n| n != "user.clarify"
            && (tools::NAMES.contains(&n.as_str()) || EFFECTS.contains(&n.as_str()))
            && unique.insert(n)),
        "Unknown or duplicate policy restriction"
    );
    ensure!(
        ask.iter()
            .all(|n| n != "user.clarify" && tools::NAMES.contains(&n.as_str()) && unique.insert(n)),
        "Unknown or conflicting approval rule"
    );
    let tx = s.conn.unchecked_transaction()?;
    let current = get(s, agent)?;
    let rev = current["revision"]
        .as_i64()
        .context("Invalid policy revision")?;
    ensure!(v["expected_revision"] == rev, "Policy changed; reload it");
    let next = json!({"revision":rev+1,"denied":denied,"ask":ask});
    tx.execute("INSERT INTO settings VALUES (?1,?2,'portable') ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![format!("asuras.policy.{agent}"),next.to_string()])?;
    tx.commit()?;
    event(
        s,
        None,
        Some(agent),
        "policy.updated",
        json!({"revision":rev+1,"denied":denied,"ask":ask}),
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

// Authorize the exact validated plan once. Effectful tools still require their
// separate, bound action approvals.
pub(super) fn authorize_plan(
    s: &Store,
    root: &PortableRoot,
    agent: &str,
    run: &str,
    plan: &Plan,
) -> Result<(i64, Option<Value>)> {
    let policy = get(s, agent)?;
    let revision = policy["revision"]
        .as_i64()
        .context("Invalid policy revision")?;
    let ask = policy["ask"].as_array().cloned().unwrap_or_default();
    let mut steps = Vec::new();
    for step in &plan.steps {
        check(s, agent, &step.tool)?;
        if ask.iter().any(|n| n == &step.tool) {
            ensure!(
                !step.args["relative"].is_object(),
                "Approval requires an exact relative path"
            );
            steps.push(json!({"key":step.key,"tool":step.tool,"args":step.args}));
        }
    }
    if steps.is_empty() {
        return Ok((revision, None));
    }
    let plan_digest = digest(&serde_json::to_vec(plan)?);
    let machine = host(root);
    let mut stmt = s.conn.prepare("SELECT id,action_json,digest,state,expires_at FROM asura_approvals WHERE run_id=?1 ORDER BY created_at DESC")?;
    let approvals = stmt
        .query_map([run], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    drop(stmt);
    for (id, raw, hash, state, expires) in approvals {
        let action: Value = serde_json::from_str(&raw)?;
        if action["kind"] != "tool.plan"
            || action["plan_digest"] != plan_digest
            || action["policy_revision"] != revision
            || action["host"] != machine
        {
            continue;
        }
        ensure!(digest(raw.as_bytes()) == hash, "Invalid approval digest");
        if expires <= now() {
            continue;
        }
        match state.as_str() {
            "pending" => {
                return Ok((
                    revision,
                    Some(json!({"id":id,"digest":hash,"action":action})),
                ))
            }
            "denied" => bail!("Tool plan approval denied"),
            "approved" => {
                let tx = s.conn.unchecked_transaction()?;
                ensure!(get(s, agent)?["revision"] == revision, "Policy changed");
                ensure!(tx.execute("UPDATE asura_approvals SET state='consumed' WHERE id=?1 AND state='approved' AND expires_at>?2",
                    params![id,now()])? == 1, "Approval already used");
                tx.commit()?;
                event(
                    s,
                    Some(run),
                    Some(agent),
                    "policy.plan_authorized",
                    json!({"id":id,"digest":hash}),
                )?;
                return Ok((revision, None));
            }
            _ => (),
        }
    }
    let action = json!({"kind":"tool.plan","run_id":run,"plan_digest":plan_digest,
        "policy_revision":revision,"host":machine,"steps":steps,"plan":plan,"nonce":id()});
    let hash = digest(action.to_string().as_bytes());
    let approval = id();
    let expires = (chrono::Utc::now() + chrono::Duration::minutes(10)).to_rfc3339();
    s.conn.execute(
        "INSERT INTO asura_approvals VALUES (?1,?2,?3,?4,?5,?6,'pending',?7,?8)",
        params![
            approval,
            run,
            agent,
            action.to_string(),
            hash,
            id(),
            expires,
            now()
        ],
    )?;
    event(
        s,
        Some(run),
        Some(agent),
        "approval.requested",
        json!({"id":approval,"digest":hash}),
    )?;
    Ok((
        revision,
        Some(json!({"id":approval,"digest":hash,"action":action})),
    ))
}
