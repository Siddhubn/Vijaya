use super::*;

pub(super) fn shared(s: &Store, v: &Value, op: &str) -> Result<Value> {
    match op {
        "shared-memory.list" => {
            let agent = field(v, "agent_id", 100)?;
            profile(s, agent)?;
            rows(s, "SELECT m.*,g.agent_id IS NOT NULL AS granted FROM asura_shared_memory m LEFT JOIN asura_shared_memory_grants g ON g.memory_id=m.id AND g.agent_id=?1 ORDER BY m.created_at DESC LIMIT 100", &[&agent])
        }
        "shared-memory.add" => {
            ensure!(v["confirm"] == true, "Review shared memory first");
            let body = field(v, "body", MAX_TEXT)?;
            let source = field(v, "source", 500)?;
            reject_secrets(body)?;
            reject_secrets(source)?;
            let expiry = if let Some(value) = v["expires_at"].as_str() {
                let date = chrono::DateTime::parse_from_rfc3339(value)?.with_timezone(&chrono::Utc);
                ensure!(date > chrono::Utc::now(), "Expiry must be in the future");
                Some(date.to_rfc3339())
            } else {
                None
            };
            let mid = id();
            s.conn.execute(
                "INSERT INTO asura_shared_memory VALUES (?1,?2,?3,?4,?5)",
                params![mid, body, source, expiry, now()],
            )?;
            event(s, None, None, "shared-memory.saved", json!({"id":mid}))?;
            Ok(json!({"id":mid}))
        }
        "shared-memory.grant" | "shared-memory.revoke" => {
            ensure!(v["confirm"] == true, "Confirm shared memory access");
            let mid = field(v, "id", 100)?;
            let agent = field(v, "agent_id", 100)?;
            profile(s, agent)?;
            let _: String = s.conn.query_row(
                "SELECT id FROM asura_shared_memory WHERE id=?1",
                [mid],
                |r| r.get(0),
            )?;
            if op == "shared-memory.grant" {
                s.conn.execute(
                    "INSERT OR IGNORE INTO asura_shared_memory_grants VALUES (?1,?2)",
                    params![mid, agent],
                )?;
            } else {
                s.conn.execute(
                    "DELETE FROM asura_shared_memory_grants WHERE memory_id=?1 AND agent_id=?2",
                    params![mid, agent],
                )?;
            }
            event(s, None, Some(agent), op, json!({"id":mid}))?;
            Ok(json!({"id":mid,"granted":op=="shared-memory.grant"}))
        }
        "shared-memory.forget" => {
            ensure!(v["confirm"] == true, "Confirm shared memory removal");
            let mid = field(v, "id", 100)?;
            ensure!(
                s.conn
                    .execute("DELETE FROM asura_shared_memory WHERE id=?1", [mid])?
                    == 1,
                "Memory not found"
            );
            event(s, None, None, "shared-memory.forgotten", json!({"id":mid}))?;
            Ok(json!({"forgotten":mid}))
        }
        _ => bail!("Unknown shared memory operation"),
    }
}

pub(super) fn skill_copy(s: &Store, v: &Value, op: &str) -> Result<Value> {
    ensure!(v["confirm"] == true, "Confirm procedure copy");
    let sid = field(v, "id", 100)?;
    let (owner, name, body): (String, String, String) = s.conn.query_row(
        "SELECT agent_id,name,body FROM asura_skills WHERE id=?1 AND status='approved'",
        [sid],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let agent = field(v, "agent_id", 100)?;
    if op == "skill.rollback" {
        ensure!(owner == agent, "Skill belongs to another agent");
    }
    let draft = skill(s, &json!({"agent_id":agent,"name":name,"body":body}))?;
    event(
        s,
        None,
        Some(agent),
        op,
        json!({"id":draft["id"],"source_id":sid}),
    )?;
    Ok(draft)
}

pub(super) fn audit(s: &Store, v: &Value) -> Result<Value> {
    let after = v["after"].as_i64().unwrap_or(0);
    let limit = v["limit"].as_i64().unwrap_or(100);
    ensure!(
        after >= 0 && (1..=500).contains(&limit),
        "Invalid audit cursor"
    );
    let page = rows(s,"SELECT seq,run_id,agent_id,kind,payload,created_at FROM asura_events WHERE seq>?1 ORDER BY seq LIMIT ?2",&[&after,&limit])?;
    let mut entries = Vec::new();
    let mut next = after;
    for row in page.as_array().context("Invalid audit page")? {
        let payload: Value =
            serde_json::from_str(row["payload"].as_str().unwrap_or("{}")).unwrap_or(Value::Null);
        let mut safe = serde_json::Map::new();
        for key in [
            "id",
            "sha256",
            "digest",
            "source_id",
            "resource_id",
            "artifact_id",
            "new_run",
        ] {
            if let Some(value) = payload[key].as_str() {
                if value.len() <= 100 && value.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
                    safe.insert(key.into(), json!(value));
                }
            }
        }
        for key in ["revision", "steps", "elapsed_ms"] {
            if let Some(n) = payload[key].as_u64() {
                safe.insert(key.into(), json!(n));
            }
        }
        next = row["seq"].as_i64().unwrap_or(next);
        entries.push(json!({"seq":next,"run_id":row["run_id"],"agent_id":row["agent_id"],"kind":row["kind"],"created_at":row["created_at"],"metadata":safe}));
    }
    Ok(json!({"entries":entries,"next":next,"redacted":true}))
}

// Fixtures use synthetic inputs only. Procedures never execute code.
pub(super) fn test_skill(manifest: &Value) -> Result<Value> {
    let Some(fixtures) = manifest.get("fixtures") else {
        return Ok(json!({"validation":"schema and tool allowlist","fixtures_run":0}));
    };
    let fixtures = fixtures.as_array().context("Invalid skill fixtures")?;
    ensure!(
        !fixtures.is_empty() && fixtures.len() <= 20,
        "Invalid fixture count"
    );
    for fixture in fixtures {
        ensure!(
            fixture.as_object().is_some_and(|o| o.len() == 3),
            "Invalid fixture"
        );
        let tool = field(fixture, "tool", 100)?;
        ensure!(
            manifest["required_tools"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == tool)),
            "Fixture tool not permitted"
        );
        if tool == "math.calculate" {
            let result = calculate(&fixture["args"])?;
            ensure!(
                result["value"]
                    .as_f64()
                    .zip(fixture["expected"].as_f64())
                    .is_some_and(|(a, b)| a == b),
                "Skill fixture result mismatch"
            );
        } else if ["fs.read_text", "fs.stat", "fs.checksum"].contains(&tool) {
            let text = fixture["args"]["text"]
                .as_str()
                .context("Synthetic fixture text required")?;
            ensure!(text.len() <= MAX_TEXT, "Fixture exceeds limit");
            let dir = tempfile::tempdir()?;
            fs::write(dir.path().join("fixture.txt"), text)?;
            let identity = root_identity(dir.path())?;
            let mut file = open_scoped(dir.path(), "fixture.txt", false, &identity)?;
            use std::io::Read;
            let mut bytes = Vec::new();
            file.by_ref()
                .take((MAX_TEXT + 1) as u64)
                .read_to_end(&mut bytes)?;
            ensure!(bytes.len() <= MAX_TEXT, "Fixture exceeds limit");
            let actual = match tool {
                "fs.read_text" => json!(String::from_utf8(bytes)?),
                "fs.stat" => json!(file.metadata()?.len()),
                _ => json!(digest(&bytes)),
            };
            ensure!(
                actual == fixture["expected"],
                "Skill fixture result mismatch"
            );
        } else {
            bail!("Tool has no isolated fixture adapter");
        }
    }
    Ok(json!({"validation":"deterministic fixtures","fixtures_run":fixtures.len()}))
}

pub(super) fn require_artifact(s: &Store, agent: &str, aid: &str) -> Result<()> {
    let _: String = s.conn.query_row(
        "SELECT id FROM asura_artifacts WHERE id=?1 AND (agent_id=?2 OR EXISTS(SELECT 1 FROM asura_artifact_grants g WHERE g.artifact_id=asura_artifacts.id AND g.agent_id=?2))",
        params![aid,agent],|r|r.get(0)).context("Artifact not granted to this agent")?;
    Ok(())
}
pub(super) fn artifact_access(s: &Store, v: &Value, op: &str) -> Result<Value> {
    let agent = field(v, "agent_id", 100)?;
    profile(s, agent)?;
    if op == "artifact.available" {
        return rows(s,"SELECT id,title,sha256,agent_id,created_at FROM asura_artifacts WHERE agent_id=?1 OR EXISTS(SELECT 1 FROM asura_artifact_grants g WHERE g.artifact_id=asura_artifacts.id AND g.agent_id=?1) ORDER BY created_at DESC LIMIT 100",&[&agent]);
    }
    ensure!(v["confirm"] == true, "Confirm artifact access");
    let aid = field(v, "id", 100)?;
    // Only the owner may share an artifact with another agent.
    let owner = field(v, "owner_id", 100)?;
    let _: String = s
        .conn
        .query_row(
            "SELECT id FROM asura_artifacts WHERE id=?1 AND agent_id=?2",
            params![aid, owner],
            |r| r.get(0),
        )
        .context("Artifact owner mismatch")?;
    if op == "artifact.grant" {
        s.conn.execute(
            "INSERT OR IGNORE INTO asura_artifact_grants VALUES (?1,?2)",
            params![aid, agent],
        )?;
    } else {
        s.conn.execute(
            "DELETE FROM asura_artifact_grants WHERE artifact_id=?1 AND agent_id=?2",
            params![aid, agent],
        )?;
    }
    event(s, None, Some(agent), op, json!({"artifact_id":aid}))?;
    Ok(json!({"id":aid,"granted":op=="artifact.grant"}))
}

pub(super) fn task_artifacts(s: &Store, run: &str) -> Result<Vec<String>> {
    let mut stmt=s.conn.prepare("SELECT a.artifact_id FROM asura_task_artifacts a JOIN asura_runs r ON r.task_id=a.task_id WHERE r.id=?1 ORDER BY a.artifact_id")?;
    let ids = stmt
        .query_map([run], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(ids)
}

pub(super) fn validate_criteria(c: &Value) -> Result<()> {
    let obj = c.as_object().context("Criteria must be an object")?;
    for (key, value) in obj {
        ensure!(
            ["required_text", "required_tools", "required_sha256"].contains(&key.as_str()),
            "Unknown criterion"
        );
        let arr = value.as_array().context("Criteria must be arrays")?;
        ensure!(arr.len() <= 16, "Too many criteria");
        for v in arr {
            let t = v.as_str().context("Invalid criterion")?;
            ensure!(!t.trim().is_empty() && t.len() <= 500, "Invalid criterion");
            if key == "required_tools" {
                ensure!(tools::NAMES.contains(&t), "Unknown tool");
            }
            if key == "required_sha256" {
                ensure!(
                    t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit()),
                    "Invalid checksum"
                );
            }
        }
    }
    Ok(())
}
pub(super) fn task_criteria(s: &Store, run: &str) -> Result<Value> {
    let raw:Option<String>=s.conn.query_row("SELECT c.criteria_json FROM asura_task_criteria c JOIN asura_runs r ON r.task_id=c.task_id WHERE r.id=?1",[run],|r|r.get(0)).optional()?;
    Ok(serde_json::from_str(raw.as_deref().unwrap_or("{}"))?)
}
pub(super) fn verify_criteria(c: &Value, report: &str, obs: &Value) -> Result<()> {
    validate_criteria(c)?;
    for t in c["required_text"].as_array().into_iter().flatten() {
        ensure!(
            report.contains(t.as_str().unwrap_or("")),
            "Required report text missing"
        );
    }
    for t in c["required_tools"].as_array().into_iter().flatten() {
        ensure!(
            obs.as_array()
                .is_some_and(|a| a.iter().any(|o| o["tool"] == *t)),
            "Required tool observation missing"
        );
    }
    for t in c["required_sha256"].as_array().into_iter().flatten() {
        ensure!(
            obs.as_array().is_some_and(|a| a
                .iter()
                .any(|o| o["result"]["sha256"] == *t || o["result"]["source_sha256"] == *t)),
            "Required source checksum missing"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn skill_filesystem_fixtures_verify_expected_results() {
        let manifest = json!({"required_tools":["fs.read_text","fs.stat","fs.checksum"],"fixtures":[
            {"tool":"fs.read_text","args":{"text":"hello"},"expected":"hello"},
            {"tool":"fs.stat","args":{"text":"hello"},"expected":5},
            {"tool":"fs.checksum","args":{"text":"hello"},"expected":digest(b"hello")}
        ]});
        assert_eq!(test_skill(&manifest).unwrap()["fixtures_run"], 3);
        let mut invalid = manifest;
        invalid["fixtures"][0]["expected"] = json!("wrong");
        assert!(test_skill(&invalid).is_err());
    }
    #[test]
    fn criteria_require_observed_evidence() {
        let c = json!({"required_text":["Summary"],"required_tools":["fs.read_text"],"required_sha256":["a".repeat(64)]});
        let obs = json!([{"tool":"fs.read_text","result":{"sha256":"a".repeat(64)}}]);
        assert!(verify_criteria(&c, "Summary", &obs).is_ok());
        assert!(verify_criteria(&c, "Summary", &json!([])).is_err());
        assert!(verify_criteria(&c, "Other", &obs).is_err());
        assert!(validate_criteria(&json!({"required_tools":["shell"]})).is_err());
    }
}

pub(super) fn mention_context(
    s: &Store,
    root: &PortableRoot,
    agent: &str,
    mentions: &Value,
) -> Result<Value> {
    let list = mentions.as_array().context("Mentions must be an array")?;
    ensure!(list.len() <= 8, "Too many mentions");
    let mut context = Vec::new();
    for m in list {
        ensure!(
            m.as_object().is_some_and(|o| o.len() == 2),
            "Invalid mention"
        );
        let id = field(m, "id", 100)?;
        match field(m, "type", 20)? {
            "artifact" => {
                require_artifact(s, agent, id)?;
                let (text, hash) = artifact_content(s, root, id)?;
                context.push(json!({"type":"artifact","id":id,"sha256":hash,"text":text.chars().take(1500).collect::<String>()}));
            }
            "document" => {
                let _:String=s.conn.query_row("SELECT document_id FROM asura_knowledge WHERE agent_id=?1 AND document_id=?2 AND revoked=0",params![agent,id],|r|r.get(0)).context("Document not granted")?;
                let chunk:Option<String>=s.conn.query_row("SELECT content FROM chunks WHERE document_id=?1 ORDER BY chunk_index LIMIT 1",[id],|r|r.get(0)).optional()?;
                context.push(json!({"type":"document","id":id,"text":chunk.unwrap_or_default().chars().take(1500).collect::<String>()}));
            }
            "agent" => {
                ensure!(id != agent, "Select another agent");
                let (name, description): (String, String) = s
                    .conn
                    .query_row(
                        "SELECT name,description FROM asura_agents WHERE id=?1 AND status='active'",
                        [id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .context("Active agent not found")?;
                context.push(json!({"type":"agent","id":id,"name":name,"description":description}));
            }
            "skill" => {
                let (name,revision,body):(String,i64,String)=s.conn.query_row(
                    "SELECT name,revision,body FROM asura_skills WHERE id=?1 AND agent_id=?2 AND status='approved'",
                    params![id,agent],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).context("Approved skill not available")?;
                context.push(json!({"type":"skill","id":id,"name":name,"revision":revision,"instructions":body.chars().take(1500).collect::<String>()}));
            }
            "routine" => {
                let (name,objective):(String,String)=s.conn.query_row(
                    "SELECT name,objective FROM asura_routines WHERE id=?1 AND agent_id=?2 AND deleted_at IS NULL",
                    params![id,agent],|r|Ok((r.get(0)?,r.get(1)?))).context("Routine not available")?;
                context.push(json!({"type":"routine","id":id,"name":name,"objective":objective.chars().take(1500).collect::<String>()}));
            }
            _ => bail!("Unknown mention type"),
        }
    }
    Ok(json!(context))
}
