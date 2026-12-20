//! Optional procedure declarations are validated before approval and enforced in plans.
use super::*;

pub(super) fn validate(manifest: &Value) -> Result<()> {
    for (key, max) in [
        ("inputs", 16),
        ("outputs", 16),
        ("dependencies", 16),
        ("permissions", 16),
        ("attachments", 16),
    ] {
        if let Some(values) = manifest.get(key) {
            let values = values
                .as_array()
                .context("Expected a list in skill declaration")?;
            ensure!(
                values.len() <= max
                    && values
                        .iter()
                        .all(|v| v.as_str().is_some_and(|s| !s.trim().is_empty()
                            && s.len() <= 500
                            && !s.contains('\0'))),
                "Invalid skill declaration"
            );
        }
    }
    if let Some(tools) = manifest.get("allowed_tools") {
        let tools = tools.as_array().context("Invalid allowed tools")?;
        ensure!(
            !tools.is_empty()
                && tools.len() <= 16
                && tools
                    .iter()
                    .all(|v| v.as_str().is_some_and(|t| super::tools::NAMES.contains(&t))),
            "Invalid allowed tools"
        );
    }
    if let Some(limits) = manifest.get("limits") {
        let n = limits["max_steps"]
            .as_i64()
            .context("Missing skill step limit")?;
        ensure!((1..=8).contains(&n), "Invalid skill step limit");
    }
    Ok(())
}

pub(super) fn plan(body: &str, plan: &Plan) -> Result<()> {
    let manifest = validate_skill_body(body)?;
    if let Some(limit) = manifest["limits"]["max_steps"].as_u64() {
        ensure!(
            plan.steps.len() as u64 <= limit,
            "Skill step limit exceeded"
        );
    }
    if let Some(allowed) = manifest["allowed_tools"].as_array() {
        ensure!(
            plan.steps
                .iter()
                .all(|step| allowed.iter().any(|t| t == &step.tool)),
            "Plan exceeds skill tool scope"
        );
    }
    Ok(())
}

pub(super) fn attachments(s: &Store, agent: &str, skill: &str) -> Result<Vec<String>> {
    let body: String = s
        .conn
        .query_row(
            "SELECT body FROM asura_skills WHERE id=?1 AND agent_id=?2 AND status='approved'",
            params![skill, agent],
            |r| r.get(0),
        )
        .context("Select an approved skill for this agent")?;
    let manifest = validate_skill_body(&body)?;
    let ids: Vec<String> = serde_json::from_value(
        manifest
            .get("attachments")
            .cloned()
            .unwrap_or_else(|| json!([])),
    )?;
    Ok(ids)
}

pub(super) fn preview(s: &Store, v: &Value) -> Result<Value> {
    let sid = field(v, "id", 100)?;
    let (agent, name, revision, body, state): (String, String, i64, String, String) =
        s.conn.query_row(
            "SELECT agent_id,name,revision,body,status FROM asura_skills WHERE id=?1",
            [sid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
    let manifest = validate_skill_body(&body)?;
    let previous:Option<String>=s.conn.query_row("SELECT body FROM asura_skills WHERE agent_id=?1 AND name=?2 AND revision<?3 ORDER BY revision DESC LIMIT 1",params![agent,name,revision],|r|r.get(0)).optional()?;
    let diff = replacement_diff(previous.as_deref().unwrap_or(""), &body);
    Ok(
        json!({"id":sid,"revision":revision,"status":state,"manifest":manifest,"diff":diff,"sha256":digest(body.as_bytes())}),
    )
}
