//! Local Asuras application services. Model output never grants capabilities.
use crate::{
    hardware, registry,
    runtime::Runtime,
    storage::PortableRoot,
    store::{id, now, Store},
};
use anyhow::{bail, ensure, Context, Result};
use rusqlite::{params, types::ValueRef, OptionalExtension, ToSql};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

mod artifacts;
mod broker;
mod budget;
mod controls;
mod custom_tools;
mod diagnostics;
mod effects;
mod engine;
mod evaluation;
mod github;
mod mcp;
mod policy;
mod workspace;
use effects::*;
pub use engine::execute;
use engine::*;
use workspace::*;
mod notifications;
mod pages;
mod portable_workspace;
mod sandbox;
mod schedule;
mod skill_review;
mod starter_skills;
mod suggestions;
mod templates;
mod tools;
pub mod vault;
mod web;
#[cfg(windows)]
mod windows;
const MAX_TEXT: usize = 64 * 1024;
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn field<'a>(v: &'a Value, key: &str, max: usize) -> Result<&'a str> {
    let s = v[key].as_str().with_context(|| format!("Missing {key}"))?;
    ensure!(
        !s.trim().is_empty() && s.len() <= max && !s.contains('\0'),
        "Invalid {key}"
    );
    Ok(s)
}
fn rows(s: &Store, sql: &str, args: &[&dyn ToSql]) -> Result<Value> {
    let mut stmt = s.conn.prepare(sql)?;
    let names: Vec<String> = stmt.column_names().iter().map(|x| x.to_string()).collect();
    let mut cursor = stmt.query(args)?;
    let mut result = Vec::new();
    while let Some(row) = cursor.next()? {
        let mut obj = serde_json::Map::new();
        for (i, name) in names.iter().enumerate() {
            let value = match row.get_ref(i)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(n) => json!(n),
                ValueRef::Real(n) => json!(n),
                ValueRef::Text(b) => json!(String::from_utf8_lossy(b)),
                ValueRef::Blob(_) => Value::Null,
            };
            obj.insert(name.clone(), value);
        }
        result.push(Value::Object(obj));
    }
    Ok(json!(result))
}
fn event(
    s: &Store,
    run: Option<&str>,
    agent: Option<&str>,
    kind: &str,
    payload: Value,
) -> Result<()> {
    s.conn.execute(
        "INSERT INTO asura_events(run_id,agent_id,kind,payload,created_at) VALUES (?1,?2,?3,?4,?5)",
        params![run, agent, kind, payload.to_string(), now()],
    )?;
    Ok(())
}
pub fn run_events(root: &PortableRoot, run: &str, after: i64) -> Result<Value> {
    ensure!(after >= 0, "Invalid event cursor");
    let s = Store::open(root)?;
    require(&s)?;
    let _: String = s
        .conn
        .query_row("SELECT id FROM asura_runs WHERE id=?1", [run], |r| r.get(0))
        .context("Run not found")?;
    rows(&s, "SELECT seq,run_id,kind,payload,created_at FROM asura_events WHERE run_id=?1 AND seq>?2 ORDER BY seq LIMIT 100", &[&run, &after])
}
pub fn enabled(s: &Store) -> Result<bool> {
    Ok(s.setting("asuras.enabled")?.as_deref() == Some("true"))
}
fn require(s: &Store) -> Result<()> {
    ensure!(enabled(s)?, "Asuras is disabled. Enable it first.");
    Ok(())
}
fn host(root: &PortableRoot) -> String {
    hardware::scan(root).fingerprint
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub brief: String,
    pub language: String,
    pub tone: String,
    pub boundaries: String,
    pub model_mode: String,
    pub variant_id: Option<String>,
    pub starters: Vec<String>,
    pub color: String,
    pub avatar: String,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            brief: String::new(),
            language: "English".into(),
            tone: "Clear".into(),
            boundaries: String::new(),
            model_mode: "inherit".into(),
            variant_id: None,
            starters: vec![],
            color: "red".into(),
            avatar: "spark".into(),
        }
    }
}
fn profile(s: &Store, agent: &str) -> Result<(i64, Profile)> {
    let (rev,raw):(i64,String)=s.conn.query_row("SELECT a.revision,p.profile_json FROM asura_agents a JOIN asura_profiles p ON p.agent_id=a.id AND p.revision=a.revision WHERE a.id=?1 AND a.status='active'",[agent],|r|Ok((r.get(0)?,r.get(1)?))).context("Active Asura not found")?;
    Ok((rev, serde_json::from_str(&raw)?))
}
fn validate_profile(s: &Store, p: &Profile) -> Result<()> {
    ensure!(
        !p.brief.trim().is_empty()
            && p.brief.len() <= 16000
            && p.boundaries.len() <= 8000
            && p.language.len() <= 100
            && p.tone.len() <= 100
            && p.color.len() <= 40
            && p.starters.len() <= 10
            && p.starters.iter().all(|x| x.len() <= 500),
        "Invalid profile"
    );
    ensure!(
        ["spark", "compass", "eye", "code", "shield", "pen", "clock", "chart"]
            .contains(&p.avatar.as_str()),
        "Invalid avatar"
    );
    ensure!(
        ["inherit", "pinned", "auto"].contains(&p.model_mode.as_str()),
        "Invalid model mode"
    );
    if p.model_mode == "pinned" {
        registry::get(
            s,
            p.variant_id
                .as_deref()
                .context("Select an installed model")?,
        )?;
    }
    Ok(())
}
fn create_agent(s: &Store, v: &Value) -> Result<Value> {
    let name = field(v, "name", 100)?;
    let p: Profile = serde_json::from_value(v.get("profile").cloned().unwrap_or_else(
        || json!({"brief":v["brief"].as_str().unwrap_or("Assist with local tasks.")}),
    ))?;
    validate_profile(s, &p)?;
    let agent = id();
    let t = now();
    let tx = s.conn.unchecked_transaction()?;
    let primary: i64 = tx.query_row(
        "SELECT count(*) FROM asura_agents WHERE status='active' AND is_primary=1",
        [],
        |r| r.get(0),
    )?;
    tx.execute(
        "INSERT INTO asura_agents VALUES (?1,?2,?3,?4,'active',?5,1,?6,?6)",
        params![
            agent,
            name,
            v["description"].as_str().unwrap_or(""),
            p.avatar,
            primary == 0,
            t
        ],
    )?;
    tx.execute(
        "INSERT INTO asura_profiles VALUES (?1,1,?2,?3)",
        params![agent, serde_json::to_string(&p)?, t],
    )?;
    tx.commit()?;
    event(
        s,
        None,
        Some(&agent),
        "agent.created",
        json!({"revision":1}),
    )?;
    Ok(json!({"id":agent,"revision":1}))
}
fn update_agent(s: &Store, v: &Value) -> Result<Value> {
    let agent = field(v, "id", 100)?;
    let (rev, old) = profile(s, agent)?;
    ensure!(
        v["revision"].as_i64() == Some(rev),
        "Stale profile revision"
    );
    let p: Profile = if let Some(x) = v.get("profile") {
        serde_json::from_value(x.clone())?
    } else {
        old
    };
    validate_profile(s, &p)?;
    let name = field(v, "name", 100)?;
    let tx = s.conn.unchecked_transaction()?;
    ensure!(tx.execute("UPDATE asura_agents SET name=?1,description=?2,avatar=?3,revision=revision+1,updated_at=?4 WHERE id=?5 AND revision=?6",params![name,v["description"].as_str().unwrap_or(""),p.avatar,now(),agent,rev])?==1,"Stale profile revision");
    tx.execute(
        "INSERT INTO asura_profiles VALUES (?1,?2,?3,?4)",
        params![agent, rev + 1, serde_json::to_string(&p)?, now()],
    )?;
    tx.commit()?;
    event(
        s,
        None,
        Some(agent),
        "agent.updated",
        json!({"revision":rev+1}),
    )?;
    Ok(json!({"id":agent,"revision":rev+1}))
}
fn lifecycle(s: &Store, v: &Value, op: &str) -> Result<Value> {
    let agent = field(v, "id", 100)?;
    let tx = s.conn.unchecked_transaction()?;
    let (rev, status): (i64, String) = tx
        .query_row(
            "SELECT revision,status FROM asura_agents WHERE id=?1",
            [agent],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .context("Asura not found")?;
    ensure!(
        v["revision"].as_i64() == Some(rev),
        "Stale profile revision"
    );
    match op {
        "primary" => {
            ensure!(status == "active", "Asura archived");
            tx.execute(
                "UPDATE asura_agents SET is_primary=0 WHERE is_primary=1",
                [],
            )?;
            tx.execute("UPDATE asura_agents SET is_primary=1 WHERE id=?1", [agent])?;
        }
        "archive" => {
            ensure!(status == "active", "Already archived");
            tx.execute(
                "UPDATE asura_agents SET status='archived',is_primary=0 WHERE id=?1",
                [agent],
            )?;
            tx.execute(
                "UPDATE asura_routines SET enabled=0 WHERE agent_id=?1",
                [agent],
            )?;
        }
        "restore" => {
            tx.execute(
                "UPDATE asura_agents SET status='active' WHERE id=?1",
                [agent],
            )?;
        }
        _ => bail!("Unknown operation"),
    }
    tx.execute(
        "UPDATE asura_agents SET revision=revision+1,updated_at=?1 WHERE id=?2",
        params![now(), agent],
    )?;
    tx.execute("INSERT INTO asura_profiles SELECT agent_id,?1,profile_json,?2 FROM asura_profiles WHERE agent_id=?3 AND revision=?4",params![rev+1,now(),agent,rev])?;
    tx.commit()?;
    event(s, None, Some(agent), op, json!({"revision":rev+1}))?;
    Ok(json!({"id":agent,"revision":rev+1}))
}
fn submit(s: &Store, v: &Value, parent: Option<&str>) -> Result<Value> {
    let agent = field(v, "agent_id", 100)?;
    let (rev, _) = profile(s, agent)?;
    let objective = field(v, "objective", 16000)?;
    let key = v["idempotency_key"].as_str();
    if let Some(k) = key {
        ensure!(!k.is_empty() && k.len() <= 200, "Invalid idempotency key");
    }
    let resources: Vec<String> =
        serde_json::from_value(v.get("resources").cloned().unwrap_or_else(|| json!([])))?;
    ensure!(resources.len() <= 16, "Too many resources");
    for rid in &resources {
        let _: String = s
            .conn
            .query_row(
                "SELECT id FROM asura_resources WHERE id=?1 AND agent_id=?2 AND revoked=0",
                params![rid, agent],
                |r| r.get(0),
            )
            .context("Resource not granted")?;
    }
    let delegates: Vec<String> =
        serde_json::from_value(v.get("delegates").cloned().unwrap_or_else(|| json!([])))?;
    ensure!(delegates.len() <= 3, "Too many delegates");
    for d in &delegates {
        ensure!(d != agent, "Cannot delegate to self");
        profile(s, d)?;
    }
    let urls: Vec<String> =
        serde_json::from_value(v.get("urls").cloned().unwrap_or_else(|| json!([])))?;
    ensure!(urls.len() <= 8, "Too many web URLs");
    if !urls.is_empty() {
        ensure!(
            v["web_confirm"] == true && s.setting("asuras.network")?.as_deref() == Some("true"),
            "Explicit online consent required"
        );
        for url in &urls {
            web::url(url)?;
        }
    }
    let mut documents: Vec<String> =
        serde_json::from_value(v.get("documents").cloned().unwrap_or_else(|| json!([])))?;
    if let Some(skill) = v["skill_id"].as_str() {
        for doc in skill_review::attachments(s, agent, skill)? {
            if !documents.contains(&doc) {
                documents.push(doc);
            }
        }
    }
    ensure!(documents.len() <= 16, "Too many documents");
    for doc in &documents {
        let _:String=s.conn.query_row("SELECT document_id FROM asura_knowledge WHERE agent_id=?1 AND document_id=?2 AND revoked=0",params![agent,doc],|r|r.get(0)).context("Document not granted")?;
    }
    let artifacts: Vec<String> =
        serde_json::from_value(v.get("artifacts").cloned().unwrap_or_else(|| json!([])))?;
    ensure!(artifacts.len() <= 16, "Too many artifacts");
    for aid in &artifacts {
        controls::require_artifact(s, agent, aid)?;
    }
    let skill_id = v["skill_id"].as_str();
    if let Some(skill) = skill_id {
        let _: String = s
            .conn
            .query_row(
                "SELECT id FROM asura_skills WHERE id=?1 AND agent_id=?2 AND status='approved'",
                params![skill, agent],
                |r| r.get(0),
            )
            .context("Select an approved skill for this agent")?;
    }
    let custom_tools: Vec<String> =
        serde_json::from_value(v.get("custom_tools").cloned().unwrap_or_else(|| json!([])))?;
    custom_tools::selected(s, agent, &custom_tools)?;
    let criteria = v.get("criteria").cloned().unwrap_or_else(|| json!({}));
    controls::validate_criteria(&criteria)?;
    let format = v["format"].as_str().unwrap_or("markdown");
    ensure!(report_extension(format).is_some(), "Invalid output format");
    let mode = v["mode"].as_str().unwrap_or("live");
    ensure!(
        ["live", "plan", "dry_run"].contains(&mode),
        "Invalid task mode"
    );
    let mut request_identity = json!({"agent":agent,"objective":objective,"parent":parent,"resources":resources,"delegates":delegates,"urls":urls,"documents":documents,"skill":skill_id,"mode":mode,"format":format,"artifacts":artifacts,"criteria":criteria});
    if !custom_tools.is_empty() {
        request_identity["custom_tools"] = json!(custom_tools);
    }
    let hash = digest(&serde_json::to_vec(&request_identity)?);
    if let Some(k) = key {
        let old:Option<(String,String)>=s.conn.query_row("SELECT t.request_digest,r.id FROM asura_tasks t JOIN asura_runs r ON r.task_id=t.id WHERE t.request_key=?1 AND r.parent_id IS ?2 LIMIT 1",params![k,parent],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
        if let Some((h, run)) = old {
            let legacy_matches = if format == "markdown"
                && artifacts.is_empty()
                && custom_tools.is_empty()
                && criteria == json!({})
            {
                let legacy = digest(&serde_json::to_vec(
                    &json!({"agent":agent,"objective":objective,"parent":parent,"resources":resources,"delegates":delegates,"urls":urls,"documents":documents,"skill":skill_id,"mode":mode}),
                )?);
                let legacy_run: bool = s.conn.query_row("SELECT NOT EXISTS(SELECT 1 FROM asura_task_outputs o JOIN asura_runs r ON r.task_id=o.task_id WHERE r.id=?1)",[&run],|r|r.get(0))?;
                legacy_run && h == legacy
            } else {
                false
            };
            ensure!(
                h == hash || legacy_matches,
                "Idempotency key conflicts with another request"
            );
            return Ok(json!({"run_id":run,"existing":true}));
        }
    }
    let task = id();
    let run = id();
    let t = now();
    let tx = s.conn.unchecked_transaction()?;
    if let Some(parent) = parent {
        ensure_running(s, parent)?;
    }
    tx.execute(
        "INSERT INTO asura_tasks VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
        params![
            task,
            agent,
            objective,
            key,
            hash,
            serde_json::to_string(&resources)?,
            serde_json::to_string(&delegates)?,
            serde_json::to_string(&urls)?,
            serde_json::to_string(&documents)?,
            skill_id,
            mode,
            t
        ],
    )?;
    tx.execute(
        "INSERT INTO asura_task_outputs VALUES (?1,?2)",
        params![task, format],
    )?;
    tx.execute(
        "INSERT INTO asura_task_criteria VALUES (?1,?2)",
        params![task, criteria.to_string()],
    )?;
    for tid in &custom_tools {
        tx.execute(
            "INSERT INTO asura_task_custom_tools VALUES (?1,?2)",
            params![task, tid],
        )?;
    }
    for aid in &artifacts {
        tx.execute(
            "INSERT INTO asura_task_artifacts VALUES (?1,?2)",
            params![task, aid],
        )?;
    }
    tx.execute("INSERT INTO asura_runs(id,task_id,parent_id,profile_revision,status,model,steps,created_at,updated_at,error) VALUES (?1,?2,?3,?4,'queued',NULL,0,?5,?5,NULL)",params![run,task,parent,rev,t])?;
    tx.execute("INSERT INTO asura_events(run_id,agent_id,kind,payload,created_at) VALUES (?1,?2,'queued','{}',?3)",params![run,agent,t])?;
    tx.commit()?;
    Ok(json!({"task_id":task,"run_id":run,"status":"queued"}))
}
fn lock_run(root: &PortableRoot, run: &str) -> Result<fs::File> {
    ensure!(uuid::Uuid::parse_str(run).is_ok(), "Invalid run ID");
    let dir = root.path.join("state/asura-locks");
    fs::create_dir_all(&dir)?;
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(run))?;
    file.try_lock()
        .map_err(|_| anyhow::anyhow!("Run is already executing"))?;
    Ok(file)
}

/// Recover only runs whose OS lock is no longer held by another process.
pub fn recover_abandoned(root: &PortableRoot) -> Result<Value> {
    let s = Store::open(root)?;
    let mut stmt = s.conn.prepare("SELECT r.id FROM asura_runs r WHERE r.status IN ('preparing','planning','running','verifying') OR EXISTS (SELECT 1 FROM asura_effects e WHERE e.run_id=r.id AND e.state='dispatched')")?;
    let runs = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    drop(stmt);
    let mut recovered = Vec::new();
    let mut uncertain = 0;
    for run in runs {
        let Ok(_lock) = lock_run(root, &run) else {
            continue;
        };
        let tx = s.conn.unchecked_transaction()?;
        let changed = tx.execute("UPDATE asura_runs SET status='interrupted',error='Previous execution stopped; review before retry',updated_at=?1 WHERE id=?2 AND status IN ('preparing','planning','running','verifying')",params![now(),run])?;
        let effects = tx.execute(
            "UPDATE asura_effects SET state='uncertain' WHERE run_id=?1 AND state='dispatched'",
            [&run],
        )?;
        uncertain += effects;
        if changed == 1 || effects > 0 {
            event(
                &s,
                Some(&run),
                None,
                "interrupted",
                json!({"reason":"abandoned_lock"}),
            )?;
        }
        if changed == 1 {
            recovered.push(run);
        }
        tx.commit()?;
    }
    Ok(json!({"recovered":recovered,"uncertain_effects":uncertain}))
}
fn transition(s: &Store, run: &str, from: &str, to: &str, error: Option<&str>) -> Result<()> {
    let n = s.conn.execute(
        "UPDATE asura_runs SET status=?1,error=?2,updated_at=?3 WHERE id=?4 AND status=?5",
        params![to, error, now(), run, from],
    )?;
    ensure!(n == 1, "Run state changed");
    event(s, Some(run), None, to, json!({"error":error}))?;
    Ok(())
}
fn reject_secrets(text: &str) -> Result<()> {
    let lower = text.to_ascii_lowercase();
    ensure!(
        ![
            "private key-----",
            "ghp_",
            "github_pat_",
            "sk-",
            "aws_secret_access_key",
            "password=",
            "api_key=",
            "authorization: bearer "
        ]
        .iter()
        .any(|p| lower.contains(p)),
        "Possible credential detected; remove it before saving memory"
    );
    Ok(())
}
fn memory(s: &Store, v: &Value) -> Result<Value> {
    let agent = field(v, "agent_id", 100)?;
    profile(s, agent)?;
    let body = field(v, "body", MAX_TEXT)?;
    let source = field(v, "source", 500)?;
    reject_secrets(body)?;
    reject_secrets(source)?;
    ensure!(v["confirm"] == true, "Review memory before saving");
    let mid = id();
    let expiry = if let Some(value) = v["expires_at"].as_str() {
        let t = chrono::DateTime::parse_from_rfc3339(value)?.with_timezone(&chrono::Utc);
        ensure!(t > chrono::Utc::now(), "Expiry must be in the future");
        Some(t.to_rfc3339())
    } else {
        None
    };
    s.conn.execute("INSERT INTO asura_memory(id,agent_id,body,source,status,expires_at,created_at) VALUES (?1,?2,?3,?4,'approved',?5,?6)",params![mid,agent,body,source,expiry,now()])?;
    event(s, None, Some(agent), "memory.saved", json!({"id":mid}))?;
    Ok(json!({"id":mid}))
}
fn skill(s: &Store, v: &Value) -> Result<Value> {
    let agent = field(v, "agent_id", 100)?;
    profile(s, agent)?;
    let name = field(v, "name", 100)?;
    let body = field(v, "body", MAX_TEXT)?;
    reject_secrets(name)?;
    reject_secrets(body)?;
    let rev: i64 = s.conn.query_row(
        "SELECT coalesce(max(revision),0)+1 FROM asura_skills WHERE agent_id=?1 AND name=?2",
        params![agent, name],
        |r| r.get(0),
    )?;
    let sid = id();
    s.conn.execute("INSERT INTO asura_skills(id,agent_id,name,revision,body,status,created_at) VALUES (?1,?2,?3,?4,?5,'draft',?6)",params![sid,agent,name,rev,body,now()])?;
    Ok(json!({"id":sid,"revision":rev,"status":"draft"}))
}
fn skill_from_run(s: &Store, v: &Value) -> Result<Value> {
    ensure!(v["confirm"] == true, "Review skill draft first");
    let run = field(v, "run_id", 100)?;
    let name = field(v, "name", 100)?;
    let (agent,objective,plan):(String,String,String)=s.conn.query_row(
        "SELECT t.agent_id,t.objective,p.plan_json FROM asura_runs r JOIN asura_tasks t ON t.id=r.task_id JOIN asura_plans p ON p.run_id=r.id WHERE r.id=?1 AND r.status='succeeded'",
        [run],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).context("Select a successful run")?;
    // Only the goal and tool names are retained. Resource IDs and observations
    // remain in the original run and cannot become implicit grants.
    let p: Plan = serde_json::from_str(&plan)?;
    let tools: Vec<_> = p.steps.iter().map(|s| s.tool.clone()).collect();
    let body = json!({"schema":"asuras.skill/v1","instructions":objective,"required_tools":tools})
        .to_string();
    let result = skill(s, &json!({"agent_id":agent,"name":name,"body":body}))?;
    s.conn.execute(
        "UPDATE asura_skills SET source_run=?1 WHERE id=?2",
        params![run, result["id"].as_str()],
    )?;
    Ok(result)
}
fn validate_skill_body(body: &str) -> Result<Value> {
    ensure!(
        !body.trim().is_empty() && body.len() <= MAX_TEXT,
        "Invalid procedure"
    );
    if body.trim_start().starts_with('{') {
        let manifest: Value = serde_json::from_str(body)?;
        ensure!(
            manifest["schema"] == "asuras.skill/v1",
            "Unknown skill schema"
        );
        field(&manifest, "instructions", 16000)?;
        let tools = manifest["required_tools"]
            .as_array()
            .context("Missing required tools")?;
        ensure!(
            tools.len() <= 8
                && tools
                    .iter()
                    .all(|t| t.as_str().is_some_and(|name| tools::NAMES.contains(&name))),
            "Unknown skill tool"
        );
        skill_review::validate(&manifest)?;
        Ok(manifest)
    } else {
        Ok(json!({"schema":"asuras.skill/v1","instructions":body,"required_tools":[]}))
    }
}
fn memory_review(s: &Store, v: &Value, op: &str) -> Result<Value> {
    let mid = field(v, "id", 100)?;
    let (agent, source, status, expiry): (String, String, String, Option<String>) =
        s.conn.query_row(
            "SELECT agent_id,source,status,expires_at FROM asura_memory WHERE id=?1",
            [mid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
    ensure!(v["confirm"] == true, "Review memory change first");
    match op {
        "memory.approve" | "memory.reject" => {
            ensure!(status == "suggested", "Memory is not a suggestion");
            s.conn.execute(
                "UPDATE asura_memory SET status=?1 WHERE id=?2",
                params![
                    if op == "memory.approve" {
                        "approved"
                    } else {
                        "rejected"
                    },
                    mid
                ],
            )?;
        }
        "memory.correct" => {
            ensure!(
                status == "approved",
                "Only approved memory can be corrected"
            );
            let replacement = field(v, "body", MAX_TEXT)?;
            reject_secrets(replacement)?;
            let tx = s.conn.unchecked_transaction()?;
            tx.execute(
                "UPDATE asura_memory SET status='superseded' WHERE id=?1",
                [mid],
            )?;
            let replacement_id = id();
            tx.execute("INSERT INTO asura_memory(id,agent_id,body,source,status,created_at,supersedes,expires_at) VALUES (?1,?2,?3,?4,'approved',?5,?6,?7)",params![replacement_id,agent,replacement,source,now(),mid,expiry])?;
            tx.commit()?;
            event(
                s,
                None,
                Some(&agent),
                "memory.corrected",
                json!({"id":replacement_id,"supersedes":mid}),
            )?;
            return Ok(json!({"ok":true,"id":replacement_id}));
        }
        _ => bail!("Unknown memory operation"),
    }
    event(s, None, Some(&agent), op, json!({"id":mid}))?;
    Ok(json!({"ok":true}))
}
fn routine(s: &Store, v: &Value) -> Result<Value> {
    let agent = field(v, "agent_id", 100)?;
    profile(s, agent)?;
    let name = field(v, "name", 100)?;
    let objective = field(v, "objective", 16000)?;
    let kind = field(v, "kind", 20)?;
    ensure!(
        ["interval", "once", "file", "cron"].contains(&kind),
        "Unsupported trigger"
    );
    let seconds = v["interval_seconds"].as_i64().unwrap_or(60);
    ensure!((30..=31_536_000).contains(&seconds), "Invalid interval");
    let rid = v["resource_id"].as_str();
    if kind == "file" {
        let _: String = s
            .conn
            .query_row(
                "SELECT id FROM asura_resources WHERE id=?1 AND agent_id=?2 AND revoked=0",
                params![rid, agent],
                |r| r.get(0),
            )
            .context("Select a granted directory")?;
    }
    let zone = v["timezone"].as_str().unwrap_or("UTC");
    let expression = v["schedule"].as_str();
    let timestamp = chrono::Utc::now().timestamp();
    let due = if kind == "cron" {
        schedule::next(
            expression.context("Cron expression required")?,
            zone,
            timestamp,
        )?
    } else if kind == "once" {
        v["due_at"].as_i64().unwrap_or(timestamp + seconds)
    } else {
        timestamp + seconds
    };
    ensure!(due > timestamp, "Schedule must be in the future");
    let skill = v["skill_id"].as_str();
    if let Some(skill) = skill {
        let _: String = s
            .conn
            .query_row(
                "SELECT id FROM asura_skills WHERE id=?1 AND agent_id=?2 AND status='approved'",
                params![skill, agent],
                |r| r.get(0),
            )
            .context("Select an approved skill for this agent")?;
    }
    let limit = v["daily_limit"].as_i64().unwrap_or(10);
    ensure!((1..=100).contains(&limit), "Invalid daily limit");
    let format = v["format"].as_str().unwrap_or("markdown");
    ensure!(report_extension(format).is_some(), "Invalid output format");
    let id_ = id();
    s.conn.execute("INSERT INTO asura_routines(id,agent_id,name,objective,kind,interval_seconds,resource_id,enabled,next_due,last_digest,created_at,schedule,timezone) VALUES (?1,?2,?3,?4,?5,?6,?7,0,?8,NULL,?9,?10,?11)",params![id_,agent,name,objective,kind,seconds,rid,due,now(),expression,zone])?;
    s.conn.execute(
        "UPDATE asura_routines SET skill_id=?1,daily_limit=?2,output_format=?3 WHERE id=?4",
        params![skill, limit, format, id_],
    )?;
    Ok(json!({"id":id_,"enabled":false,"next_due":due}))
}
fn edit_routine(s: &Store, v: &Value, delete: bool) -> Result<Value> {
    let rid = field(v, "id", 100)?;
    let revision = v["expected_revision"]
        .as_i64()
        .context("Expected routine revision")?;
    ensure!(v["confirm"] == true, "Review the routine change first");
    let tx = s.conn.unchecked_transaction()?;
    let agent: String = tx.query_row(
        "SELECT agent_id FROM asura_routines WHERE id=?1 AND revision=?2 AND deleted_at IS NULL",
        params![rid, revision], |r| r.get(0)
    ).context("Routine changed or was deleted")?;
    profile(s, &agent)?;
    if delete {
        tx.execute(
            "UPDATE asura_routines SET enabled=0,deleted_at=?1,revision=revision+1 WHERE id=?2",
            params![now(), rid],
        )?;
    } else {
        let mut draft = v.clone();
        draft["agent_id"] = json!(agent);
        let created = routine(s, &draft)?;
        let temporary = created["id"].as_str().context("Missing routine draft")?;
        tx.execute("UPDATE asura_routines SET (name,objective,kind,interval_seconds,resource_id,next_due,schedule,timezone,skill_id,daily_limit,output_format)=(SELECT name,objective,kind,interval_seconds,resource_id,next_due,schedule,timezone,skill_id,daily_limit,output_format FROM asura_routines WHERE id=?1),enabled=0,last_digest=NULL,revision=revision+1 WHERE id=?2",
            params![temporary,rid])?;
        tx.execute("DELETE FROM asura_routines WHERE id=?1", [temporary])?;
    }
    tx.commit()?;
    event(
        s,
        None,
        Some(&agent),
        if delete {
            "routine.deleted"
        } else {
            "routine.edited"
        },
        json!({"id":rid,"revision":revision+1}),
    )?;
    Ok(json!({"id":rid,"revision":revision+1,"enabled":false,"deleted":delete}))
}
fn deletion_preview(s: &Store, agent: &str) -> Result<Value> {
    let (revision, status): (i64, String) = s
        .conn
        .query_row(
            "SELECT revision,status FROM asura_agents WHERE id=?1",
            [agent],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .context("Agent not found")?;
    ensure!(status == "archived", "Archive the agent before deleting it");
    let mut counts = serde_json::Map::new();
    for (label, sql) in [
        (
            "threads",
            "SELECT count(*) FROM asura_threads WHERE agent_id=?1",
        ),
        (
            "tasks",
            "SELECT count(*) FROM asura_tasks WHERE agent_id=?1",
        ),
        (
            "memory",
            "SELECT count(*) FROM asura_memory WHERE agent_id=?1",
        ),
        (
            "skills",
            "SELECT count(*) FROM asura_skills WHERE agent_id=?1",
        ),
        (
            "custom_tools",
            "SELECT count(*) FROM asura_custom_tools WHERE agent_id=?1",
        ),
        (
            "routines",
            "SELECT count(*) FROM asura_routines WHERE agent_id=?1",
        ),
        (
            "artifacts",
            "SELECT count(*) FROM asura_artifacts WHERE agent_id=?1",
        ),
        (
            "pages",
            "SELECT count(*) FROM asura_pages WHERE agent_id=?1",
        ),
        (
            "resources",
            "SELECT count(*) FROM asura_resources WHERE agent_id=?1",
        ),
    ] {
        let n: i64 = s.conn.query_row(sql, [agent], |r| r.get(0))?;
        counts.insert(label.into(), json!(n));
    }
    let preview = json!({"agent_id":agent,"revision":revision,"counts":counts,"backups_unchanged":true,"workspace_files_preserved":true});
    Ok(json!({"preview":preview,"token":digest(&serde_json::to_vec(&preview)?)}))
}
fn delete_agent(s: &Store, root: &PortableRoot, v: &Value) -> Result<Value> {
    let agent = field(v, "id", 100)?;
    ensure!(v["confirm"] == true, "Confirm permanent deletion");
    let tx = s.conn.unchecked_transaction()?;
    let preview = deletion_preview(s, agent)?;
    ensure!(preview["token"] == v["token"], "Deletion preview changed");
    let blocked:i64=s.conn.query_row("SELECT count(*) FROM asura_runs r JOIN asura_tasks t ON t.id=r.task_id WHERE t.agent_id=?1 AND (r.status IN ('queued','preparing','planning','running','verifying','paused','planned','awaiting_clarification') OR EXISTS(SELECT 1 FROM asura_effects e WHERE e.run_id=r.id AND e.state IN ('dispatched','uncertain')))",[agent],|r|r.get(0))?;
    ensure!(
        blocked == 0,
        "Resolve active runs and uncertain effects first"
    );
    let linked:i64=s.conn.query_row("SELECT count(*) FROM asura_runs child JOIN asura_tasks ct ON ct.id=child.task_id JOIN asura_runs parent ON parent.id=child.parent_id OR parent.id=child.retry_of JOIN asura_tasks pt ON pt.id=parent.task_id WHERE ct.agent_id<>pt.agent_id AND (ct.agent_id=?1 OR pt.agent_id=?1)",[agent],|r|r.get(0))?;
    ensure!(
        linked == 0,
        "Cross-agent history is referenced; retain this archived agent"
    );
    let shared_refs:i64=s.conn.query_row("SELECT count(*) FROM asura_task_artifacts x JOIN asura_artifacts a ON a.id=x.artifact_id JOIN asura_tasks t ON t.id=x.task_id WHERE a.agent_id=?1 AND t.agent_id<>?1",[agent],|r|r.get(0))?;
    ensure!(
        shared_refs == 0,
        "Artifacts are referenced by another agent; retain this archived agent"
    );
    s.conn.execute("DELETE FROM asura_task_artifacts WHERE task_id IN (SELECT id FROM asura_tasks WHERE agent_id=?1)",[agent])?;
    let artifact_paths = rows(
        s,
        "SELECT relative_path FROM asura_artifacts WHERE agent_id=?1",
        &[&agent],
    )?;
    let threads = rows(
        s,
        "SELECT conversation_id FROM asura_threads WHERE agent_id=?1",
        &[&agent],
    )?;
    let runs =
        "SELECT r.id FROM asura_runs r JOIN asura_tasks t ON t.id=r.task_id WHERE t.agent_id=?1";
    for table in [
        "asura_notifications",
        "asura_triggers",
        "asura_stages",
        "asura_approvals",
        "asura_effects",
        "asura_steps",
        "asura_plans",
        "asura_artifacts",
        "asura_events",
    ] {
        let sql = format!("DELETE FROM {table} WHERE run_id IN ({runs})");
        s.conn.execute(&sql, [agent])?;
    }
    s.conn
        .execute("DELETE FROM asura_events WHERE agent_id=?1", [agent])?;
    s.conn.execute("DELETE FROM asura_triggers WHERE routine_id IN (SELECT id FROM asura_routines WHERE agent_id=?1)",[agent])?;
    s.conn
        .execute("DELETE FROM asura_routines WHERE agent_id=?1", [agent])?;
    s.conn.execute(
        "UPDATE asura_skills SET source_run=NULL WHERE agent_id=?1",
        [agent],
    )?;
    s.conn.execute(
        &format!("UPDATE asura_runs SET parent_id=NULL,retry_of=NULL WHERE id IN ({runs})"),
        [agent],
    )?;
    s.conn.execute(
        &format!("DELETE FROM asura_runs WHERE id IN ({runs})"),
        [agent],
    )?;
    s.conn
        .execute("DELETE FROM asura_tasks WHERE agent_id=?1", [agent])?;
    s.conn
        .execute("DELETE FROM asura_custom_tools WHERE agent_id=?1", [agent])?;
    s.conn
        .execute("DELETE FROM asura_skills WHERE agent_id=?1", [agent])?;
    s.conn
        .execute("DELETE FROM asura_memory WHERE agent_id=?1", [agent])?;
    s.conn.execute(
        "DELETE FROM settings WHERE key=?1",
        [format!("asuras.policy.{agent}")],
    )?;
    s.conn
        .execute("DELETE FROM asura_knowledge WHERE agent_id=?1", [agent])?;
    s.conn
        .execute("DELETE FROM asura_resources WHERE agent_id=?1", [agent])?;
    s.conn
        .execute("DELETE FROM asura_threads WHERE agent_id=?1", [agent])?;
    for t in threads.as_array().unwrap() {
        s.conn.execute(
            "DELETE FROM conversations WHERE id=?1",
            [t["conversation_id"].as_str()],
        )?;
    }
    s.conn
        .execute("DELETE FROM asura_profiles WHERE agent_id=?1", [agent])?;
    s.conn
        .execute("DELETE FROM asura_agents WHERE id=?1", [agent])?;
    tx.commit()?;
    let mut remaining = 0;
    for item in artifact_paths.as_array().unwrap() {
        let rel = item["relative_path"].as_str().unwrap_or("");
        let valid = Path::new(rel)
            .file_name()
            .and_then(|x| x.to_str())
            .and_then(|x| {
                x.rsplit_once('.')
                    .filter(|(_, ext)| {
                        [
                            "md", "json", "csv", "diff", "txt", "py", "rs", "ts", "js", "sql",
                        ]
                        .contains(ext)
                    })
                    .map(|(stem, _)| stem)
            })
            .is_some_and(|x| uuid::Uuid::parse_str(x).is_ok());
        if !valid
            || !rel.starts_with("state/asura-artifacts/")
            || root
                .resolve(rel)
                .and_then(|p| Ok(fs::remove_file(p)?))
                .is_err()
        {
            remaining += 1;
        }
    }
    Ok(
        json!({"deleted":agent,"artifact_files_remaining":remaining,"backups_unchanged":true,"workspace_files_preserved":true}),
    )
}

pub async fn dispatch(root: &PortableRoot, rt: &Runtime, op: &str, v: Value) -> Result<Value> {
    if op.starts_with("github.") {
        let s = Store::open(root)?;
        require(&s)?;
        drop(s);
        return github::dispatch(root, &v, op).await;
    }
    if op.starts_with("template.") {
        let s = Store::open(root)?;
        require(&s)?;
        return templates::dispatch(&s, &v, op);
    }
    if op.starts_with("page.") {
        let s = Store::open(root)?;
        require(&s)?;
        return pages::dispatch(&s, root, &v, op);
    }
    if op.starts_with("mcp.") {
        let s = Store::open(root)?;
        require(&s)?;
        drop(s);
        return mcp::dispatch(root, &v, op).await;
    }
    if op == "doctor" || op == "diagnostics.export" {
        return diagnostics::doctor(root, rt).await;
    }
    if op == "benchmark.run" {
        let s = Store::open(root)?;
        require(&s)?;
        drop(s);
        return evaluation::run(root, rt, &v).await;
    }
    if op == "execute" {
        return execute(root, rt, field(&v, "id", 100)?).await;
    }
    if op == "test.execute" {
        let s = Store::open(root)?;
        require(&s)?;
        drop(s);
        return execute_test(root, &v).await;
    }
    if op == "agent.draft" {
        let s = Store::open(root)?;
        require(&s)?;
        drop(s);
        let description = field(&v, "description", 4000)?;
        let model = registry::active(root)?.context("Activate a local model first")?;
        let schema = json!({"type":"object","properties":{"name":{"type":"string"},"brief":{"type":"string"}},"required":["name","brief"],"additionalProperties":false});
        let raw=generate_format(rt,&model,json!([{"role":"system","content":"Draft an editable local agent profile. Return only JSON with name and brief strings. Do not grant tools or permissions."},{"role":"user","content":description}]),Some(schema)).await?;
        let draft: Value =
            serde_json::from_str(raw.trim()).context("Model returned an invalid draft")?;
        let name = field(&draft, "name", 100)?;
        let brief = field(&draft, "brief", 16000)?;
        return Ok(json!({"name":name,"profile":Profile{brief:brief.into(),..Profile::default()}}));
    }
    if op == "thread.send" {
        let s = Store::open(root)?;
        require(&s)?;
        let thread = field(&v, "id", 100)?;
        let (agent, cid): (String, String) = s.conn.query_row(
            "SELECT agent_id,conversation_id FROM asura_threads WHERE id=?1",
            [thread],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        drop(s);
        let mut payload = v;
        payload["agent_id"] = json!(agent);
        payload["conversation_id"] = json!(cid);
        return chat(root, rt, &payload).await;
    }
    if op == "chat" {
        let s = Store::open(root)?;
        require(&s)?;
        drop(s);
        return chat(root, rt, &v).await;
    }
    let s = Store::open(root)?;
    if op == "status" {
        return Ok(
            json!({"enabled":enabled(&s)?,"filesystem":cfg!(any(target_os="linux",windows)),"network":s.setting("asuras.network")?.as_deref()==Some("true"),
          "sandboxed_commands":sandbox::available(),"background":s.setting("asuras.background")?.as_deref()==Some("true"),
          "tools":tools::NAMES,"custom_tools":{"supported":true,"type":"reviewed_read_only_aliases","base_tools":["fs.read_text","fs.stat","fs.checksum","math.calculate"]},"max_steps":8,"model":registry::active(root)?,
          "limitations":["GitHub issue access requires an unlocked desktop vault and explicit repository grants","Browser automation is unavailable","Command isolation requires Linux bubblewrap and Python 3","Filesystem tool availability depends on host handle support"]}),
        );
    }
    if op == "enable" {
        ensure!(
            v["confirm"] == true,
            "Explicit feature confirmation required"
        );
        if v["enabled"] != true {
            vault::lock_for(root);
        }
        s.set_setting(
            "asuras.enabled",
            if v["enabled"] == true {
                "true"
            } else {
                "false"
            },
        )?;
        if v["enabled"] != true {
            s.set_setting("asuras.background", "false")?;
        }
        return Ok(json!({"enabled":enabled(&s)?}));
    }
    require(&s)?;
    match op {
        "tools.list"=>Ok(tools::manifest()),
        "agents"=>rows(&s,"SELECT * FROM asura_agents ORDER BY status,is_primary DESC,name LIMIT 100",&[]),
        "agent"=>{let agent=field(&v,"id",100)?;let mut a=rows(&s,"SELECT a.*,p.profile_json FROM asura_agents a JOIN asura_profiles p ON p.agent_id=a.id AND p.revision=a.revision WHERE a.id=?1",&[&agent])?;ensure!(a.as_array().is_some_and(|x|!x.is_empty()),"Agent not found");Ok(a.as_array_mut().unwrap().remove(0))},
        "create"=>create_agent(&s,&v),
        "delete.preview"=>deletion_preview(&s,field(&v,"id",100)?),
        "delete"=>delete_agent(&s,root,&v),
        "duplicate"=>{let agent=field(&v,"id",100)?;let (_,p)=profile(&s,agent)?;create_agent(&s,&json!({"name":field(&v,"name",100)?,"profile":p}))},
        "update"=>update_agent(&s,&v),
        "archive"|"restore"|"primary"=>lifecycle(&s,&v,op),
        "threads.create"=>{
            let agent=field(&v,"agent_id",100)?;profile(&s,agent)?;
            let title=field(&v,"title",500)?;
            let c=s.create_conversation(title,registry::active(root)?.as_deref())?;
            let thread=id();s.conn.execute("INSERT INTO asura_threads VALUES (?1,?2,?3,?4)",params![thread,agent,c.id,now()])?;
            Ok(json!({"id":thread,"conversation_id":c.id}))
        },
        "threads"=>{let agent=field(&v,"agent_id",100)?;profile(&s,agent)?;rows(&s,"SELECT t.id AS thread_id,t.conversation_id,c.title,c.updated_at FROM asura_threads t JOIN conversations c ON c.id=t.conversation_id WHERE t.agent_id=?1 ORDER BY c.updated_at DESC LIMIT 100",&[&agent])},
        "thread.export"=>{
            let agent=field(&v,"agent_id",100)?;
            let cid=field(&v,"conversation_id",100)?;
            let title:String=s.conn.query_row("SELECT c.title FROM asura_threads t JOIN conversations c ON c.id=t.conversation_id WHERE t.agent_id=?1 AND t.conversation_id=?2",params![agent,cid],|r|r.get(0)).context("Thread not found for this agent")?;
            let messages=rows(&s,"SELECT m.id,m.role,m.content,x.reply_to,m.created_at FROM messages m LEFT JOIN asura_message_meta x ON x.message_id=m.id WHERE m.conversation_id=?1 ORDER BY m.rowid LIMIT 10001",&[&cid])?;
            ensure!(messages.as_array().is_some_and(|a|a.len()<=10000),"Thread exceeds export limit");
            Ok(json!({"schema":"asuras.thread/v1","agent_id":agent,"conversation_id":cid,"title":title,"messages":messages}))
        },
        "thread"=>{let agent=field(&v,"agent_id",100)?;let cid=field(&v,"conversation_id",100)?;let _:String=s.conn.query_row("SELECT conversation_id FROM asura_threads WHERE agent_id=?1 AND conversation_id=?2",params![agent,cid],|r|r.get(0))?;rows(&s,"SELECT m.id,m.role,m.content,m.attachments_json,x.reply_to,m.created_at FROM messages m LEFT JOIN asura_message_meta x ON x.message_id=m.id WHERE m.conversation_id=?1 ORDER BY m.rowid LIMIT 256",&[&cid])},
        "threads.search"=>{let agent=field(&v,"agent_id",100)?;let q=field(&v,"query",500)?;
            rows(&s,"SELECT DISTINCT t.conversation_id,c.title,c.updated_at FROM asura_threads t JOIN conversations c ON c.id=t.conversation_id JOIN messages m ON m.conversation_id=c.id WHERE t.agent_id=?1 AND instr(lower(m.content),lower(?2))>0 ORDER BY c.updated_at DESC LIMIT 100",&[&agent,&q])},
        "workspace.status"|"workspace.initialize"=>portable_workspace::dispatch(&s,root,&v,op),
        "grant"=>grant(&s,root,&v),
        "knowledge.available"=>{let agent=field(&v,"agent_id",100)?;profile(&s,agent)?;rows(&s,"SELECT d.id,coalesce(d.source_name,d.path) AS name,d.sha256 FROM documents d JOIN asura_knowledge g ON g.document_id=d.id WHERE g.agent_id=?1 AND g.revoked=0 ORDER BY d.id LIMIT 100",&[&agent])},
        "knowledge.documents"=>rows(&s,"SELECT id,coalesce(source_name,path) AS name,sha256 FROM documents ORDER BY created_at DESC LIMIT 100",&[]),
        "knowledge.grant"|"knowledge.revoke"=>{
            let agent=field(&v,"agent_id",100)?;profile(&s,agent)?;let doc=field(&v,"document_id",100)?;
            ensure!(v["confirm"]==true,"Review document access first");
            s.conn.execute("INSERT INTO asura_knowledge(agent_id,document_id,revoked) VALUES (?1,?2,?3) ON CONFLICT(agent_id,document_id) DO UPDATE SET revoked=excluded.revoked",params![agent,doc,op=="knowledge.revoke"])?;
            Ok(json!({"ok":true}))
        },
        "resources"=>{let agent=field(&v,"agent_id",100)?;profile(&s,agent)?;rows(&s,"SELECT id,path,revoked,created_at FROM asura_resources WHERE agent_id=?1 ORDER BY created_at DESC LIMIT 100",&[&agent])},
        "revoke"=>{let rid=field(&v,"id",100)?;ensure!(v["confirm"]==true,"Confirmation required");s.conn.execute("UPDATE asura_resources SET revoked=1 WHERE id=?1",[rid])?;Ok(json!({"revoked":rid}))},
        "submit"=>submit(&s,&v,None),
        "runs"=>rows(&s,"SELECT r.*,t.agent_id,t.objective FROM asura_runs r JOIN asura_tasks t ON t.id=r.task_id ORDER BY r.created_at DESC LIMIT 100",&[]),
        "run"=>{let run=field(&v,"id",100)?;let r=rows(&s,"SELECT r.*,t.agent_id,t.objective,t.mode,t.skill_id,t.resources_json,t.delegates_json,t.urls_json,t.documents_json FROM asura_runs r JOIN asura_tasks t ON t.id=r.task_id WHERE r.id=?1",&[&run])?;Ok(json!({"run":r[0],"budget":budget::inspect(&s,run)?,"children":rows(&s,"SELECT r.id,r.status,r.error,t.objective,t.agent_id FROM asura_runs r JOIN asura_tasks t ON t.id=r.task_id WHERE r.parent_id=?1 ORDER BY r.created_at",&[&run])?,"events":rows(&s,"SELECT seq,kind,payload,created_at FROM asura_events WHERE run_id=?1 ORDER BY seq LIMIT 200",&[&run])?,"artifacts":rows(&s,"SELECT id,title,sha256,size FROM asura_artifacts WHERE run_id=?1",&[&run])?,"plan":rows(&s,"SELECT plan_json,digest FROM asura_plans WHERE run_id=?1",&[&run])?,"steps":rows(&s,"SELECT step_key,state,tool,observation_json FROM asura_steps WHERE run_id=?1",&[&run])?,"stages":rows(&s,"SELECT id,relative_path,content_hash FROM asura_stages WHERE run_id=?1",&[&run])?}))},
        "pause"|"cancel"|"resume"|"start"=>{
            let run=field(&v,"id",100)?;
            let (from,to)=match op {"pause"=>("running","paused"),"cancel"=>("","cancelled"),"start"=>("planned","queued"),_=>("paused","queued")};
            if op=="cancel" {
                budget::cancel_tree(&s,run)?;
            } else if op=="pause" {
                let n=s.conn.execute("UPDATE asura_runs SET status='paused',updated_at=?1 WHERE id=?2 AND status IN ('preparing','planning','running')",params![now(),run])?;
                ensure!(n==1,"Run cannot be paused");event(&s,Some(run),None,"paused",json!({}))?;
            } else {transition(&s,run,from,to,None)?;}
            Ok(json!({"status":to}))
        },
        "recover.scan"=>recover_abandoned(root),
        "recover"=>{
            let run=field(&v,"id",100)?;let _lock=lock_run(root,run)?;
            let n=s.conn.execute("UPDATE asura_runs SET status='interrupted',error='Previous execution stopped; inspect before retry',updated_at=?1 WHERE id=?2 AND status IN ('preparing','planning','running','verifying')",params![now(),run])?;
            ensure!(n==1,"Run does not need recovery");
            s.conn.execute("UPDATE asura_effects SET state='uncertain' WHERE run_id=?1 AND state='dispatched'",[run])?;
            event(&s,Some(run),None,"interrupted",json!({}))?;Ok(json!({"status":"interrupted"}))
        },
        "steer"=>{
            let run=field(&v,"id",100)?;let objective=field(&v,"objective",16000)?;
            let expected=field(&v,"expected_updated_at",100)?;
            let (agent,res,del,urls,docs,skill,status,updated,mode,format):(String,String,String,String,String,Option<String>,String,String,String,String)=s.conn.query_row(
              "SELECT t.agent_id,t.resources_json,t.delegates_json,t.urls_json,t.documents_json,t.skill_id,r.status,r.updated_at,t.mode,coalesce((SELECT format FROM asura_task_outputs WHERE task_id=t.id),'markdown') FROM asura_runs r JOIN asura_tasks t ON t.id=r.task_id WHERE r.id=?1 AND r.parent_id IS NULL",
              [run],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?,r.get(7)?,r.get(8)?,r.get(9)?)))?;
            ensure!(updated==expected && ["queued","preparing","planning","running","paused","planned","awaiting_clarification"].contains(&status.as_str()),"Run changed");
            let urls:Value=serde_json::from_str(&urls)?;
            if urls.as_array().is_some_and(|a|!a.is_empty()){ensure!(v["web_confirm"]==true,"Confirm online URLs for revised task");}
            let job=submit(&s,&json!({"agent_id":agent,"objective":objective,"resources":serde_json::from_str::<Value>(&res)?,
                "delegates":serde_json::from_str::<Value>(&del)?,"urls":urls,"web_confirm":v["web_confirm"],
                "documents":serde_json::from_str::<Value>(&docs)?,"skill_id":skill,"mode":mode,"format":format,"artifacts":controls::task_artifacts(&s,run)?,"criteria":controls::task_criteria(&s,run)?,"custom_tools":custom_tools::for_run_ids(&s,run)?}),None)?;
            let changed=s.conn.execute("UPDATE asura_runs SET status='cancelled',updated_at=?1 WHERE id=?2 AND updated_at=?3 AND status=?4",params![now(),run,expected,status])?;
            let new_run=job["run_id"].as_str().context("Missing run")?;
            if changed!=1 {s.conn.execute("UPDATE asura_runs SET status='cancelled',error='Steering conflict' WHERE id=?1",[new_run])?;bail!("Run changed");}
            s.conn.execute("UPDATE asura_runs SET retry_of=?1 WHERE id=?2",params![run,new_run])?;
            event(&s,Some(run),Some(&agent),"steered",json!({"new_run":new_run}))?;
            Ok(job)
        },
        "retry"=>{
            let run=field(&v,"id",100)?;let _lock=lock_run(root,run)?;
            let (agent,obj,res,del,urls,docs,skill,mode,status,format):(String,String,String,String,String,String,Option<String>,String,String,String)=s.conn.query_row("SELECT t.agent_id,t.objective,t.resources_json,t.delegates_json,t.urls_json,t.documents_json,t.skill_id,t.mode,r.status,coalesce((SELECT format FROM asura_task_outputs WHERE task_id=t.id),'markdown') FROM asura_runs r JOIN asura_tasks t ON t.id=r.task_id WHERE r.id=?1",[run],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?,r.get(7)?,r.get(8)?,r.get(9)?)))?;
            ensure!(["blocked","interrupted","cancelled"].contains(&status.as_str()),"Run cannot be retried");
            let uncertain:i64=s.conn.query_row("SELECT count(*) FROM asura_effects WHERE run_id=?1 AND state IN ('dispatched','uncertain')",[run],|r|r.get(0))?;
            ensure!(uncertain==0,"Reconcile uncertain effects before retry");
            let urls:Value=serde_json::from_str(&urls)?;
            if urls.as_array().is_some_and(|a|!a.is_empty()){ensure!(v["web_confirm"]==true,"Confirm online URLs before retry");}
            let job=submit(&s,&json!({"agent_id":agent,"objective":obj,"resources":serde_json::from_str::<Value>(&res)?,
                "delegates":serde_json::from_str::<Value>(&del)?,"urls":urls,"web_confirm":v["web_confirm"],"documents":serde_json::from_str::<Value>(&docs)?,"skill_id":skill,"mode":mode,"format":format,"artifacts":controls::task_artifacts(&s,run)?,"criteria":controls::task_criteria(&s,run)?,"custom_tools":custom_tools::for_run_ids(&s,run)?}),None)?;
            s.conn.execute("UPDATE asura_runs SET retry_of=?1 WHERE id=?2",params![run,job["run_id"].as_str()])?;
            Ok(job)
        },
        "custom-tool.create"|"custom-tool.test"|"custom-tool.approve"|"custom-tool.revoke"|"custom-tool.list" =>
            custom_tools::dispatch(&s, &v, op),
        "shared-memory.add"|"shared-memory.list"|"shared-memory.grant"|"shared-memory.revoke"|"shared-memory.forget"=>controls::shared(&s,&v,op),
        "audit.export"=>controls::audit(&s,&v),
        "artifact.available"|"artifact.grant"|"artifact.revoke"=>controls::artifact_access(&s,&v,op),
        "skill.assign"|"skill.rollback"=>controls::skill_copy(&s,&v,op),
        "memory.export"=>{
            let agent=field(&v,"agent_id",100)?;profile(&s,agent)?;
            Ok(json!({"schema":"asuras.memory/v1","agent_id":agent,"private":rows(&s,"SELECT id,body,source,status,expires_at,created_at FROM asura_memory WHERE agent_id=?1 ORDER BY created_at",&[&agent])?,
                "shared":rows(&s,"SELECT m.* FROM asura_shared_memory m JOIN asura_shared_memory_grants g ON g.memory_id=m.id WHERE g.agent_id=?1 ORDER BY m.created_at",&[&agent])?}))
        },
        "memory.reset"=>{
            ensure!(v["confirm"]==true,"Confirm private memory reset");
            let agent=field(&v,"agent_id",100)?;profile(&s,agent)?;
            let tx=s.conn.unchecked_transaction()?;
            tx.execute("UPDATE asura_memory SET supersedes=NULL WHERE agent_id=?1",[agent])?;
            let count=tx.execute("DELETE FROM asura_memory WHERE agent_id=?1",[agent])?;
            tx.commit()?;
            event(&s,None,Some(agent),"memory.reset",json!({"count":count}))?;
            Ok(json!({"removed":count}))
        },
        "memory.add"=>memory(&s,&v),
        "memory.suggest"=>{
            let agent=field(&v,"agent_id",100)?;profile(&s,agent)?;
            let body=field(&v,"body",MAX_TEXT)?;reject_secrets(body)?;let source=field(&v,"source",500)?;reject_secrets(source)?;let mid=id();
            s.conn.execute("INSERT INTO asura_memory(id,agent_id,body,source,status,created_at) VALUES (?1,?2,?3,?4,'suggested',?5)",params![mid,agent,body,source,now()])?;
            Ok(json!({"id":mid,"status":"suggested"}))
        },
        "memory.approve"|"memory.reject"|"memory.correct"=>memory_review(&s,&v,op),
        "memory.all"=>{let agent=field(&v,"agent_id",100)?;rows(&s,"SELECT * FROM asura_memory WHERE agent_id=?1 ORDER BY created_at DESC LIMIT 100",&[&agent])},
        "memory.list"=>{let agent=field(&v,"agent_id",100)?;profile(&s,agent)?;
            let query=v["query"].as_str().unwrap_or("");ensure!(query.len()<=500,"Search too long");
            rows(&s,"SELECT * FROM asura_memory WHERE agent_id=?1 AND status='approved' AND (instr(lower(body),lower(?2))>0 OR instr(lower(source),lower(?2))>0) ORDER BY created_at DESC LIMIT 100",&[&agent,&query])},
        "memory.forget"=>{ensure!(v["confirm"]==true,"Confirmation required");let mid=field(&v,"id",100)?;
            s.conn.execute("UPDATE asura_memory SET supersedes=NULL WHERE supersedes=?1",[mid])?;
            ensure!(s.conn.execute("DELETE FROM asura_memory WHERE id=?1",[mid])?==1,"Memory not found");event(&s,None,None,"memory.forgotten",json!({"id":mid}))?;Ok(json!({"forgotten":mid}))},
        "skill.templates"=>Ok(starter_skills::list()),
        "skill.preview"=>skill_review::preview(&s,&v),
        "skill.create"=>skill(&s,&v),
        "skill.from-run"=>skill_from_run(&s,&v),
        "skill.export"=>{
            let sid=field(&v,"id",100)?;
            let (name,body):(String,String)=s.conn.query_row("SELECT name,body FROM asura_skills WHERE id=?1 AND status='approved'",[sid],|r|Ok((r.get(0)?,r.get(1)?)))?;
            let procedure=validate_skill_body(&body)?;
            let license=procedure["license"].as_str().unwrap_or("User provided");
            let manifest=json!({"schema":"asuras.skill-package/v1","name":name,"license":license,"procedure":procedure});
            Ok(json!({"sha256":digest(&serde_json::to_vec(&manifest)?),"manifest":manifest}))
        },
        "skill.import"=>{
            ensure!(v["confirm"]==true,"Review imported procedure first");
            let manifest=&v["manifest"];
            ensure!(manifest["schema"]=="asuras.skill-package/v1" && digest(&serde_json::to_vec(manifest)?)==field(&v,"sha256",64)?,"Invalid skill package");
            let license=field(manifest,"license",100)?;reject_secrets(license)?;
            let mut procedure=manifest["procedure"].clone();
            ensure!(procedure.is_object(),"Invalid procedure");
            procedure["license"]=json!(license);
            let body=serde_json::to_string(&procedure)?;validate_skill_body(&body)?;
            skill(&s,&json!({"agent_id":field(&v,"agent_id",100)?,"name":field(manifest,"name",100)?,"body":body}))
        },
        "skill.list"=>{let agent=field(&v,"agent_id",100)?;rows(&s,"SELECT * FROM asura_skills WHERE agent_id=?1 ORDER BY name,revision DESC LIMIT 100",&[&agent])},
        "skill.test"|"skill.approve"=>{
            let sid=field(&v,"id",100)?;
            let (body,state):(String,String)=s.conn.query_row("SELECT body,status FROM asura_skills WHERE id=?1",[sid],|r|Ok((r.get(0)?,r.get(1)?)))?;
            let next=if op=="skill.test" {ensure!(state=="draft","Invalid skill draft");let manifest=validate_skill_body(&body)?;
                let mut result=controls::test_skill(&manifest)?;
                result["digest"]=json!(digest(manifest.to_string().as_bytes()));
                s.conn.execute("UPDATE asura_skills SET test_result=?1 WHERE id=?2",params![result.to_string(),sid])?;"tested"}else{ensure!(state=="tested" && v["confirm"]==true,"Review tested skill first");"approved"};
            s.conn.execute("UPDATE asura_skills SET status=?1 WHERE id=?2",params![next,sid])?;Ok(json!({"status":next,"validation":"Schema and optional deterministic fixtures"}))
        },
        "suggestion.list"|"suggestion.dismiss"|"suggestion.mute"=>suggestions::dispatch(&s,&v,op),
        "routine.create"=>routine(&s,&v),
        "routine.run"=>{
            ensure!(v["confirm"]==true,"Confirm routine execution");
            let rid=field(&v,"id",100)?;
            let r=rows(&s,"SELECT * FROM asura_routines WHERE id=?1 AND deleted_at IS NULL",&[&rid])?;
            let item=r.as_array().and_then(|a|a.first()).context("Routine not found")?;
            let start=chrono::Utc::now().date_naive().and_hms_opt(0,0,0).unwrap().and_utc().to_rfc3339();
            let count:i64=s.conn.query_row("SELECT count(*) FROM asura_triggers WHERE routine_id=?1 AND state='queued' AND created_at>=?2",params![rid,start],|r|r.get(0))?;
            ensure!(count<item["daily_limit"].as_i64().unwrap_or(10),"Daily routine limit reached");
            let refs=if item["kind"]=="file" {json!([item["resource_id"]])} else {json!([])};
            let key=format!("manual:{}",id());
            let job=submit(&s,&json!({"agent_id":item["agent_id"],"objective":item["objective"],"resources":refs,"skill_id":item["skill_id"],"format":item["output_format"],"idempotency_key":key}),None)?;
            s.conn.execute("INSERT INTO asura_triggers VALUES (?1,?2,?3,'queued',?4)",params![rid,key,job["run_id"].as_str(),now()])?;
            Ok(job)
        },
        "routine.list"=>{if let Some(agent)=v["agent_id"].as_str().filter(|a|!a.is_empty()) {
            profile(&s,agent)?;
            rows(&s,"SELECT * FROM asura_routines WHERE agent_id=?1 AND deleted_at IS NULL ORDER BY created_at DESC LIMIT 100",&[&agent])
        }else{rows(&s,"SELECT * FROM asura_routines WHERE deleted_at IS NULL ORDER BY created_at DESC LIMIT 100",&[])}},
        "routine.update"=>edit_routine(&s,&v,false),
        "routine.delete"=>edit_routine(&s,&v,true),
        "routine.enable"=>{let rid=field(&v,"id",100)?;ensure!(v["confirm"]==true,"Review routine first");let on=v["enabled"]==true;ensure!(s.conn.execute("UPDATE asura_routines SET enabled=?1,revision=revision+1 WHERE id=?2 AND deleted_at IS NULL",params![on,rid])?==1,"Routine not found");Ok(json!({"enabled":on}))},
        "routine.test"=>{
            let rid=field(&v,"id",100)?;
            let r=rows(&s,"SELECT id,name,kind,interval_seconds,next_due,resource_id,objective,schedule,timezone FROM asura_routines WHERE id=?1",&[&rid])?;
            let item=&r[0];let mut times=Vec::new();let mut t=item["next_due"].as_i64().context("Routine not found")?;
            if item["kind"]=="cron" {
                for _ in 0..5 {times.push(t);t=schedule::next(item["schedule"].as_str().unwrap_or(""),item["timezone"].as_str().unwrap_or("UTC"),t)?;}
            }else{times.push(t);}
            Ok(json!({"routine":item,"next_occurrences_utc":times,"dry_run":true}))
        },
        "routine.history"=>{let rid=field(&v,"id",100)?;rows(&s,"SELECT * FROM asura_triggers WHERE routine_id=?1 ORDER BY created_at DESC LIMIT 100",&[&rid])},
        "network"=>{ensure!(v["confirm"]==true,"Confirm network setting");s.set_setting("asuras.network",if v["enabled"]==true{"true"}else{"false"})?;Ok(json!({"enabled":v["enabled"]==true}))},
        "policy.get"=>policy::get(&s,field(&v,"agent_id",100)?),
        "policy.set"=>policy::set(&s,&v),
        "background"=>{ensure!(v["confirm"]==true,"Confirm background operation");s.set_setting("asuras.background",if v["enabled"]==true{"true"}else{"false"})?;Ok(json!({"enabled":v["enabled"]==true}))},
        "notification.quiet"|"notification.quiet.set"|"notification.desktop"|"notification.desktop.set"|"notification.desktop.pending"|"notification.desktop.delivered"=>notifications::dispatch(&s,&v,op),
        "notifications"=>rows(&s,"SELECT * FROM asura_notifications ORDER BY created_at DESC LIMIT 100",&[]),
        "notification.read"=>{s.conn.execute("UPDATE asura_notifications SET seen=1 WHERE id=?1",[field(&v,"id",100)?])?;Ok(json!({"ok":true}))},
        "artifact.revisions"|"artifact.revise"|"artifact.compare"=>artifacts::dispatch(&s,root,&v,op),
        "artifacts"=>rows(&s,"SELECT id,agent_id,run_id,title,sha256,size,created_at FROM asura_artifacts ORDER BY created_at DESC LIMIT 100",&[]),
        "artifact"=>{let aid=field(&v,"id",100)?;let (text,hash)=artifact_content(&s,root,aid)?;
            let meta:Option<(String,String)>=s.conn.query_row("SELECT format,sources_json FROM asura_artifact_metadata WHERE artifact_id=?1",[aid],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
            let (format,sources)=meta.unwrap_or(("markdown".into(),"[]".into()));
            Ok(json!({"text":text,"sha256":hash,"format":format,"sources":serde_json::from_str::<Value>(&sources)?}))},
        "test.request"=>request_test(&s,root,&v),
        "stage.create"=>{let agent=field(&v,"agent_id",100)?;ensure!(v["confirm"]==true,"Confirm staged copy");
            let run=field(&v,"run_id",100)?;
            let _:String=s.conn.query_row("SELECT r.id FROM asura_runs r JOIN asura_tasks t ON t.id=r.task_id WHERE r.id=?1 AND t.agent_id=?2",params![run,agent],|r|r.get(0))?;
            stage(&s,root,agent,Some(run),&v)
        },
        "stages"=>{let run=field(&v,"run_id",100)?;rows(&s,"SELECT id,relative_path,preimage_hash,content_hash,resource_id FROM asura_stages WHERE run_id=?1",&[&run])},
        "stage.preview"=>{let sid=field(&v,"id",100)?;let (a,b):(String,String)=s.conn.query_row("SELECT before_text,after_text FROM asura_stages WHERE id=?1",[sid],|r|Ok((r.get(0)?,r.get(1)?)))?;Ok(json!({"diff":replacement_diff(&a,&b)}))},
        "apply.request"=>request_apply(&s,root,&v),
        "approval.execute"=>execute_apply(&s,root,&v),
        "effects"=>rows(&s,"SELECT id,run_id,digest,state,receipt,created_at FROM asura_effects ORDER BY created_at DESC LIMIT 100",&[]),
        "effect.reconcile"=>reconcile(&s,root,&v),
        "export.request"=>request_export(&s,root,&v),
        "approvals"=>rows(&s,"SELECT id,run_id,action_json,digest,state,expires_at FROM asura_approvals ORDER BY created_at DESC LIMIT 100",&[]),
        "approval.decide"=>decide(&s,&v),
        "export.execute"=>execute_export(&s,root,&v),
        "stop-all"=>{
            ensure!(v["confirm"]==true,"Confirm stop all");
            s.set_setting("asuras.background","false")?;
            s.set_setting("asuras.network","false")?;
            s.conn.execute("UPDATE asura_routines SET enabled=0",[])?;
            s.conn.execute("UPDATE asura_runs SET status='cancelled',updated_at=?1 WHERE status IN ('queued','preparing','planning','running','verifying','paused','planned','awaiting_clarification')",[now()])?;
            Ok(json!({"stopped":true,"background":false}))
        },
        "model.resolve"=>{let agent=field(&v,"agent_id",100)?;let (_,p)=profile(&s,agent)?;broker::resolve(root,&p,rt)},
        "model.reset-probe"=>{ensure!(v["confirm"]==true,"Confirm re-evaluation");s.conn.execute("DELETE FROM asura_model_evaluations",[])?;Ok(json!({"reset":true}))},
        "model.evaluations"=>rows(&s,"SELECT model,host,passed,checked_at FROM asura_model_evaluations ORDER BY checked_at DESC LIMIT 100",&[]),
        "diagnostics.prune.preview"|"diagnostics.prune"=>diagnostics::prune(&s,&v,op=="diagnostics.prune"),
        _=>bail!("Unknown Asuras operation"),
    }
}
/// Poll only explicitly enabled routines on an active host. A single process
/// owns the scheduler lock; occurrence keys also make restart ingestion idempotent.
pub fn tick(root: &PortableRoot) -> Result<Option<String>> {
    use std::fs::OpenOptions;
    let s = Store::open(root)?;
    if !enabled(&s)? || s.setting("asuras.background")?.as_deref() != Some("true") {
        return Ok(None);
    }
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(root.path.join("state/asura-scheduler.lock"))?;
    if lock.try_lock().is_err() {
        return Ok(None);
    }
    let routines = rows(
        &s,
        "SELECT * FROM asura_routines WHERE enabled=1 AND deleted_at IS NULL ORDER BY next_due LIMIT 100",
        &[],
    )?;
    let timestamp = chrono::Utc::now().timestamp();
    for r in routines.as_array().unwrap_or(&vec![]) {
        let agent = r["agent_id"].as_str().unwrap_or("");
        if profile(&s, agent).is_err() {
            continue;
        }
        let rid = r["id"].as_str().unwrap_or("");
        let kind = r["kind"].as_str().unwrap_or("");
        let interval = r["interval_seconds"].as_i64().unwrap_or(60);
        let due = r["next_due"].as_i64().unwrap_or(timestamp);
        if due > timestamp {
            continue;
        }
        let mut key = String::new();
        let missed = timestamp - due > 86400;
        let mut file_hash = None;
        let next = if kind == "file" {
            let resource_id = r["resource_id"].as_str().unwrap_or("");
            let (path, identity) = match resource(&s, root, agent, resource_id) {
                Ok(p) => p,
                Err(_) => {
                    s.conn
                        .execute("UPDATE asura_routines SET enabled=0 WHERE id=?1", [rid])?;
                    continue;
                }
            };
            let f = open_scoped(&path, ".", true, &identity)?;
            let entries = list_scoped(&f)?;
            let hash = digest(&serde_json::to_vec(&entries)?);
            if r["last_digest"].as_str() != Some(&hash) {
                if !r["last_digest"].is_null() {
                    key = format!("file:{due}:{hash}");
                }
                file_hash = Some(hash);
            }
            timestamp + interval
        } else if kind == "cron" {
            let zone = r["timezone"].as_str().unwrap_or("UTC");
            key = format!("cron:{}", schedule::key(zone, due)?);
            schedule::next(
                r["schedule"].as_str().context("Missing schedule")?,
                zone,
                timestamp,
            )?
        } else {
            key = format!("time:{due}");
            due + ((timestamp - due) / interval + 1) * interval
        };
        if !key.is_empty() {
            let exists: i64 = s.conn.query_row(
                "SELECT count(*) FROM asura_triggers WHERE routine_id=?1 AND event_key=?2",
                params![rid, key],
                |r| r.get(0),
            )?;
            if exists == 0 {
                if missed && kind != "file" {
                    s.conn.execute(
                        "INSERT OR IGNORE INTO asura_triggers VALUES (?1,?2,NULL,'missed',?3)",
                        params![rid, key, now()],
                    )?;
                    s.conn.execute(
                        "INSERT INTO asura_notifications VALUES (?1,NULL,?2,0,?3)",
                        params![
                            id(),
                            format!("Missed routine: {}", r["name"].as_str().unwrap_or("")),
                            now()
                        ],
                    )?;
                } else {
                    let request_key = format!("routine:{rid}:{key}");
                    let refs = if kind == "file" {
                        json!([r["resource_id"]])
                    } else {
                        json!([])
                    };
                    let count:i64=s.conn.query_row("SELECT count(*) FROM asura_triggers WHERE routine_id=?1 AND state='queued' AND created_at>=?2",params![rid,chrono::Utc::now().date_naive().and_hms_opt(0,0,0).unwrap().and_utc().to_rfc3339()],|row|row.get(0))?;
                    if count >= r["daily_limit"].as_i64().unwrap_or(10) {
                        s.conn.execute(
                            "INSERT OR IGNORE INTO asura_triggers VALUES (?1,?2,NULL,'limited',?3)",
                            params![rid, key, now()],
                        )?;
                        s.conn.execute(
                            "INSERT INTO asura_notifications VALUES (?1,NULL,?2,0,?3)",
                            params![
                                id(),
                                format!(
                                    "Daily limit reached: {}",
                                    r["name"].as_str().unwrap_or("")
                                ),
                                now()
                            ],
                        )?;
                    } else {
                        let job = submit(
                            &s,
                            &json!({"agent_id":agent,"objective":r["objective"],"resources":refs,"idempotency_key":request_key,"skill_id":r["skill_id"],"format":r["output_format"]}),
                            None,
                        )?;
                        let inserted = s.conn.execute(
                            "INSERT OR IGNORE INTO asura_triggers VALUES (?1,?2,?3,'queued',?4)",
                            params![rid, key, job["run_id"].as_str(), now()],
                        )?;
                        if inserted == 1 {
                            s.conn.execute(
                                "INSERT INTO asura_notifications VALUES (?1,?2,?3,0,?4)",
                                params![
                                    id(),
                                    job["run_id"].as_str(),
                                    format!("Routine queued: {}", r["name"].as_str().unwrap_or("")),
                                    now()
                                ],
                            )?;
                        }
                    }
                }
            }
        }
        // Advance the cursor only after the occurrence has been recorded.
        s.conn.execute("UPDATE asura_routines SET next_due=?1,last_digest=coalesce(?2,last_digest),enabled=CASE WHEN kind='once' THEN 0 ELSE enabled END WHERE id=?3",params![next,file_hash,rid])?;
    }
    let run:Option<String>=s.conn.query_row("SELECT id FROM asura_runs WHERE status='queued' AND parent_id IS NULL ORDER BY created_at LIMIT 1",[],|r|r.get(0)).optional()?;
    Ok(run)
}
pub async fn background_once(root: &PortableRoot, rt: &Runtime) -> Result<()> {
    if let Some(run) = tick(root)? {
        let result = execute(root, rt, &run).await;
        let s = Store::open(root)?;
        let state: String =
            s.conn
                .query_row("SELECT status FROM asura_runs WHERE id=?1", [&run], |r| {
                    r.get(0)
                })?;
        let updated = s.conn.execute(
            "UPDATE asura_triggers SET state=?1 WHERE run_id=?2 AND state='queued'",
            params![state, run],
        )?;
        if updated > 0 {
            s.conn.execute(
                "INSERT INTO asura_notifications VALUES (?1,?2,?3,0,?4)",
                params![id(), run, format!("Routine run {state}"), now()],
            )?;
        }
        result?;
    }
    Ok(())
}
pub async fn background_loop(root: PortableRoot, rt: std::sync::Arc<Runtime>) {
    loop {
        let _ = background_once(&root, &rt).await;
        tokio::time::sleep(Duration::from_secs(10)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    fn setup() -> (TempDir, PortableRoot, Runtime) {
        let temp = TempDir::new().unwrap();
        let root = PortableRoot::open(temp.path().join("drive")).unwrap();
        let rt = Runtime::new(root.clone());
        (temp, root, rt)
    }
    async fn call(root: &PortableRoot, rt: &Runtime, op: &str, v: Value) -> Value {
        dispatch(root, rt, op, v).await.unwrap()
    }
    async fn agent(root: &PortableRoot, rt: &Runtime, name: &str) -> String {
        call(
            root,
            rt,
            "create",
            json!({"name":name,"brief":"Review local files."}),
        )
        .await["id"]
            .as_str()
            .unwrap()
            .into()
    }
    #[tokio::test]
    async fn tool_policy_blocks_plans_and_rejects_stale_updates() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Restricted").await;
        let s = Store::open(&root).unwrap();
        policy::set(
            &s,
            &json!({"agent_id":a,"expected_revision":0,"denied":["math.calculate"],"confirm":true}),
        )
        .unwrap();
        assert!(policy::check(&s, &a, "math.calculate").is_err());
        assert!(policy::check(&s, &a, "fs.list").is_ok());
        assert!(policy::set(
            &s,
            &json!({"agent_id":a,"expected_revision":0,"denied":[],"confirm":true})
        )
        .is_err());
        assert!(policy::set(
            &s,
            &json!({"agent_id":a,"expected_revision":1,"denied":["user.clarify"],"confirm":true})
        )
        .is_err());
        let plan: Plan=serde_json::from_value(json!({"steps":[{"key":"calc","tool":"math.calculate","args":{"operation":"sum","values":[1,2]},"depends_on":[]}]})).unwrap();
        assert!(engine::validate_plan(&s, &root, &a, &plan, &[], &[], &[], &[], &[]).is_err());
    }
    #[tokio::test]
    async fn corrected_memory_preserves_expiry_and_provenance() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let agent = agent(&root, &rt, "Memory").await;
        let original = call(
            &root,
            &rt,
            "memory.add",
            json!({
                "agent_id":agent,"body":"Original fact","source":"User",
                "expires_at":"2099-01-01T00:00:00Z","confirm":true
            }),
        )
        .await;
        let corrected = call(
            &root,
            &rt,
            "memory.correct",
            json!({
                "id":original["id"],"body":"Corrected fact","confirm":true
            }),
        )
        .await;
        let s = Store::open(&root).unwrap();
        let record: (String, String, String) = s
            .conn
            .query_row(
                "SELECT source,expires_at,supersedes FROM asura_memory WHERE id=?1",
                [corrected["id"].as_str().unwrap()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(record.0, "User");
        assert_eq!(record.1, "2099-01-01T00:00:00+00:00");
        assert_eq!(record.2, original["id"].as_str().unwrap());
        let memory = memories(&s, &agent).unwrap();
        assert_eq!(memory.as_array().unwrap().len(), 1);
        engine::memory_context_event(&s, None, &agent, &memory).unwrap();
        let payload: String = s.conn.query_row(
            "SELECT payload FROM asura_events WHERE kind='memory.context_supplied' ORDER BY seq DESC LIMIT 1",
            [], |r| r.get(0)
        ).unwrap();
        assert!(payload.contains(corrected["id"].as_str().unwrap()));
        assert!(!payload.contains("Corrected fact"));
    }
    #[tokio::test]
    async fn shared_memory_requires_explicit_grants_and_audit_is_redacted() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "A").await;
        let b = agent(&root, &rt, "B").await;
        let s = Store::open(&root).unwrap();
        let fact = call(
            &root,
            &rt,
            "shared-memory.add",
            json!({"body":"Preferred language is English","source":"User","confirm":true}),
        )
        .await;
        assert!(memories(&s, &a).unwrap().as_array().unwrap().is_empty());
        call(
            &root,
            &rt,
            "shared-memory.grant",
            json!({"id":fact["id"],"agent_id":a,"confirm":true}),
        )
        .await;
        assert_eq!(memories(&s, &a).unwrap()[0]["scope"], "shared");
        assert!(memories(&s, &b).unwrap().as_array().unwrap().is_empty());
        call(
            &root,
            &rt,
            "shared-memory.revoke",
            json!({"id":fact["id"],"agent_id":a,"confirm":true}),
        )
        .await;
        assert!(memories(&s, &a).unwrap().as_array().unwrap().is_empty());
        assert!(dispatch(
            &root,
            &rt,
            "shared-memory.add",
            json!({"body":"password=secret","source":"User","confirm":true})
        )
        .await
        .is_err());
        event(
            &s,
            None,
            None,
            "test",
            json!({"reason":"private prompt","id":"not-a-safe-id"}),
        )
        .unwrap();
        let audit = call(&root, &rt, "audit.export", json!({"after":0,"limit":500})).await;
        assert_eq!(audit["redacted"], true);
        assert!(!audit.to_string().contains("private prompt"));
        assert!(!audit.to_string().contains("not-a-safe-id"));
        assert!(dispatch(&root, &rt, "audit.export", json!({"limit":501}))
            .await
            .is_err());
    }
    #[tokio::test]
    async fn text_search_returns_scoped_lines_and_hashes() {
        let (tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Reader").await;
        let b = agent(&root, &rt, "Other").await;
        let dir = tmp.path().join("files");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("notes.txt"), "first line\nImportant finding\n").unwrap();
        fs::write(dir.join("secret.key"), "Important secret").unwrap();
        let rid = call(
            &root,
            &rt,
            "grant",
            json!({"agent_id":a,"path":dir,"confirm":true}),
        )
        .await;
        let s = Store::open(&root).unwrap();
        let id = rid["id"].as_str().unwrap().to_owned();
        let args = json!({"resource_id":id,"relative":".","query":"important"});
        let result = search_text(&s, &root, &a, &args, &[id.clone()]).unwrap();
        assert_eq!(result["matches"].as_array().unwrap().len(), 1);
        assert_eq!(result["matches"][0]["line"], 2);
        assert_eq!(
            result["matches"][0]["sha256"],
            digest(b"first line\nImportant finding\n")
        );
        assert!(search_text(&s, &root, &b, &args, &[id.clone()]).is_err());
        assert!(search_text(&s, &root, &a, &args, &[]).is_err());
        s.conn
            .execute("UPDATE asura_resources SET revoked=1 WHERE id=?1", [id])
            .unwrap();
        assert!(search_text(
            &s,
            &root,
            &a,
            &args,
            &[args["resource_id"].as_str().unwrap().to_owned()]
        )
        .is_err());
    }
    #[tokio::test]
    async fn chat_mentions_expose_only_selected_scoped_metadata() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Owner").await;
        let b = agent(&root, &rt, "Other").await;
        let s = Store::open(&root).unwrap();
        let skill = skill(
            &s,
            &json!({"agent_id":b,"name":"Private","body":"Private instructions"}),
        )
        .unwrap();
        let routine = routine(
            &s,
            &json!({"agent_id":a,"name":"Daily","objective":"Review","kind":"interval"}),
        )
        .unwrap();
        let mentions = json!([{"type":"agent","id":b},{"type":"routine","id":routine["id"]}]);
        let result = controls::mention_context(&s, &root, &a, &mentions).unwrap();
        assert_eq!(result[0]["type"], "agent");
        assert_eq!(result[1]["type"], "routine");
        assert!(controls::mention_context(
            &s,
            &root,
            &a,
            &json!([{"type":"skill","id":skill["id"]}])
        )
        .is_err());
        assert!(controls::mention_context(
            &s,
            &root,
            &b,
            &json!([{"type":"routine","id":routine["id"]}])
        )
        .is_err());
    }
    #[tokio::test]
    async fn portable_workspaces_are_scoped_and_reconnectable() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Owner").await;
        let b = agent(&root, &rt, "Other").await;
        assert!(
            dispatch(&root, &rt, "workspace.initialize", json!({"agent_id":a}))
                .await
                .is_err()
        );
        let first = call(
            &root,
            &rt,
            "workspace.initialize",
            json!({"agent_id":a,"confirm":true}),
        )
        .await;
        let second = call(
            &root,
            &rt,
            "workspace.initialize",
            json!({"agent_id":a,"confirm":true}),
        )
        .await;
        assert_eq!(first["resource_id"], second["resource_id"]);
        let s = Store::open(&root).unwrap();
        assert!(resource(&s, &root, &b, first["resource_id"].as_str().unwrap()).is_err());
        fs::write(
            Path::new(first["path"].as_str().unwrap()).join("note.txt"),
            "local",
        )
        .unwrap();
        s.conn
            .execute(
                "UPDATE asura_resources SET revoked=1 WHERE id=?1",
                [first["resource_id"].as_str()],
            )
            .unwrap();
        let third = call(
            &root,
            &rt,
            "workspace.initialize",
            json!({"agent_id":a,"confirm":true}),
        )
        .await;
        assert_ne!(first["resource_id"], third["resource_id"]);
        assert_eq!(
            fs::read_to_string(Path::new(third["path"].as_str().unwrap()).join("note.txt"))
                .unwrap(),
            "local"
        );
    }
    #[test]
    fn skill_declarations_bound_plans_and_validate() {
        let body=json!({"schema":"asuras.skill/v1","instructions":"Calculate","required_tools":["math.calculate"],
            "allowed_tools":["math.calculate"],"limits":{"max_steps":1},"inputs":["numbers"],"outputs":["sum"]}).to_string();
        validate_skill_body(&body).unwrap();
        let plan:Plan=serde_json::from_value(json!({"steps":[{"key":"calc","tool":"math.calculate","args":{"operation":"sum","values":[1,2]},"depends_on":[]}]})).unwrap();
        skill_review::plan(&body, &plan).unwrap();
        let mut bad: Value = serde_json::from_str(&body).unwrap();
        bad["allowed_tools"] = json!(["fs.read_text"]);
        assert!(skill_review::plan(&bad.to_string(), &plan).is_err());
        bad["limits"]["max_steps"] = json!(9);
        assert!(validate_skill_body(&bad.to_string()).is_err());
    }
    #[tokio::test]
    async fn skill_preview_compares_versions() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Writer").await;
        let first = call(
            &root,
            &rt,
            "skill.create",
            json!({"agent_id":a,"name":"Summary","body":"First instructions"}),
        )
        .await;
        let next = call(
            &root,
            &rt,
            "skill.create",
            json!({"agent_id":a,"name":"Summary","body":"Updated instructions"}),
        )
        .await;
        let preview = call(&root, &rt, "skill.preview", json!({"id":next["id"]})).await;
        assert_eq!(preview["revision"], 2);
        assert!(preview["diff"]
            .as_str()
            .unwrap()
            .contains("First instructions"));
        assert_ne!(first["id"], next["id"]);
    }
    #[tokio::test]
    async fn routine_suggestions_require_history_and_respect_dismissal_and_mute() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Owner").await;
        let b = agent(&root, &rt, "Other").await;
        let s = Store::open(&root).unwrap();
        for day in 1..=2 {
            let job = submit(
                &s,
                &json!({"agent_id":a,"objective":"Review weekly notes"}),
                None,
            )
            .unwrap();
            let date = (chrono::Utc::now() - chrono::Duration::days(day)).to_rfc3339();
            s.conn
                .execute(
                    "UPDATE asura_runs SET status='succeeded',created_at=?1 WHERE id=?2",
                    params![date, job["run_id"].as_str()],
                )
                .unwrap();
        }
        let list = call(&root, &rt, "suggestion.list", json!({"agent_id":a})).await;
        let key = &list["suggestions"][0]["key"];
        assert!(key.is_string());
        assert_eq!(
            call(&root, &rt, "suggestion.list", json!({"agent_id":b})).await["suggestions"]
                .as_array()
                .unwrap()
                .len(),
            0
        );
        call(
            &root,
            &rt,
            "suggestion.dismiss",
            json!({"agent_id":a,"key":key,"confirm":true}),
        )
        .await;
        assert_eq!(
            call(&root, &rt, "suggestion.list", json!({"agent_id":a})).await["suggestions"]
                .as_array()
                .unwrap()
                .len(),
            0
        );
        call(
            &root,
            &rt,
            "suggestion.mute",
            json!({"agent_id":a,"muted":true,"confirm":true}),
        )
        .await;
        assert_eq!(
            call(&root, &rt, "suggestion.list", json!({"agent_id":a})).await["muted"],
            true
        );
        let count: i64 = s
            .conn
            .query_row("SELECT count(*) FROM asura_routines", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }
    #[tokio::test]
    async fn artifact_revisions_are_immutable_scoped_and_validated() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Owner").await;
        let b = agent(&root, &rt, "Other").await;
        let s = Store::open(&root).unwrap();
        let job = submit(&s, &json!({"agent_id":a,"objective":"Report"}), None).unwrap();
        let art = artifact_with_format(
            &s,
            &root,
            job["run_id"].as_str().unwrap(),
            &a,
            r#"{"count":1}"#,
            "json",
            &["source".into()],
        )
        .unwrap();
        let id = &art["id"];
        let request = json!({"agent_id":a,"id":id,"expected_sha256":art["sha256"],"content":r#"{"count":2}"#,"confirm":true});
        let mut invalid = request.clone();
        invalid["agent_id"] = json!(b);
        assert!(dispatch(&root, &rt, "artifact.revise", invalid)
            .await
            .is_err());
        let mut invalid = request.clone();
        invalid["expected_sha256"] = json!("stale");
        assert!(dispatch(&root, &rt, "artifact.revise", invalid)
            .await
            .is_err());
        let mut invalid = request.clone();
        invalid["content"] = json!("invalid JSON");
        assert!(dispatch(&root, &rt, "artifact.revise", invalid)
            .await
            .is_err());
        let next = call(&root, &rt, "artifact.revise", request.clone()).await;
        assert_eq!(next["revision"], 2);
        assert!(dispatch(&root, &rt, "artifact.revise", request)
            .await
            .is_err());
        let history = call(
            &root,
            &rt,
            "artifact.revisions",
            json!({"agent_id":a,"id":next["id"]}),
        )
        .await;
        assert_eq!(history.as_array().unwrap().len(), 2);
        let old = call(&root, &rt, "artifact", json!({"id":id})).await;
        let new = call(&root, &rt, "artifact", json!({"id":next["id"]})).await;
        assert_eq!(old["text"], r#"{"count":1}"#);
        assert_eq!(new["sources"][0], "source");
        let diff = call(
            &root,
            &rt,
            "artifact.compare",
            json!({"agent_id":a,"id":id,"other_id":next["id"]}),
        )
        .await;
        assert!(diff["diff"].as_str().unwrap().contains("count"));
    }
    #[tokio::test]
    async fn portable_vault_encrypts_and_revokes_connector_grants() {
        let (tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let action = |op: &str, p: Value| vault::native_action(&root, op, p);
        action(
            "create",
            json!({"passphrase":"a long test passphrase","confirm":true}),
        )
        .unwrap();
        action(
            "put",
            json!({"label":"github","secret":"synthetic-token-value","confirm":true}),
        )
        .unwrap();
        let encrypted = fs::read_to_string(root.path.join("state/asura-vault.json")).unwrap();
        assert!(!encrypted.contains("synthetic-token-value"));
        call(
            &root,
            &rt,
            "github.authorize",
            json!({"repository":"Owner/Repo","confirm":true}),
        )
        .await;
        assert!(dispatch(
            &root,
            &rt,
            "github.issues",
            json!({"repository":"owner/repo","confirm":true})
        )
        .await
        .is_err());
        action("lock", json!({})).unwrap();
        assert!(action("unlock", json!({"passphrase":"wrong test passphrase"})).is_err());
        action("unlock", json!({"passphrase":"a long test passphrase"})).unwrap();
        let archive = tmp.path().join("vault-backup.zip");
        crate::backup::export(&root, &archive, crate::backup::ExportKind::Full).unwrap();
        let restored = tmp.path().join("restored");
        crate::backup::restore(&archive, &restored).unwrap();
        assert!(restored.join("state/asura-vault.json").is_file());
        action(
            "put",
            json!({"label":"github","secret":"replacement-token","confirm":true}),
        )
        .unwrap();
        let status = call(&root, &rt, "github.status", json!({})).await;
        assert_eq!(status["repositories"], json!([]));
        vault::lock();
    }
    #[tokio::test]
    async fn templates_import_without_private_state_or_grants() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Writer").await;
        call(
            &root,
            &rt,
            "memory.add",
            json!({"agent_id":a,"body":"Private preference","source":"user","confirm":true}),
        )
        .await;
        let package=call(&root,&rt,"template.export",json!({"agent_id":a,"license":"MIT","author":"Vijaya user","permission_requests":["fs.read_text"],"confirm":true})).await;
        assert!(!package.to_string().contains("Private preference"));
        let preview = call(&root, &rt, "template.preview", package.clone()).await;
        assert_eq!(preview["grants_created"], false);
        let mut payload = package.clone();
        payload["confirm"] = json!(true);
        let imported = call(&root, &rt, "template.import", payload).await;
        let s = Store::open(&root).unwrap();
        let count: i64 = s
            .conn
            .query_row(
                "SELECT count(*) FROM asura_resources WHERE agent_id=?1",
                [imported["id"].as_str().unwrap()],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
        assert!(dispatch(
            &root,
            &rt,
            "template.import",
            json!({"manifest":package["manifest"],"sha256":"bad","confirm":true})
        )
        .await
        .is_err());
    }
    #[tokio::test]
    async fn pages_are_scoped_revisioned_and_validate_blocks() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Owner").await;
        let b = agent(&root, &rt, "Other").await;
        let page = call(
            &root,
            &rt,
            "page.create",
            json!({"agent_id":a,"title":"Tracker","confirm":true,
            "blocks":[{"type":"table","headers":["Task"],"rows":[["Review"]]}]}),
        )
        .await;
        let pid = &page["id"];
        assert!(
            dispatch(&root, &rt, "page.get", json!({"agent_id":b,"id":pid}))
                .await
                .is_err()
        );
        assert!(dispatch(
            &root,
            &rt,
            "page.revise",
            json!({"agent_id":a,"id":pid,"title":"Bad","expected_revision":1,"confirm":true,
            "blocks":[{"type":"script","text":"bad"}]})
        )
        .await
        .is_err());
        let next = call(
            &root,
            &rt,
            "page.revise",
            json!({"agent_id":a,"id":pid,"title":"Tracker","expected_revision":1,"confirm":true,
            "blocks":[{"type":"checklist","items":[{"text":"Review","done":true}]}]}),
        )
        .await;
        assert_eq!(next["revision"], 2);
        assert!(dispatch(
            &root,
            &rt,
            "page.restore",
            json!({"agent_id":a,"id":pid,"revision":1,"expected_revision":1,"confirm":true})
        )
        .await
        .is_err());
        call(
            &root,
            &rt,
            "page.comment",
            json!({"agent_id":a,"id":pid,"revision":2,"body":"Reviewed","confirm":true}),
        )
        .await;
        let restored = call(
            &root,
            &rt,
            "page.restore",
            json!({"agent_id":a,"id":pid,"revision":1,"expected_revision":2,"confirm":true}),
        )
        .await;
        assert_eq!(restored["revision"], 3);
        let exported = call(&root, &rt, "page.export", json!({"agent_id":a,"id":pid})).await;
        assert!(exported["markdown"].as_str().unwrap().contains("Review"));
        use base64::Engine;
        use std::io::{Cursor, Read};
        let exported = call(
            &root,
            &rt,
            "page.export",
            json!({"agent_id":a,"id":pid,"revision":1,"format":"docx"}),
        )
        .await;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(exported["base64"].as_str().unwrap())
            .unwrap();
        assert_eq!(exported["sha256"], format!("{:x}", Sha256::digest(&bytes)));
        let mut zip = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
        assert_eq!(zip.len(), 3);
        let mut document = String::new();
        zip.by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut document)
            .unwrap();
        assert!(document.contains("<w:tbl>") && document.contains("Review"));
        assert!(!document.contains("Completed"));
        assert!(dispatch(
            &root,
            &rt,
            "page.export",
            json!({"agent_id":b,"id":pid,"format":"docx"})
        )
        .await
        .is_err());
        assert!(dispatch(
            &root,
            &rt,
            "page.export",
            json!({"agent_id":a,"id":pid,"format":"exe"})
        )
        .await
        .is_err());
    }
    #[tokio::test]
    async fn routine_refreshes_only_linked_owned_pages() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let owner = agent(&root, &rt, "Owner").await;
        let other = agent(&root, &rt, "Other").await;
        let page = call(
            &root,
            &rt,
            "page.create",
            json!({"agent_id":owner,"title":"Living report","confirm":true}),
        )
        .await;
        let other_page = call(
            &root,
            &rt,
            "page.create",
            json!({"agent_id":other,"title":"Other","confirm":true}),
        )
        .await;
        let routine=call(&root,&rt,"routine.create",json!({"agent_id":owner,"name":"Daily report","objective":"Summarize","kind":"interval","interval_seconds":60})).await;
        let rid = routine["id"].as_str().unwrap();
        let pid = page["id"].as_str().unwrap();
        assert!(dispatch(&root,&rt,"page.routine",json!({"agent_id":other,"id":other_page["id"],"routine_id":rid,"expected_revision":1,"confirm":true})).await.is_err());
        call(&root,&rt,"page.routine",json!({"agent_id":owner,"id":pid,"routine_id":rid,"expected_revision":1,"confirm":true})).await;
        let job = call(&root, &rt, "routine.run", json!({"id":rid,"confirm":true})).await;
        let run = job["run_id"].as_str().unwrap();
        let store = Store::open(&root).unwrap();
        let artifact = artifact_with_format(
            &store,
            &root,
            run,
            &owner,
            "Today: complete",
            "markdown",
            &[],
        )
        .unwrap();
        assert_eq!(
            pages::refresh_routine(&store, &root, run, artifact["id"].as_str().unwrap()).unwrap(),
            1
        );
        let updated = call(&root, &rt, "page.get", json!({"agent_id":owner,"id":pid})).await;
        assert_eq!(updated["revision"], 2);
        assert_eq!(updated["title"], "Living report");
        assert_eq!(updated["source"]["sha256"], artifact["sha256"]);
        assert_eq!(
            call(
                &root,
                &rt,
                "page.get",
                json!({"agent_id":other,"id":other_page["id"]})
            )
            .await["revision"],
            1
        );
        call(&root,&rt,"page.routine",json!({"agent_id":owner,"id":pid,"routine_id":null,"expected_revision":2,"confirm":true})).await;
        assert_eq!(
            pages::refresh_routine(&store, &root, run, artifact["id"].as_str().unwrap()).unwrap(),
            0
        );
    }
    #[tokio::test]
    async fn skill_packages_preserve_license_and_require_review() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Writer").await;
        let body=json!({"schema":"asuras.skill/v1","license":"MIT","instructions":"Summarize notes","required_tools":["fs.read_text"]}).to_string();
        let draft = call(
            &root,
            &rt,
            "skill.create",
            json!({"agent_id":a,"name":"Summary","body":body}),
        )
        .await;
        call(&root, &rt, "skill.test", json!({"id":draft["id"]})).await;
        call(
            &root,
            &rt,
            "skill.approve",
            json!({"id":draft["id"],"confirm":true}),
        )
        .await;
        let package = call(&root, &rt, "skill.export", json!({"id":draft["id"]})).await;
        assert_eq!(package["manifest"]["license"], "MIT");
        let imported=call(&root,&rt,"skill.import",json!({"agent_id":a,"manifest":package["manifest"],"sha256":package["sha256"],"confirm":true})).await;
        assert_eq!(imported["status"], "draft");
        assert!(dispatch(
            &root,
            &rt,
            "skill.import",
            json!({"agent_id":a,"manifest":package["manifest"],"sha256":"wrong","confirm":true})
        )
        .await
        .is_err());
        assert!(dispatch(
            &root,
            &rt,
            "skill.create",
            json!({"agent_id":a,"name":"Bad","body":"password=secret"})
        )
        .await
        .is_err());
    }
    #[tokio::test]
    async fn text_and_code_artifacts_preserve_file_extensions() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let agent = agent(&root, &rt, "Writer").await;
        let s = Store::open(&root).unwrap();
        for (format, ext) in [
            ("text", "txt"),
            ("python", "py"),
            ("rust", "rs"),
            ("typescript", "ts"),
            ("javascript", "js"),
            ("sql", "sql"),
        ] {
            let job = submit(
                &s,
                &json!({"agent_id":agent,"objective":"Write a sample","format":format}),
                None,
            )
            .unwrap();
            let run = job["run_id"].as_str().unwrap();
            let art = artifact_with_format(&s, &root, run, &agent, "sample content", format, &[])
                .unwrap();
            let aid = art["id"].as_str().unwrap();
            let path: String = s
                .conn
                .query_row(
                    "SELECT relative_path FROM asura_artifacts WHERE id=?1",
                    [aid],
                    |r| r.get(0),
                )
                .unwrap();
            assert!(path.ends_with(&format!(".{ext}")));
            assert_eq!(
                artifact_content(&s, &root, aid).unwrap().0,
                "sample content"
            );
        }
        assert!(validate_report("sample", "unknown").is_err());
    }
    #[tokio::test]
    async fn structured_artifacts_and_skill_fixtures() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "A").await;
        let b = agent(&root, &rt, "B").await;
        let job=call(&root,&rt,"submit",json!({"agent_id":a,"objective":"Report","format":"json","idempotency_key":"format-test"})).await;
        assert!(dispatch(&root,&rt,"submit",json!({"agent_id":a,"objective":"Report","format":"csv","idempotency_key":"format-test"})).await.is_err());
        let s = Store::open(&root).unwrap();
        let run = job["run_id"].as_str().unwrap();
        let art = artifact_with_format(
            &s,
            &root,
            run,
            &a,
            r#"{"count":3}"#,
            "json",
            &["source".into()],
        )
        .unwrap();
        let data = call(&root, &rt, "artifact", json!({"id":art["id"]})).await;
        assert_eq!(data["format"], "json");
        assert_eq!(data["sources"][0], "source");
        assert!(dispatch(
            &root,
            &rt,
            "submit",
            json!({"agent_id":b,"objective":"Read","artifacts":[art["id"]]})
        )
        .await
        .is_err());
        call(
            &root,
            &rt,
            "artifact.grant",
            json!({"id":art["id"],"owner_id":a,"agent_id":b,"confirm":true}),
        )
        .await;
        let shared_job = call(
            &root,
            &rt,
            "submit",
            json!({"agent_id":b,"objective":"Read","artifacts":[art["id"]],"format":"csv"}),
        )
        .await;
        let shared_run = shared_job["run_id"].as_str().unwrap();
        call(&root, &rt, "cancel", json!({"id":shared_run})).await;
        let retry = call(&root, &rt, "retry", json!({"id":shared_run})).await;
        assert_eq!(
            controls::task_artifacts(&s, retry["run_id"].as_str().unwrap())
                .unwrap()
                .len(),
            1
        );
        let format:String=s.conn.query_row("SELECT o.format FROM asura_task_outputs o JOIN asura_runs r ON r.task_id=o.task_id WHERE r.id=?1",[retry["run_id"].as_str().unwrap()],|r|r.get(0)).unwrap();
        assert_eq!(format, "csv");
        let parent=call(&root,&rt,"submit",json!({"agent_id":a,"objective":"Delegate review","artifacts":[art["id"]],"delegates":[b]})).await;
        transition(
            &s,
            parent["run_id"].as_str().unwrap(),
            "queued",
            "running",
            None,
        )
        .unwrap();
        let step:PlanStep=serde_json::from_value(json!({"key":"handoff","tool":"asura.delegate","args":{"agent_id":b,"objective":"Review artifact","resources":[],"artifacts":[art["id"]]},"depends_on":[]})).unwrap();
        let child = delegate(
            &s,
            &root,
            parent["run_id"].as_str().unwrap(),
            &a,
            &step,
            &[],
            &[b.clone()],
        )
        .unwrap();
        assert_eq!(
            controls::task_artifacts(&s, &child).unwrap(),
            vec![art["id"].as_str().unwrap().to_owned()]
        );
        call(
            &root,
            &rt,
            "artifact.revoke",
            json!({"id":art["id"],"owner_id":a,"agent_id":b,"confirm":true}),
        )
        .await;
        assert!(dispatch(
            &root,
            &rt,
            "submit",
            json!({"agent_id":b,"objective":"Read","artifacts":[art["id"]]})
        )
        .await
        .is_err());

        assert!(validate_report("=SUM(A1)", "csv").is_err());
        assert!(validate_report("a,b\n1,2", "csv").is_ok());
        assert!(validate_report("not json", "json").is_err());
        assert!(validate_report("--- a\n+++ b\n@@ -1 +1 @@\n-a\n+b", "diff").is_ok());
        assert!(validate_report("change", "diff").is_err());
        let body=json!({"schema":"asuras.skill/v1","instructions":"Add numbers","required_tools":["math.calculate"],
            "fixtures":[{"tool":"math.calculate","args":{"operation":"sum","values":[1,2]},"expected":3}]}).to_string();
        let sk = call(
            &root,
            &rt,
            "skill.create",
            json!({"agent_id":a,"name":"Sum","body":body}),
        )
        .await;
        call(&root, &rt, "skill.test", json!({"id":sk["id"]})).await;
        call(
            &root,
            &rt,
            "skill.approve",
            json!({"id":sk["id"],"confirm":true}),
        )
        .await;
        let copy = call(
            &root,
            &rt,
            "skill.assign",
            json!({"id":sk["id"],"agent_id":b,"confirm":true}),
        )
        .await;
        assert_eq!(copy["status"], "draft");
        let rollback = call(
            &root,
            &rt,
            "skill.rollback",
            json!({"id":sk["id"],"agent_id":a,"confirm":true}),
        )
        .await;
        assert_eq!(rollback["revision"], 2);
        assert!(dispatch(
            &root,
            &rt,
            "skill.rollback",
            json!({"id":sk["id"],"agent_id":b,"confirm":true})
        )
        .await
        .is_err());
    }
    #[tokio::test]
    async fn profiles_memory_and_v1_are_isolated() {
        let (_tmp, root, rt) = setup();
        let s = Store::open(&root).unwrap();
        let c = s.create_conversation("Existing chat", None).unwrap();
        s.add_message(&c.id, "user", "Original message").unwrap();
        assert_eq!(
            dispatch(&root, &rt, "agents", json!({})).await.is_err(),
            true
        );
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Reviewer").await;
        let b = agent(&root, &rt, "Writer").await;
        call(
            &root,
            &rt,
            "memory.add",
            json!({"agent_id":a,"body":"Use concise reports","source":"User","confirm":true}),
        )
        .await;
        assert_eq!(memories(&s, &a).unwrap().as_array().unwrap().len(), 1);
        assert!(memories(&s, &b).unwrap().as_array().unwrap().is_empty());
        assert_eq!(
            s.conversation(&c.id).unwrap().1[0].content,
            "Original message"
        );
        let info = call(&root, &rt, "agent", json!({"id":a})).await;
        assert_eq!(info["is_primary"], 1);
        assert!(
            dispatch(&root, &rt, "archive", json!({"id":a,"revision":99}))
                .await
                .is_err()
        );
        call(&root, &rt, "archive", json!({"id":a,"revision":1})).await;
        assert!(dispatch(
            &root,
            &rt,
            "submit",
            json!({"agent_id":a,"objective":"Review"})
        )
        .await
        .is_err());
        call(&root, &rt, "restore", json!({"id":a,"revision":2})).await;
    }
    #[cfg(any(target_os = "linux", windows))]
    #[tokio::test]
    async fn scoped_reads_and_idempotent_tasks() {
        let (tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Reader").await;
        let b = agent(&root, &rt, "Other").await;
        let dir = tmp.path().join("project");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("notes.txt"), "observed source").unwrap();
        fs::write(dir.join(".env"), "secret").unwrap();
        let rid = call(
            &root,
            &rt,
            "grant",
            json!({"agent_id":a,"path":dir,"confirm":true}),
        )
        .await["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let s = Store::open(&root).unwrap();
        let args = json!({"resource_id":rid,"relative":"notes.txt"});
        assert_eq!(
            tool(&s, &root, &a, "fs.read_text", &args, &[rid.clone()]).unwrap()["text"],
            "observed source"
        );
        assert_eq!(
            tool(&s, &root, &a, "fs.checksum", &args, &[rid.clone()]).unwrap()["sha256"],
            digest(b"observed source")
        );
        assert_eq!(
            tool(&s, &root, &a, "fs.stat", &args, &[rid.clone()]).unwrap()["size"],
            15
        );
        {
            use std::io::Write;
            let mut zip = zip::ZipWriter::new(fs::File::create(dir.join("notes.docx")).unwrap());
            zip.start_file(
                "word/document.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(br#"<w:document xmlns:w="urn:word"><w:p><w:t>Library &amp; books</w:t></w:p></w:document>"#).unwrap();
            zip.finish().unwrap();
            let doc = tool(
                &s,
                &root,
                &a,
                "fs.read_text",
                &json!({"resource_id":rid,"relative":"notes.docx"}),
                &[rid.clone()],
            )
            .unwrap();
            assert!(doc["text"].as_str().unwrap().contains("Library & books"));
            assert_eq!(
                doc["sha256"],
                digest(&fs::read(dir.join("notes.docx")).unwrap())
            );
        }
        assert!(tool(&s, &root, &b, "fs.read_text", &args, &[rid.clone()]).is_err());
        assert!(tool(&s, &root, &a, "fs.read_text", &args, &[]).is_err());
        for rel in [
            "../notes.txt",
            "/etc/passwd",
            ".env",
            "a/../../b",
            "C:\\test",
            "CON",
        ] {
            assert!(
                tool(
                    &s,
                    &root,
                    &a,
                    "fs.read_text",
                    &json!({"resource_id":rid,"relative":rel}),
                    &[rid.clone()]
                )
                .is_err(),
                "{rel}"
            );
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(tmp.path(), dir.join("escape")).unwrap();
            assert!(tool(
                &s,
                &root,
                &a,
                "fs.list",
                &json!({"resource_id":rid,"relative":"escape"}),
                &[rid.clone()]
            )
            .is_err());
        }
        let request = json!({"agent_id":a,"objective":"Summarize","resources":[rid],"idempotency_key":"test"});
        let first = submit(&s, &request, None).unwrap();
        let second = submit(&s, &request, None).unwrap();
        assert_eq!(first["run_id"], second["run_id"]);
        let mut changed = request;
        changed["objective"] = json!("Different");
        assert!(submit(&s, &changed, None).is_err());
        call(&root, &rt, "revoke", json!({"id":rid,"confirm":true})).await;
        assert!(tool(&s, &root, &a, "fs.read_text", &args, &[rid]).is_err());
    }
    #[tokio::test]
    async fn approval_is_bound_and_single_use() {
        let (tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Writer").await;
        let s = Store::open(&root).unwrap();
        let job = submit(&s, &json!({"agent_id":a,"objective":"Write report"}), None).unwrap();
        let run = job["run_id"].as_str().unwrap();
        let art = artifact_with_format(&s, &root, run, &a, "# Report\nEvidence", "markdown", &[])
            .unwrap();
        let target = tmp.path().join("report.md");
        let approval = request_export(
            &s,
            &root,
            &json!({"artifact_id":art["id"],"path":target,"confirm":true}),
        )
        .unwrap();
        let id = &approval["id"];
        let hash = &approval["digest"];
        assert!(execute_export(&s, &root, &json!({"id":id,"digest":hash})).is_err());
        assert!(decide(
            &s,
            &json!({"id":id,"digest":"wrong","decision":"approve_once"})
        )
        .is_err());
        decide(
            &s,
            &json!({"id":id,"digest":hash,"decision":"approve_once"}),
        )
        .unwrap();
        execute_export(&s, &root, &json!({"id":id,"digest":hash})).unwrap();
        assert_eq!(fs::read_to_string(target).unwrap(), "# Report\nEvidence");
        assert!(execute_export(&s, &root, &json!({"id":id,"digest":hash})).is_err());
    }
    #[tokio::test]
    async fn manual_routine_respects_daily_limit() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Reader").await;
        let r=call(&root,&rt,"routine.create",json!({"agent_id":a,"name":"Daily","objective":"Summarize","kind":"interval","daily_limit":1,"format":"json"})).await;
        let id = r["id"].as_str().unwrap();
        let job = call(&root, &rt, "routine.run", json!({"id":id,"confirm":true})).await;
        assert!(job["run_id"].is_string());
        assert!(
            dispatch(&root, &rt, "routine.run", json!({"id":id,"confirm":true}))
                .await
                .is_err()
        );
    }
    #[tokio::test]
    async fn routines_dedupe_and_record_missed() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Planner").await;
        let r=call(&root,&rt,"routine.create",json!({"agent_id":a,"name":"Daily","objective":"Draft a summary","kind":"interval","interval_seconds":60})).await;
        let rid = r["id"].as_str().unwrap();
        call(
            &root,
            &rt,
            "routine.enable",
            json!({"id":rid,"enabled":true,"confirm":true}),
        )
        .await;
        call(
            &root,
            &rt,
            "background",
            json!({"enabled":true,"confirm":true}),
        )
        .await;
        let s = Store::open(&root).unwrap();
        s.conn
            .execute(
                "UPDATE asura_routines SET next_due=?1 WHERE id=?2",
                params![chrono::Utc::now().timestamp() - 1, rid],
            )
            .unwrap();
        assert!(tick(&root).unwrap().is_some());
        tick(&root).unwrap();
        let n: i64 = s
            .conn
            .query_row(
                "SELECT count(*) FROM asura_triggers WHERE routine_id=?1",
                [rid],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1);
        s.conn
            .execute(
                "UPDATE asura_routines SET next_due=?1 WHERE id=?2",
                params![chrono::Utc::now().timestamp() - 100000, rid],
            )
            .unwrap();
        tick(&root).unwrap();
        let missed: i64 = s
            .conn
            .query_row(
                "SELECT count(*) FROM asura_triggers WHERE state='missed'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(missed, 1);
    }
    #[tokio::test]
    async fn missing_model_blocks_without_fabricating_results() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Reader").await;
        let job = call(
            &root,
            &rt,
            "submit",
            json!({"agent_id":a,"objective":"Summarize"}),
        )
        .await;
        let run = job["run_id"].as_str().unwrap();
        assert!(execute(&root, &rt, run).await.is_err());
        let detail = call(&root, &rt, "run", json!({"id":run})).await;
        assert_eq!(detail["run"]["status"], "blocked");
        assert!(detail["artifacts"].as_array().unwrap().is_empty());
        let first = run_events(&root, run, 0).unwrap();
        let seq = first.as_array().unwrap().last().unwrap()["seq"]
            .as_i64()
            .unwrap();
        assert!(run_events(&root, run, seq)
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        assert!(run_events(&root, "missing", 0).is_err());
        assert!(run_events(&root, run, -1).is_err());
    }
    #[tokio::test]
    async fn steering_preserves_plan_mode() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Planner").await;
        let job = call(
            &root,
            &rt,
            "submit",
            json!({"agent_id":a,"objective":"Review","mode":"plan"}),
        )
        .await;
        let old = job["run_id"].as_str().unwrap();
        let detail = call(&root, &rt, "run", json!({"id":old})).await;
        let revised = call(&root, &rt, "steer", json!({"id":old,"objective":"Review again","expected_updated_at":detail["run"]["updated_at"]})).await;
        let new = call(&root, &rt, "run", json!({"id":revised["run_id"]})).await;
        assert_eq!(new["run"]["mode"], "plan");
    }
    #[tokio::test]
    async fn routine_edits_require_current_revision_and_disable_execution() {
        let (_tmp, root, rt) = setup();
        call(&root, &rt, "enable", json!({"enabled":true,"confirm":true})).await;
        let a = agent(&root, &rt, "Planner").await;
        let r = call(&root, &rt, "routine.create", json!({
            "agent_id":a,"name":"Daily","objective":"Review","kind":"interval","interval_seconds":60
        })).await;
        let rid = r["id"].as_str().unwrap();
        let edit = json!({"id":rid,"expected_revision":1,"confirm":true,
            "name":"Weekly","objective":"Review updates","kind":"interval","interval_seconds":600});
        let updated = call(&root, &rt, "routine.update", edit.clone()).await;
        assert_eq!(updated["revision"], 2);
        assert!(dispatch(&root, &rt, "routine.update", edit).await.is_err());
        call(
            &root,
            &rt,
            "routine.delete",
            json!({"id":rid,"expected_revision":2,"confirm":true}),
        )
        .await;
        assert!(call(&root, &rt, "routine.list", json!({}))
            .await
            .as_array()
            .unwrap()
            .is_empty());
    }
}

#[cfg(test)]
mod execution_tests {
    use super::*;
    use std::{collections::VecDeque, future::Future, pin::Pin, sync::Mutex};
    use tempfile::TempDir;
    struct FixtureModel(Mutex<VecDeque<String>>);
    impl ModelProvider for FixtureModel {
        fn resolve(&self, _: &PortableRoot, _: &Profile) -> Result<String> {
            Ok("fixture-model".into())
        }
        fn generate<'a>(
            &'a self,
            _: &'a str,
            _: Value,
        ) -> Pin<Box<dyn Future<Output = Result<String>> + Send + 'a>> {
            Box::pin(async move {
                self.0
                    .lock()
                    .unwrap()
                    .pop_front()
                    .context("Fixture exhausted")
            })
        }
    }
    fn model(items: &[&str]) -> FixtureModel {
        FixtureModel(Mutex::new(items.iter().map(|s| s.to_string()).collect()))
    }
    fn setup() -> (TempDir, PortableRoot, Store) {
        let tmp = TempDir::new().unwrap();
        let root = PortableRoot::open(tmp.path().join("drive")).unwrap();
        let s = Store::open(&root).unwrap();
        s.set_setting("asuras.enabled", "true").unwrap();
        (tmp, root, s)
    }
    fn agent(s: &Store, name: &str) -> String {
        create_agent(s, &json!({"name":name,"brief":"Review evidence"})).unwrap()["id"]
            .as_str()
            .unwrap()
            .into()
    }
    #[cfg(any(target_os = "linux", windows))]
    #[tokio::test]
    async fn mid_run_read_failure_replans_once() {
        let (tmp, root, s) = setup();
        let a = agent(&s, "Reader");
        let dir = tmp.path().join("sources");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("notes.txt"), "Notes").unwrap();
        fs::write(dir.join("bad.csv"), "a,b\nonly-one\n").unwrap();
        let rid = grant(&s, &root, &json!({"agent_id":a,"path":dir,"confirm":true})).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let run = submit(
            &s,
            &json!({"agent_id":a,"objective":"Review sources","resources":[rid]}),
            None,
        )
        .unwrap()["run_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let first = json!({"steps":[
            {"key":"read","tool":"fs.read_text","args":{"resource_id":rid,"relative":"notes.txt"},"depends_on":[]},
            {"key":"csv","tool":"csv.inspect","args":{"resource_id":rid,"relative":"bad.csv"},"depends_on":["read"]}
        ]});
        let next = json!({"steps":[{"key":"read","tool":"fs.read_text","args":{"resource_id":rid,"relative":"notes.txt"},"depends_on":[]}]});
        let m = model(&[&first.to_string(), &next.to_string(), "# Summary"]);
        let result = execute_with(&root, &m, &run).await.unwrap();
        assert_eq!(result["status"], "succeeded");
        let n: i64 = s
            .conn
            .query_row(
                "SELECT count(*) FROM asura_events WHERE run_id=?1 AND kind='planning.recovered'",
                [run],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1);
    }
    #[cfg(any(target_os = "linux", windows))]
    #[tokio::test]
    async fn failed_read_can_replan_once_without_effects() {
        let (tmp, root, s) = setup();
        let a = agent(&s, "Reader");
        let dir = tmp.path().join("sources");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("notes.txt"), "not a CSV table").unwrap();
        let rid = grant(&s, &root, &json!({"agent_id":a,"path":dir,"confirm":true})).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let job = submit(
            &s,
            &json!({"agent_id":a,"objective":"Summarize notes","resources":[rid]}),
            None,
        )
        .unwrap();
        let first = json!({"steps":[{"key":"csv","tool":"csv.inspect","args":{"resource_id":rid,"relative":"notes.txt"},"depends_on":[]}]});
        // A malformed CSV must have inconsistent columns to fail parsing.
        fs::write(dir.join("notes.txt"), "a,b\nonly-one\n").unwrap();
        let second = json!({"steps":[{"key":"read","tool":"fs.read_text","args":{"resource_id":rid,"relative":"notes.txt"},"depends_on":[]}]});
        let m = model(&[&first.to_string(), &second.to_string(), "# Summary"]);
        let result = execute_with(&root, &m, job["run_id"].as_str().unwrap())
            .await
            .unwrap();
        assert_eq!(result["status"], "succeeded");
    }
    #[tokio::test]
    async fn clarification_waits_for_user_without_producing_artifact() {
        let (_tmp, root, s) = setup();
        let a = agent(&s, "Planner");
        let job = submit(
            &s,
            &json!({"agent_id":a,"objective":"Prepare a report"}),
            None,
        )
        .unwrap();
        let run = job["run_id"].as_str().unwrap();
        let m = model(&[
            r#"{"steps":[{"key":"ask","tool":"user.clarify","args":{"question":"Which period?"},"depends_on":[]}]}"#,
        ]);
        let result = execute_with(&root, &m, run).await.unwrap();
        assert_eq!(result["status"], "awaiting_clarification");
        assert_eq!(result["question"], "Which period?");
    }
    #[tokio::test]
    async fn plan_review_and_execution_use_one_provider() {
        let (_tmp, root, s) = setup();
        let a = agent(&s, "Writer");
        let run = submit(
            &s,
            &json!({"agent_id":a,"objective":"Draft a report","mode":"plan"}),
            None,
        )
        .unwrap()["run_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let m = model(&[r#"{"steps":[]}"#, "# Report\nA draft."]);
        assert_eq!(
            execute_with(&root, &m, &run).await.unwrap()["status"],
            "planned"
        );
        transition(&s, &run, "planned", "queued", None).unwrap();
        let result = execute_with(&root, &m, &run).await.unwrap();
        assert_eq!(result["status"], "succeeded");
        let aid = result["artifact"]["id"].as_str().unwrap();
        assert_eq!(
            artifact_content(&s, &root, aid).unwrap().0,
            "# Report\nA draft."
        );
        let skill =
            skill_from_run(&s, &json!({"run_id":run,"name":"Report","confirm":true})).unwrap();
        assert_eq!(skill["status"], "draft");
    }
    #[tokio::test]
    async fn bounded_delegate_returns_verified_artifact() {
        let (_tmp, root, s) = setup();
        let leader = agent(&s, "Leader");
        let child = agent(&s, "Reviewer");
        let run = submit(
            &s,
            &json!({"agent_id":leader,"objective":"Coordinate","delegates":[child]}),
            None,
        )
        .unwrap()["run_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let plan=json!({"steps":[{"key":"review","tool":"asura.delegate","args":{"agent_id":child,"objective":"Review","resources":[]},"depends_on":[]}]}).to_string();
        let m = model(&[
            &plan,
            r#"{"steps":[]}"#,
            "Child findings",
            "Combined report",
        ]);
        assert_eq!(
            execute_with(&root, &m, &run).await.unwrap()["status"],
            "succeeded"
        );
        let n: i64 = s
            .conn
            .query_row("SELECT count(*) FROM asura_artifacts", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 2);
    }
    #[cfg(any(target_os = "linux", windows))]
    #[tokio::test]
    async fn startup_recovery_skips_live_locks_and_marks_abandoned_effects_uncertain() {
        let (_tmp, root, s) = setup();
        let a = agent(&s, "Recovery");
        let run = submit(&s, &json!({"agent_id":a,"objective":"Review"}), None).unwrap()["run_id"]
            .as_str()
            .unwrap()
            .to_owned();
        s.conn
            .execute("UPDATE asura_runs SET status='running' WHERE id=?1", [&run])
            .unwrap();
        s.conn
            .execute(
                "INSERT INTO asura_effects VALUES (?1,?2,?3,'dispatched',NULL,?4)",
                params![id(), run, "fixture", now()],
            )
            .unwrap();
        let lock = lock_run(&root, &run).unwrap();
        assert_eq!(recover_abandoned(&root).unwrap()["recovered"], json!([]));
        drop(lock);
        assert_eq!(recover_abandoned(&root).unwrap()["recovered"], json!([run]));
        assert_eq!(recover_abandoned(&root).unwrap()["recovered"], json!([]));
        let effect: String = s
            .conn
            .query_row(
                "SELECT state FROM asura_effects WHERE run_id=?1",
                [&run],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(effect, "uncertain");
        let status: String = s
            .conn
            .query_row("SELECT status FROM asura_runs WHERE id=?1", [&run], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(status, "interrupted");
    }
    #[tokio::test]
    async fn ask_policy_pauses_and_consumes_exact_plan_approval() {
        let (_tmp, root, s) = setup();
        let a = agent(&s, "Calculator");
        policy::set(&s,&json!({"agent_id":a,"expected_revision":0,"denied":[],"ask":["math.calculate"],"confirm":true})).unwrap();
        let run = submit(
            &s,
            &json!({"agent_id":a,"objective":"Calculate a sum"}),
            None,
        )
        .unwrap()["run_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let plan=json!({"steps":[{"key":"sum","tool":"math.calculate","args":{"operation":"sum","values":[1,2]},"depends_on":[]}]}).to_string();
        let m = model(&[&plan, "# Result\nThe sum is 3."]);
        let waiting = execute_with(&root, &m, &run).await.unwrap();
        assert_eq!(waiting["status"], "planned");
        let approval = &waiting["approval"];
        let count: i64 = s
            .conn
            .query_row(
                "SELECT count(*) FROM asura_steps WHERE run_id=?1",
                [&run],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
        decide(
            &s,
            &json!({"id":approval["id"],"digest":approval["digest"],"decision":"approve_once"}),
        )
        .unwrap();
        transition(&s, &run, "planned", "queued", None).unwrap();
        assert_eq!(
            execute_with(&root, &m, &run).await.unwrap()["status"],
            "succeeded"
        );
        let state: String = s
            .conn
            .query_row(
                "SELECT state FROM asura_approvals WHERE id=?1",
                [approval["id"].as_str().unwrap()],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(state, "consumed");
    }
    #[tokio::test]
    async fn staged_changes_require_bound_approval_and_preimage() {
        let (tmp, root, s) = setup();
        let a = agent(&s, "Editor");
        let dir = tmp.path().join("repo");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("file.txt"), "old").unwrap();
        let rid = grant(&s, &root, &json!({"agent_id":a,"path":dir,"confirm":true})).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let run = submit(
            &s,
            &json!({"agent_id":a,"objective":"Improve file","resources":[rid]}),
            None,
        )
        .unwrap()["run_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let plan=json!({"steps":[{"key":"edit","tool":"fs.stage_edit","args":{"resource_id":rid,"relative":"file.txt","instruction":"Improve"},"depends_on":[]}]}).to_string();
        let m = model(&[&plan, "new", "Staged report"]);
        execute_with(&root, &m, &run).await.unwrap();
        assert_eq!(fs::read_to_string(dir.join("file.txt")).unwrap(), "old");
        let sid: String = s
            .conn
            .query_row("SELECT id FROM asura_stages WHERE run_id=?1", [&run], |r| {
                r.get(0)
            })
            .unwrap();
        let approval = request_apply(&s, &root, &json!({"stage_id":sid,"confirm":true})).unwrap();
        decide(
            &s,
            &json!({"id":approval["id"],"digest":approval["digest"],"decision":"approve_once"}),
        )
        .unwrap();
        policy::set(
            &s,
            &json!({"agent_id":a,"expected_revision":0,"denied":["fs.apply"],"confirm":true}),
        )
        .unwrap();
        assert!(execute_apply(
            &s,
            &root,
            &json!({"id":approval["id"],"digest":approval["digest"]})
        )
        .is_err());
        assert!(request_apply(&s, &root, &json!({"stage_id":sid,"confirm":true})).is_err());
        policy::set(
            &s,
            &json!({"agent_id":a,"expected_revision":1,"denied":[],"confirm":true}),
        )
        .unwrap();
        assert!(execute_apply(
            &s,
            &root,
            &json!({"id":approval["id"],"digest":approval["digest"]})
        )
        .is_err());
        let approval = request_apply(&s, &root, &json!({"stage_id":sid,"confirm":true})).unwrap();
        decide(
            &s,
            &json!({"id":approval["id"],"digest":approval["digest"],"decision":"approve_once"}),
        )
        .unwrap();
        fs::write(dir.join("file.txt"), "changed").unwrap();
        assert!(execute_apply(
            &s,
            &root,
            &json!({"id":approval["id"],"digest":approval["digest"]})
        )
        .is_err());
        fs::write(dir.join("file.txt"), "old").unwrap();
        execute_apply(
            &s,
            &root,
            &json!({"id":approval["id"],"digest":approval["digest"]}),
        )
        .unwrap();
        assert_eq!(fs::read_to_string(dir.join("file.txt")).unwrap(), "new");
        assert!(execute_apply(
            &s,
            &root,
            &json!({"id":approval["id"],"digest":approval["digest"]})
        )
        .is_err());
    }
    #[tokio::test]
    async fn archived_agent_deletion_is_preview_bound() {
        let (_tmp, root, s) = setup();
        let a = agent(&s, "Temporary");
        memory(
            &s,
            &json!({"agent_id":a,"body":"Fact","source":"User","confirm":true}),
        )
        .unwrap();
        lifecycle(&s, &json!({"id":a,"revision":1}), "archive").unwrap();
        let preview = deletion_preview(&s, &a).unwrap();
        assert!(delete_agent(&s, &root, &json!({"id":a,"token":"wrong","confirm":true})).is_err());
        delete_agent(
            &s,
            &root,
            &json!({"id":a,"token":preview["token"],"confirm":true}),
        )
        .unwrap();
        assert_eq!(
            rows(&s, "SELECT id FROM asura_agents", &[])
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            0
        );
    }
}

#[cfg(test)]
mod migration_and_policy_tests {
    use super::*;
    #[test]
    fn source_format_migration_preserves_existing_outputs_and_triggers() {
        let temp = tempfile::tempdir().unwrap();
        let root = PortableRoot::open(temp.path().join("drive")).unwrap();
        let conn = rusqlite::Connection::open(root.path.join("state/vijaya.sqlite3")).unwrap();
        for sql in [
            include_str!("../../../migrations/001_initial.sql"),
            include_str!("../../../migrations/002_document_sources.sql"),
            include_str!("../../../migrations/003_asuras.sql"),
            include_str!("../../../migrations/004_asuras_outputs.sql"),
            include_str!("../../../migrations/005_routine_limits.sql"),
            include_str!("../../../migrations/006_task_criteria.sql"),
            include_str!("../../../migrations/007_chat_mentions.sql"),
            include_str!("../../../migrations/008_custom_tools.sql"),
            include_str!("../../../migrations/009_delegation_budgets.sql"),
            include_str!("../../../migrations/010_artifact_revisions.sql"),
            include_str!("../../../migrations/011_suggestions.sql"),
            include_str!("../../../migrations/012_workspaces.sql"),
        ] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch("
            INSERT INTO asura_agents VALUES ('a','Agent','','spark','active',0,1,'t','t');
            INSERT INTO asura_tasks(id,agent_id,objective,request_digest,resources_json,delegates_json,urls_json,documents_json,mode,created_at)
              VALUES ('task','a','Goal','digest','[]','[]','[]','[]','live','t');
            INSERT INTO asura_task_outputs VALUES ('task','csv');
            INSERT INTO asura_routines(id,agent_id,name,objective,kind,interval_seconds,enabled,next_due,created_at,output_format)
              VALUES ('routine','a','Routine','Goal','interval',60,0,0,'t','json');
            INSERT INTO asura_triggers VALUES ('routine','event',NULL,'queued','t');
        ").unwrap();
        drop(conn);
        let s = Store::open(&root).unwrap();
        let output: String = s
            .conn
            .query_row(
                "SELECT format FROM asura_task_outputs WHERE task_id='task'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let routine: String = s
            .conn
            .query_row(
                "SELECT output_format FROM asura_routines WHERE id='routine'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let triggers: i64 = s
            .conn
            .query_row(
                "SELECT count(*) FROM asura_triggers WHERE routine_id='routine'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(output, "csv");
        assert_eq!(routine, "json");
        assert_eq!(triggers, 1);
        s.checkpoint().unwrap();
    }
    #[test]
    fn upgrades_v2_without_changing_chat_and_keeps_backup() {
        let temp = tempfile::tempdir().unwrap();
        let root = PortableRoot::open(temp.path().join("drive")).unwrap();
        let conn = rusqlite::Connection::open(root.path.join("state/vijaya.sqlite3")).unwrap();
        conn.execute_batch(include_str!("../../../migrations/001_initial.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../../../migrations/002_document_sources.sql"))
            .unwrap();
        conn.execute(
            "INSERT INTO conversations VALUES ('old','Old chat',NULL,'2026','2026',0)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO messages VALUES ('message','old','user','Preserve me','[]',NULL,'2026')",
            [],
        )
        .unwrap();
        drop(conn);
        let s = Store::open(&root).unwrap();
        s.checkpoint().unwrap();
        assert_eq!(s.conversation("old").unwrap().1[0].content, "Preserve me");
        let version: i64 = s
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 16);
        let backups: Vec<_> = fs::read_dir(root.path.join("backups")).unwrap().collect();
        assert_eq!(backups.len(), 1);
        let backup = rusqlite::Connection::open(backups[0].as_ref().unwrap().path()).unwrap();
        let version: i64 = backup
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 2);
        drop(s);
        Store::open(&root).unwrap();
        assert_eq!(fs::read_dir(root.path.join("backups")).unwrap().count(), 1);
    }
    #[test]
    fn avatars_default_for_legacy_profiles_and_reject_unknown_symbols() {
        let tmp = tempfile::tempdir().unwrap();
        let root = PortableRoot::open(tmp.path()).unwrap();
        let s = Store::open(&root).unwrap();
        let mut p: Profile = serde_json::from_value(json!({"brief":"Review"})).unwrap();
        assert_eq!(p.avatar, "spark");
        p.avatar = "shield".into();
        let created = create_agent(&s, &json!({"name":"Reviewer","profile":p})).unwrap();
        let (_, stored) = profile(&s, created["id"].as_str().unwrap()).unwrap();
        assert_eq!(stored.avatar, "shield");
        let mut invalid = stored;
        invalid.avatar = "<script>".into();
        assert!(validate_profile(&s, &invalid).is_err());
    }
    #[test]
    fn invalid_plans_and_secrets_are_rejected() {
        assert!(reject_secrets("password=secret").is_err());
        for p in [
            "../escape",
            ".env",
            "C:/file",
            "secrets.json",
            "a/id_rsa",
            "a/file.key",
            "a\nb",
        ] {
            assert!(relative_parts(p).is_err(), "{p}")
        }
        assert!(relative_parts("src/main.rs").is_ok());
        let temp = tempfile::tempdir().unwrap();
        let root = PortableRoot::open(temp.path()).unwrap();
        let s = Store::open(&root).unwrap();
        let plan: Plan = serde_json::from_value(
            json!({"steps":[{"key":"one","tool":"shell","args":{},"depends_on":[]}]}),
        )
        .unwrap();
        assert!(validate_plan(&s, &root, "agent", &plan, &[], &[], &[], &[], &[]).is_err());
        let cyclic:Plan=serde_json::from_value(json!({"steps":[{"key":"one","tool":"math.calculate","args":{"operation":"sum","values":[1,2]},"depends_on":["one"]}]})).unwrap();
        assert!(validate_plan(&s, &root, "agent", &cyclic, &[], &[], &[], &[], &[]).is_err());
        assert_eq!(
            calculate(&json!({"operation":"mean","values":[2,4]})).unwrap()["value"],
            3.0
        );
    }
    #[cfg(any(target_os = "linux", windows))]
    #[tokio::test]
    async fn watched_folder_deduplicates_and_ignores_revoked_grants() {
        let temp = tempfile::tempdir().unwrap();
        let root = PortableRoot::open(temp.path().join("drive")).unwrap();
        let s = Store::open(&root).unwrap();
        s.set_setting("asuras.enabled", "true").unwrap();
        s.set_setting("asuras.background", "true").unwrap();
        let a = create_agent(&s, &json!({"name":"Watcher","brief":"Review"})).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let dir = temp.path().join("input");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("a.txt"), "one").unwrap();
        let rid = grant(&s, &root, &json!({"agent_id":a,"path":dir,"confirm":true})).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let routine=routine(&s,&json!({"agent_id":a,"name":"Watch","objective":"Review","kind":"file","resource_id":rid,"interval_seconds":30})).unwrap()["id"].as_str().unwrap().to_owned();
        s.conn
            .execute(
                "UPDATE asura_routines SET enabled=1,next_due=0 WHERE id=?1",
                [&routine],
            )
            .unwrap();
        tick(&root).unwrap();
        fs::write(dir.join("a.txt"), "changed").unwrap();
        s.conn
            .execute(
                "UPDATE asura_routines SET next_due=0 WHERE id=?1",
                [&routine],
            )
            .unwrap();
        tick(&root).unwrap();
        s.conn
            .execute(
                "UPDATE asura_routines SET next_due=0 WHERE id=?1",
                [&routine],
            )
            .unwrap();
        tick(&root).unwrap();
        let n: i64 = s
            .conn
            .query_row("SELECT count(*) FROM asura_triggers", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        s.conn
            .execute("UPDATE asura_resources SET revoked=1 WHERE id=?1", [rid])
            .unwrap();
        s.conn
            .execute(
                "UPDATE asura_routines SET next_due=0 WHERE id=?1",
                [&routine],
            )
            .unwrap();
        tick(&root).unwrap();
        let enabled: bool = s
            .conn
            .query_row(
                "SELECT enabled FROM asura_routines WHERE id=?1",
                [routine],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!enabled);
    }
}
