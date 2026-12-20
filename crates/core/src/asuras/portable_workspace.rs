//! Per-agent portable directories require explicit authorization on each host.
use super::*;

pub(super) fn dispatch(s: &Store, root: &PortableRoot, v: &Value, op: &str) -> Result<Value> {
    let agent = field(v, "agent_id", 100)?;
    profile(s, agent)?;
    ensure!(uuid::Uuid::parse_str(agent).is_ok(), "Invalid agent ID");
    let relative = format!("state/asura-workspaces/{agent}");
    let path = root.resolve(&relative)?;
    let existing: Option<String> = s
        .conn
        .query_row(
            "SELECT resource_id FROM asura_workspaces WHERE agent_id=?1",
            [agent],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    if op == "workspace.status" {
        return Ok(json!({"path":path,"resource_id":existing,"portable":true}));
    }
    ensure!(v["confirm"] == true, "Confirm workspace access");
    ensure!(
        cfg!(any(target_os = "linux", windows)),
        "Scoped filesystem unavailable"
    );
    // Refuse symlinks at any component, including dangling links.
    let mut p = root.path.clone();
    for part in relative.split('/') {
        p.push(part);
        match fs::symlink_metadata(&p) {
            Ok(m) => ensure!(!m.file_type().is_symlink(), "Unsafe workspace path"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    fs::create_dir_all(&path)?;
    ensure!(path.canonicalize()? == path, "Unsafe workspace path");
    if let Some(id) = existing.as_deref() {
        if let Ok((old, identity)) = resource(s, root, agent, id) {
            if old == path && root_identity(&path)? == identity {
                return Ok(json!({"resource_id":id,"path":path}));
            }
        }
    }
    let tx = s.conn.unchecked_transaction()?;
    let grant_result = grant(
        s,
        root,
        &json!({"agent_id":agent,"path":path,"confirm":true}),
    )?;
    let rid = grant_result["id"]
        .as_str()
        .context("Missing workspace grant")?;
    if let Some(old) = existing {
        tx.execute(
            "UPDATE asura_resources SET revoked=1 WHERE id=?1 AND agent_id=?2",
            params![old, agent],
        )?;
    }
    tx.execute("INSERT INTO asura_workspaces VALUES (?1,?2) ON CONFLICT(agent_id) DO UPDATE SET resource_id=excluded.resource_id",params![agent,rid])?;
    tx.commit()?;
    Ok(json!({"resource_id":rid,"path":path}))
}
