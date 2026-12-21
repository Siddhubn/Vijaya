//! Reviewed declarative tools reuse the existing broker and cannot introduce code or privileges.
use super::*;

const BASES: &[&str] = &["fs.read_text", "fs.stat", "fs.checksum", "math.calculate"];

#[derive(Clone)]
pub(super) struct Definition {
    pub id: String,
    pub base: String,
    pub description: String,
    pub mcp_schema: Option<Value>,
}

pub(super) fn selected(s: &Store, agent: &str, ids: &[String]) -> Result<Vec<Definition>> {
    ensure!(ids.len() <= 8, "Too many custom tools");
    let mut seen = std::collections::HashSet::new();
    ids.iter().map(|id| {
        ensure!(seen.insert(id), "Duplicate custom tool");
        let (base, description, status, raw): (String, String, String, String) = s.conn.query_row(
            "SELECT base_tool,description,status,fixture_json FROM asura_custom_tools WHERE id=?1 AND agent_id=?2",
            params![id, agent], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        ).context("Custom tool does not belong to this agent")?;
        ensure!(status == "approved" && (BASES.contains(&base.as_str()) || (base=="mcp.call" && id.starts_with("mcp."))), "Custom tool is not approved");
        let mcp_schema=if base=="mcp.call" {
            let data:Value=serde_json::from_str(&raw)?;
            Some(mcp::schema_for(&data["descriptor"])?)
        } else {None};
        Ok(Definition { id: id.clone(), base, description, mcp_schema })
    }).collect()
}

pub(super) fn for_run_ids(s: &Store, run: &str) -> Result<Vec<String>> {
    let mut stmt = s.conn.prepare("SELECT c.tool_id FROM asura_task_custom_tools c JOIN asura_runs r ON r.task_id=c.task_id WHERE r.id=?1 ORDER BY c.tool_id")?;
    let ids = stmt
        .query_map([run], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(ids)
}

pub(super) fn schema(mut schema: Value, definitions: &[Definition]) -> Value {
    let variants = schema["properties"]["steps"]["items"]["anyOf"].as_array_mut();
    if let Some(variants) = variants {
        let builtins = variants.clone();
        for definition in definitions {
            if let Some(args) = &definition.mcp_schema {
                let string = json!({"type":"string","maxLength":512});
                variants.push(json!({"type":"object","properties":{
                    "key":string,"tool":{"type":"string","enum":[definition.id]},
                    "args":args,"depends_on":{"type":"array","items":string,"maxItems":8}},
                    "required":["key","tool","args","depends_on"],"additionalProperties":false}));
                continue;
            }
            if let Some(mut variant) = builtins
                .iter()
                .find(|v| v["properties"]["tool"]["enum"][0] == definition.base)
                .cloned()
            {
                variant["properties"]["tool"]["enum"] = json!([definition.id]);
                variants.push(variant);
            }
        }
    }
    schema
}

pub(super) fn normalize(plan: &mut Plan, definitions: &[Definition]) -> Vec<Value> {
    let mut used = Vec::new();
    for step in &mut plan.steps {
        if let Some(d) = definitions.iter().find(|d| d.id == step.tool) {
            used.push(json!({"step":step.key,"custom_tool":d.id,"base_tool":d.base}));
            if d.mcp_schema.is_some() {
                let args = step.args.clone();
                step.args = json!({"tool_id":d.id,"arguments":args});
            }
            step.tool = d.base.clone();
        }
    }
    used
}

pub(super) fn dispatch(s: &Store, v: &Value, op: &str) -> Result<Value> {
    let agent = field(v, "agent_id", 100)?;
    profile(s, agent)?;
    if op == "custom-tool.list" {
        return rows(s, "SELECT id,name,revision,base_tool,description,status,test_result FROM asura_custom_tools WHERE agent_id=?1 ORDER BY name,revision DESC LIMIT 100", &[&agent]);
    }
    if op == "custom-tool.create" {
        let name = field(v, "name", 80)?;
        let base = field(v, "base_tool", 100)?;
        let description = field(v, "description", 1000)?;
        ensure!(
            BASES.contains(&base),
            "Only reviewed read-only built-ins are supported"
        );
        let fixture = &v["fixture"];
        ensure!(
            fixture.is_object()
                && fixture.get("args").is_some()
                && fixture.get("expected").is_some(),
            "A synthetic fixture with args and expected is required"
        );
        reject_secrets(description)?;
        ensure!(
            fixture.to_string().len() <= MAX_TEXT,
            "Fixture exceeds limit"
        );
        reject_secrets(&fixture.to_string())?;
        let revision: i64 = s.conn.query_row(
            "SELECT coalesce(max(revision),0)+1 FROM asura_custom_tools WHERE agent_id=?1 AND name=?2",
            params![agent,name], |r| r.get(0))?;
        let tid = format!("custom.{}", id());
        s.conn.execute(
            "INSERT INTO asura_custom_tools VALUES (?1,?2,?3,?4,?5,?6,?7,'draft',NULL,?8)",
            params![
                tid,
                agent,
                name,
                revision,
                base,
                description,
                fixture.to_string(),
                now()
            ],
        )?;
        event(
            s,
            None,
            Some(agent),
            "custom-tool.created",
            json!({"id":tid,"revision":revision}),
        )?;
        return Ok(json!({"id":tid,"revision":revision,"status":"draft"}));
    }
    let tid = field(v, "id", 100)?;
    let (base, raw, status): (String, String, String) = s.conn.query_row(
        "SELECT base_tool,fixture_json,status FROM asura_custom_tools WHERE id=?1 AND agent_id=?2",
        params![tid, agent],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    ensure!(BASES.contains(&base.as_str()), "Invalid custom tool base");
    let next = match op {
        "custom-tool.test" => {
            ensure!(status == "draft", "Only drafts can be tested");
            let fixture: Value = serde_json::from_str(&raw)?;
            let manifest = json!({"required_tools":[base],"fixtures":[
                {"tool":base,"args":fixture["args"],"expected":fixture["expected"]}
            ]});
            let result = controls::test_skill(&manifest)?;
            s.conn.execute(
                "UPDATE asura_custom_tools SET test_result=?1 WHERE id=?2",
                params![result.to_string(), tid],
            )?;
            "tested"
        }
        "custom-tool.approve" => {
            ensure!(
                status == "tested" && v["confirm"] == true,
                "Review the tested tool first"
            );
            "approved"
        }
        "custom-tool.revoke" => {
            ensure!(v["confirm"] == true, "Confirm tool revocation");
            "revoked"
        }
        _ => bail!("Unknown custom tool operation"),
    };
    ensure!(
        s.conn.execute(
            "UPDATE asura_custom_tools SET status=?1 WHERE id=?2 AND status=?3",
            params![next, tid, status],
        )? == 1,
        "Custom tool changed during review"
    );
    event(s, None, Some(agent), op, json!({"id":tid,"status":next}))?;
    Ok(json!({"id":tid,"status":next}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::VecDeque, future::Future, pin::Pin, sync::Mutex};

    struct Fixture(Mutex<VecDeque<String>>);
    impl ModelProvider for Fixture {
        fn resolve(&self, _: &PortableRoot, _: &Profile) -> Result<String> {
            Ok("fixture".into())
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

    #[cfg(any(target_os = "linux", windows))]
    #[tokio::test]
    async fn reviewed_tool_is_scoped_and_revocation_blocks_pending_runs() {
        let temp = tempfile::tempdir().unwrap();
        let root = PortableRoot::open(temp.path().join("drive")).unwrap();
        let s = Store::open(&root).unwrap();
        s.set_setting("asuras.enabled", "true").unwrap();
        let a = create_agent(&s, &json!({"name":"A","brief":"Inspect files"})).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let b = create_agent(&s, &json!({"name":"B","brief":"Inspect files"})).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let draft = json!({"agent_id":a,"name":"File size","base_tool":"fs.stat","description":"Inspect file size",
            "fixture":{"args":{"text":"hello"},"expected":5}});
        assert!(dispatch(
            &s,
            &json!({"agent_id":a,"name":"Unsafe","base_tool":"shell.exec","description":"Run",
            "fixture":{"args":{},"expected":true}}),
            "custom-tool.create"
        )
        .is_err());
        let tid = dispatch(&s, &draft, "custom-tool.create").unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(selected(&s, &a, &[tid.clone()]).is_err());
        assert!(dispatch(
            &s,
            &json!({"agent_id":a,"id":tid,"confirm":true}),
            "custom-tool.approve"
        )
        .is_err());
        dispatch(&s, &json!({"agent_id":a,"id":tid}), "custom-tool.test").unwrap();
        dispatch(
            &s,
            &json!({"agent_id":a,"id":tid,"confirm":true}),
            "custom-tool.approve",
        )
        .unwrap();
        assert!(selected(&s, &b, &[tid.clone()]).is_err());
        let defs = selected(&s, &a, &[tid.clone()]).unwrap();
        let dir = temp.path().join("files");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("notes.txt"), "hello").unwrap();
        let rid = grant(&s, &root, &json!({"agent_id":a,"path":dir,"confirm":true})).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let schema = schema(
            tools::plan_schema(&[rid.clone()], &[], &[], &[], &[]),
            &defs,
        );
        assert!(schema.to_string().contains(&tid));
        let req = json!({"agent_id":a,"objective":"Review the supplied file metadata","resources":[rid],"custom_tools":[tid]});
        let run = submit(&s, &req, None).unwrap()["run_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let pending = submit(&s, &req, None).unwrap()["run_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let plan = json!({"steps":[{"key":"size","tool":tid,"args":{"resource_id":rid,"relative":"notes.txt"},"depends_on":[]}]});
        let model = Fixture(Mutex::new(VecDeque::from([
            plan.to_string(),
            "# File size\n5 bytes".into(),
        ])));
        assert_eq!(
            execute_with(&root, &model, &run).await.unwrap()["status"],
            "succeeded"
        );
        let event_count:i64=s.conn.query_row("SELECT count(*) FROM asura_events WHERE run_id=?1 AND kind='planning.custom_tools'",
            [&run],|r|r.get(0)).unwrap();
        assert_eq!(event_count, 1);
        dispatch(
            &s,
            &json!({"agent_id":a,"id":tid,"confirm":true}),
            "custom-tool.revoke",
        )
        .unwrap();
        assert!(execute_with(&root, &model, &pending).await.is_err());
        let status: String = s
            .conn
            .query_row(
                "SELECT status FROM asura_runs WHERE id=?1",
                [pending],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(status, "blocked");
        assert!(submit(&s, &req, None).is_err());
        lifecycle(&s, &json!({"id":a,"revision":1}), "archive").unwrap();
        let preview = deletion_preview(&s, &a).unwrap();
        assert_eq!(preview["preview"]["counts"]["custom_tools"], 1);
        delete_agent(
            &s,
            &root,
            &json!({"id":a,"token":preview["token"],"confirm":true}),
        )
        .unwrap();
        assert!(selected(&s, &a, &[tid]).is_err());
    }
}
