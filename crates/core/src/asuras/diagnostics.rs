//! Support diagnostics contain aggregates and explicitly selected numeric fields only.
use super::*;

pub(super) async fn doctor(root: &PortableRoot, rt: &Runtime) -> Result<Value> {
    let runtime = rt.status().await;
    let host = hardware::scan(root);
    let storage = root.info();
    let s = Store::open(root)?;
    let check: String = s.conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    let version: i64 = s.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let runs = rows(&s, "SELECT CASE WHEN status IN ('queued','preparing','planning','running','verifying','planned','paused','blocked','interrupted','cancelled','succeeded','awaiting_clarification') THEN status ELSE 'other' END AS status,count(*) AS count FROM asura_runs GROUP BY 1", &[])?;
    let effects = rows(&s, "SELECT CASE WHEN state IN ('dispatched','uncertain','verified','failed','reconciled') THEN state ELSE 'other' END AS state,count(*) AS count FROM asura_effects GROUP BY 1", &[])?;
    let approvals = rows(&s, "SELECT CASE WHEN state IN ('pending','approved','denied','consumed') THEN state ELSE 'other' END AS state,count(*) AS count FROM asura_approvals GROUP BY 1", &[])?;
    let triggers = rows(&s, "SELECT CASE WHEN state IN ('queued','missed','failed','skipped') THEN state ELSE 'other' END AS state,count(*) AS count FROM asura_triggers GROUP BY 1", &[])?;
    let models: i64 = s
        .conn
        .query_row("SELECT count(*) FROM model_variants", [], |r| r.get(0))?;
    let grants: i64 = s.conn.query_row(
        "SELECT count(*) FROM asura_resources WHERE revoked=0",
        [],
        |r| r.get(0),
    )?;
    let telemetry = rows(&s, "SELECT count(*) AS samples,avg(CASE WHEN json_valid(payload) THEN json_extract(payload,'$.elapsed_ms') END) AS average_elapsed_ms FROM asura_events WHERE kind='inference.completed'", &[])?;
    let backups = fs::read_dir(root.path.join("backups"))
        .map(|entries| entries.filter_map(Result::ok).count())
        .unwrap_or(0);
    let backend = runtime["config"]["backend"]
        .as_str()
        .filter(|b| ["cpu", "cuda", "vulkan", "auto"].contains(b))
        .unwrap_or("unknown");
    Ok(json!({
        "schema":"asuras.diagnostics/v1","version":env!("CARGO_PKG_VERSION"),
        "database":if check=="ok" {"ok"} else {"failed"},"schema_version":version,
        "enabled":enabled(&s)?,"background":s.setting("asuras.background")?.as_deref()==Some("true"),
        "network_enabled":s.setting("asuras.network")?.as_deref()==Some("true"),
        "host":{"os":host.os,"architecture":host.architecture,"ram_total_bytes":host.memory.total_bytes,
            "ram_available_bytes":host.memory.available_bytes,"gpu_count":host.gpus.len(),
            "storage_total_bytes":storage.total_bytes,"storage_free_bytes":storage.free_bytes,"storage_read_only":storage.read_only},
        "runtime":{"state":if runtime["state"]=="ready" {"ready"} else {"unloaded"},
            "backend":backend,"context_tokens":runtime["config"]["context_tokens"].as_u64(),
            "threads":runtime["config"]["threads"].as_u64(),"installed_models":models},
        "capabilities":{"filesystem":cfg!(any(target_os="linux",windows)),"sandboxed_commands":sandbox::available(),
            "external_connectors":false,"browser_automation":false,"credential_vault":false},
        "runs":runs,"effects":effects,"approvals":approvals,"triggers":triggers,
        "active_resource_grants":grants,"backup_entries":backups,"inference":telemetry,
        "redacted":true
    }))
}

// Only low-level telemetry is eligible. Decisions, effects, reports and transcripts remain.
pub(super) fn prune(s: &Store, v: &Value, execute: bool) -> Result<Value> {
    let before = field(v, "before", 100)?;
    let cutoff = chrono::DateTime::parse_from_rfc3339(before)?.with_timezone(&chrono::Utc);
    ensure!(
        cutoff <= chrono::Utc::now() - chrono::Duration::days(7),
        "Keep at least seven days of telemetry"
    );
    let cutoff = cutoff.to_rfc3339();
    let tx = s.conn.unchecked_transaction()?;
    let ids: Vec<i64> = {
        let mut stmt = s.conn.prepare("SELECT e.seq FROM asura_events e JOIN asura_runs r ON r.id=e.run_id WHERE e.kind IN ('inference.completed','planning.directory') AND r.status IN ('succeeded','blocked','cancelled','interrupted') AND julianday(e.created_at)<julianday(?1) ORDER BY e.seq LIMIT 10000")?;
        let values = stmt
            .query_map([&cutoff], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        values
    };
    let token = digest(&serde_json::to_vec(&json!({"before":cutoff,"events":ids}))?);
    if !execute {
        return Ok(
            json!({"before":cutoff,"count":ids.len(),"token":token,"scope":"completed-run telemetry only"}),
        );
    }
    ensure!(
        v["confirm"] == true && v["token"] == token,
        "Review the current telemetry deletion preview"
    );
    for seq in &ids {
        s.conn
            .execute("DELETE FROM asura_events WHERE seq=?1", [seq])?;
    }
    event(
        s,
        None,
        None,
        "diagnostics.pruned",
        json!({"count":ids.len()}),
    )?;
    tx.commit()?;
    Ok(json!({"deleted":ids.len(),"transcripts_unchanged":true}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn support_export_and_pruning_preserve_private_and_audit_data() {
        let temp = tempfile::tempdir().unwrap();
        let root = PortableRoot::open(temp.path().join("private-path")).unwrap();
        let s = Store::open(&root).unwrap();
        s.set_setting("asuras.enabled", "true").unwrap();
        let agent = create_agent(
            &s,
            &json!({"name":"PrivateName","brief":"Private instructions"}),
        )
        .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let job = submit(
            &s,
            &json!({"agent_id":agent,"objective":"Private task"}),
            None,
        )
        .unwrap();
        let run = job["run_id"].as_str().unwrap();
        s.conn
            .execute(
                "UPDATE asura_runs SET status='succeeded' WHERE id=?1",
                [run],
            )
            .unwrap();
        for kind in ["inference.completed", "approval.decided"] {
            event(
                &s,
                Some(run),
                Some(&agent),
                kind,
                json!({"secret":"PrivateToken","elapsed_ms":10}),
            )
            .unwrap();
        }
        s.conn
            .execute(
                "UPDATE asura_events SET created_at='2020-01-01T00:00:00+00:00' WHERE run_id=?1",
                [run],
            )
            .unwrap();
        let report = doctor(&root, &Runtime::new(root.clone()))
            .await
            .unwrap()
            .to_string();
        for private in [
            "PrivateName",
            "Private instructions",
            "Private task",
            "PrivateToken",
            "private-path",
            run,
            &agent,
        ] {
            assert!(!report.contains(private));
        }
        let before = "2021-01-01T00:00:00Z";
        let preview = prune(&s, &json!({"before":before}), false).unwrap();
        assert_eq!(preview["count"], 1);
        assert!(prune(
            &s,
            &json!({"before":before,"token":"wrong","confirm":true}),
            true
        )
        .is_err());
        assert_eq!(
            prune(
                &s,
                &json!({"before":before,"token":preview["token"],"confirm":true}),
                true
            )
            .unwrap()["deleted"],
            1
        );
        let retained: i64 = s
            .conn
            .query_row(
                "SELECT count(*) FROM asura_events WHERE run_id=?1 AND kind='approval.decided'",
                [run],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(retained, 1);
    }
}
