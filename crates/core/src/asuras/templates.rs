//! Portable, reviewable agent templates. Imported permissions are requests only.
use super::*;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Template {
    schema: String,
    template_id: String,
    version: String,
    name: String,
    license: String,
    author: String,
    profile: Profile,
    permission_requests: Vec<String>,
    skills: Vec<Skill>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Skill {
    name: String,
    procedure: Value,
}
fn check(s: &Store, t: &Template) -> Result<()> {
    ensure!(t.schema == "asuras.template/v1", "Unknown template schema");
    ensure!(
        !t.template_id.is_empty()
            && t.template_id.len() <= 100
            && t.template_id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-'),
        "Invalid template ID"
    );
    let version: Vec<_> = t.version.split('.').collect();
    ensure!(
        version.len() == 3 && version.iter().all(|n| n.parse::<u32>().is_ok()),
        "Invalid template version"
    );
    for x in [&t.name, &t.license, &t.author] {
        ensure!(
            !x.trim().is_empty() && x.len() <= 100 && !x.contains('\0'),
            "Invalid template metadata"
        );
    }
    ensure!(
        t.profile.model_mode == "inherit" && t.profile.variant_id.is_none(),
        "Templates must inherit the local model"
    );
    validate_profile(s, &t.profile)?;
    ensure!(
        t.permission_requests.len() <= 16
            && t.permission_requests
                .iter()
                .all(|n| tools::NAMES.contains(&n.as_str())),
        "Invalid permission request"
    );
    ensure!(t.skills.len() <= 16, "Too many template skills");
    for skill in &t.skills {
        ensure!(
            !skill.name.trim().is_empty() && skill.name.len() <= 100,
            "Invalid skill name"
        );
        validate_skill_body(&skill.procedure.to_string())?;
    }
    let raw = serde_json::to_string(t)?;
    ensure!(raw.len() <= MAX_TEXT, "Template exceeds size limit");
    reject_secrets(&raw)?;
    Ok(())
}
pub(super) fn dispatch(s: &Store, v: &Value, op: &str) -> Result<Value> {
    if op == "template.export" {
        ensure!(v["confirm"] == true, "Review template export");
        let agent = field(v, "agent_id", 100)?;
        let (_, mut p) = profile(s, agent)?;
        p.model_mode = "inherit".into();
        p.variant_id = None;
        let name: String =
            s.conn
                .query_row("SELECT name FROM asura_agents WHERE id=?1", [agent], |r| {
                    r.get(0)
                })?;
        let mut skills = Vec::new();
        if let Some(ids) = v["skill_ids"].as_array() {
            ensure!(ids.len() <= 16, "Too many skills");
            for id in ids {
                let sid = id.as_str().context("Invalid skill ID")?;
                let (name,body):(String,String)=s.conn.query_row(
                    "SELECT name,body FROM asura_skills WHERE id=?1 AND agent_id=?2 AND status='approved'",
                    params![sid,agent],|r|Ok((r.get(0)?,r.get(1)?)))?;
                let mut procedure = validate_skill_body(&body)?;
                if !body.trim_start().starts_with('{') {
                    procedure["license"] = json!("User provided");
                }
                skills.push(Skill { name, procedure });
            }
        }
        let requests: Vec<String> = if let Some(requests) = v.get("permission_requests") {
            serde_json::from_value(requests.clone())?
        } else {
            Vec::new()
        };
        let t = Template {
            schema: "asuras.template/v1".into(),
            template_id: format!("agent-{}", &digest(name.as_bytes())[..16]),
            version: "1.0.0".into(),
            name,
            license: field(v, "license", 100)?.into(),
            author: field(v, "author", 100)?.into(),
            profile: p,
            permission_requests: requests,
            skills,
        };
        check(s, &t)?;
        let manifest = serde_json::to_value(&t)?;
        return Ok(
            json!({"sha256":digest(&serde_json::to_vec(&manifest)?),"manifest":manifest,"trust":"unsigned"}),
        );
    }
    let manifest = &v["manifest"];
    ensure!(
        digest(&serde_json::to_vec(manifest)?) == field(v, "sha256", 64)?,
        "Template checksum mismatch"
    );
    let t: Template = serde_json::from_value(manifest.clone())?;
    check(s, &t)?;
    if op == "template.preview" {
        return Ok(
            json!({"name":t.name,"version":t.version,"license":t.license,"author":t.author,
            "permission_requests":t.permission_requests,"skill_count":t.skills.len(),"trust":"unsigned",
            "grants_created":false,"memory_imported":false}),
        );
    }
    ensure!(
        op == "template.import" && v["confirm"] == true,
        "Review and confirm template import"
    );
    let agent = id();
    let time = now();
    let tx = s.conn.unchecked_transaction()?;
    // Imported templates never grant resources, connect accounts, or enable routines.
    let primary: i64 = tx.query_row(
        "SELECT count(*) FROM asura_agents WHERE status='active' AND is_primary=1",
        [],
        |r| r.get(0),
    )?;
    tx.execute(
        "INSERT INTO asura_agents VALUES (?1,?2,'',?3,'active',?4,1,?5,?5)",
        params![agent, t.name, t.profile.avatar, primary == 0, time],
    )?;
    tx.execute(
        "INSERT INTO asura_profiles VALUES (?1,1,?2,?3)",
        params![agent, serde_json::to_string(&t.profile)?, time],
    )?;
    for skill in t.skills {
        let rev: i64 = tx.query_row(
            "SELECT coalesce(max(revision),0)+1 FROM asura_skills WHERE agent_id=?1 AND name=?2",
            params![agent, skill.name],
            |r| r.get(0),
        )?;
        tx.execute("INSERT INTO asura_skills(id,agent_id,name,revision,body,status,created_at) VALUES (?1,?2,?3,?4,?5,'draft',?6)",
            params![id(),agent,skill.name,rev,skill.procedure.to_string(),time])?;
    }
    tx.commit()?;
    event(
        s,
        None,
        Some(&agent),
        "template.imported",
        json!({"sha256":v["sha256"],"trust":"unsigned"}),
    )?;
    Ok(json!({"id":agent,"revision":1,"grants_created":false,"skills_status":"draft"}))
}
