use super::*;

pub(super) fn report_extension(format: &str) -> Option<&'static str> {
    Some(match format {
        "markdown" => "md",
        "json" => "json",
        "csv" => "csv",
        "diff" => "diff",
        "text" => "txt",
        "python" => "py",
        "rust" => "rs",
        "typescript" => "ts",
        "javascript" => "js",
        "sql" => "sql",
        _ => return None,
    })
}

pub(super) fn validate_report(text: &str, format: &str) -> Result<()> {
    ensure!(
        !text.trim().is_empty() && text.len() <= MAX_TEXT,
        "Invalid artifact"
    );
    match format {
        "markdown" | "text" | "python" | "rust" | "typescript" | "javascript" | "sql" => {}
        "json" => {
            let value: Value = serde_json::from_str(text)?;
            ensure!(
                value.is_object() || value.is_array(),
                "JSON report must be an object or array"
            );
        }
        "csv" => {
            let mut reader = csv::ReaderBuilder::new()
                .has_headers(false)
                .from_reader(text.as_bytes());
            let mut count = 0;
            for record in reader.records() {
                let record = record?;
                ensure!(!record.is_empty(), "Empty CSV row");
                for cell in record.iter() {
                    let cell = cell.trim_start();
                    ensure!(
                        !cell.starts_with(['=', '+', '-', '@']) || cell.parse::<f64>().is_ok(),
                        "Unsafe spreadsheet formula"
                    );
                }
                count += 1;
            }
            ensure!(count > 0, "Empty CSV report");
        }
        "diff" => {
            ensure!(
                text.lines().any(|l| l.starts_with("--- "))
                    && text.lines().any(|l| l.starts_with("+++ "))
                    && text.lines().any(|l| l.starts_with("@@ ")),
                "Invalid unified diff"
            );
        }
        _ => bail!("Unsupported report format"),
    }
    Ok(())
}
pub(super) fn artifact_with_format(
    s: &Store,
    root: &PortableRoot,
    run: &str,
    agent: &str,
    text: &str,
    format: &str,
    sources: &[String],
) -> Result<Value> {
    validate_report(text, format)?;
    let extension = report_extension(format).context("Unsupported report format")?;
    ensure!(
        !text.trim().is_empty() && text.len() <= MAX_TEXT,
        "Invalid artifact"
    );
    root.validate_identity()?;
    let aid = id();
    let relative = format!("state/asura-artifacts/{aid}.{extension}");
    let dir = root.path.join("state/asura-artifacts");
    if dir.exists() {
        ensure!(
            !fs::symlink_metadata(&dir)?.file_type().is_symlink(),
            "Unsafe artifact directory"
        );
    }
    fs::create_dir_all(&dir)?;
    crate::storage::atomic_write(&root.resolve(&relative)?, text.as_bytes())?;
    let hash = digest(text.as_bytes());
    s.conn.execute(
        "INSERT INTO asura_artifacts VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
        params![
            aid,
            agent,
            run,
            "Task report",
            relative,
            hash,
            text.len() as i64,
            now()
        ],
    )?;
    s.conn.execute(
        "INSERT INTO asura_artifact_metadata VALUES (?1,?2,?3)",
        params![aid, format, serde_json::to_string(sources)?],
    )?;
    s.conn.execute(
        "INSERT INTO asura_artifact_revisions VALUES (?1,?1,NULL,1)",
        [&aid],
    )?;
    event(
        s,
        Some(run),
        Some(agent),
        "artifact.created",
        json!({"id":aid,"sha256":hash}),
    )?;
    Ok(json!({"id":aid,"sha256":hash,"size":text.len(),"format":format}))
}
pub(super) fn artifact_content(
    s: &Store,
    root: &PortableRoot,
    aid: &str,
) -> Result<(String, String)> {
    let (path, hash): (String, String) = s
        .conn
        .query_row(
            "SELECT relative_path,sha256 FROM asura_artifacts WHERE id=?1",
            [aid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .context("Artifact not found")?;
    let p = root.resolve(&path)?;
    ensure!(
        p.starts_with(root.path.join("state/asura-artifacts")),
        "Invalid artifact location"
    );
    let bytes = fs::read(p)?;
    ensure!(
        bytes.len() <= MAX_TEXT && digest(&bytes) == hash,
        "Artifact integrity check failed"
    );
    Ok((String::from_utf8(bytes)?, hash))
}
pub(super) fn create_scoped(parent: &Path, name: &str, identity: &str) -> Result<fs::File> {
    ensure!(relative_parts(name)?.len() == 1, "Invalid output name");
    let dir = open_scoped(parent, ".", true, identity)?;
    #[cfg(unix)]
    {
        use std::{
            ffi::CString,
            os::fd::{AsRawFd, FromRawFd},
        };
        let name = CString::new(name)?;
        let fd = unsafe {
            libc::openat(
                dir.as_raw_fd(),
                name.as_ptr(),
                libc::O_RDWR | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
                0o600,
            )
        };
        ensure!(fd >= 0, "Cannot create new output file");
        Ok(unsafe { fs::File::from_raw_fd(fd) })
    }
    #[cfg(windows)]
    {
        windows::create_file(&dir, name)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = dir;
        bail!("Safe file creation unavailable")
    }
}
pub(super) fn request_export(s: &Store, root: &PortableRoot, v: &Value) -> Result<Value> {
    ensure!(v["confirm"] == true, "Confirm export target");
    let aid = field(v, "artifact_id", 100)?;
    let (_, hash) = artifact_content(s, root, aid)?;
    let path = Path::new(field(v, "path", 4096)?);
    ensure!(
        path.is_absolute() && path.file_name().is_some() && !path.exists(),
        "Choose a new absolute output file"
    );
    let parent = path
        .parent()
        .context("Invalid destination")?
        .canonicalize()?;
    let target = parent.join(path.file_name().unwrap());
    let run: String = s.conn.query_row(
        "SELECT run_id FROM asura_artifacts WHERE id=?1",
        [aid],
        |r| r.get(0),
    )?;
    let agent: String = s.conn.query_row(
        "SELECT agent_id FROM asura_artifacts WHERE id=?1",
        [aid],
        |r| r.get(0),
    )?;
    let policy_revision = policy::check(s, &agent, "artifact.export")?;
    let action = json!({"kind":"artifact.export","artifact_id":aid,"sha256":hash,"target":target,"parent_identity":root_identity(&parent)?,"host":host(root),"policy_revision":policy_revision});
    let hash = digest(&serde_json::to_vec(&action)?);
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
        Some(&run),
        Some(&agent),
        "approval.requested",
        json!({"id":approval,"digest":hash}),
    )?;
    Ok(json!({"id":approval,"digest":hash,"action":action,"expires_at":expires}))
}
pub(super) fn decide(s: &Store, v: &Value) -> Result<Value> {
    let aid = field(v, "id", 100)?;
    let hash = field(v, "digest", 64)?;
    let decision = field(v, "decision", 20)?;
    ensure!(
        ["approve_once", "deny"].contains(&decision),
        "Invalid decision"
    );
    let state = if decision == "approve_once" {
        "approved"
    } else {
        "denied"
    };
    let n=s.conn.execute("UPDATE asura_approvals SET state=?1 WHERE id=?2 AND digest=?3 AND state='pending' AND expires_at>?4",params![state,aid,hash,now()])?;
    ensure!(n == 1, "Approval expired, changed or already decided");
    event(
        s,
        None,
        None,
        "approval.decided",
        json!({"id":aid,"state":state}),
    )?;
    Ok(json!({"state":state}))
}
pub(super) fn execute_export(s: &Store, root: &PortableRoot, v: &Value) -> Result<Value> {
    let aid = field(v, "id", 100)?;
    let hash = field(v, "digest", 64)?;
    let (raw,run,expires,state):(String,String,String,String)=s.conn.query_row("SELECT action_json,run_id,expires_at,state FROM asura_approvals WHERE id=?1 AND digest=?2",params![aid,hash],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).context("Approval not found")?;
    let _run_lock = lock_run(root, &run)?;
    ensure!(
        state == "approved" && expires > now() && digest(raw.as_bytes()) == hash,
        "Approval invalid or expired"
    );
    let action: Value = serde_json::from_str(&raw)?;
    let agent: String = s.conn.query_row(
        "SELECT agent_id FROM asura_approvals WHERE id=?1",
        [aid],
        |r| r.get(0),
    )?;
    policy::verify(s, &agent, "artifact.export", &action)?;
    ensure!(
        action["host"] == host(root),
        "Approval belongs to another host"
    );
    let (text, actual) = artifact_content(s, root, field(&action, "artifact_id", 100)?)?;
    ensure!(action["sha256"] == actual, "Artifact changed");
    let path = PathBuf::from(field(&action, "target", 4096)?);
    ensure!(
        path.parent().context("Invalid target")?.canonicalize()? == path.parent().unwrap(),
        "Destination changed"
    );
    let tx = s.conn.unchecked_transaction()?;
    policy::verify(s, &agent, "artifact.export", &action)?;
    ensure!(
        tx.execute(
            "UPDATE asura_approvals SET state='consumed' WHERE id=?1 AND state='approved'",
            [aid]
        )? == 1,
        "Approval already used"
    );
    tx.execute(
        "INSERT INTO asura_effects VALUES (?1,?2,?3,'dispatched',NULL,?4)",
        params![id(), run, hash, now()],
    )?;
    tx.commit()?;
    use std::io::Write;
    let result = (|| -> Result<()> {
        let mut f = create_scoped(
            path.parent().context("Invalid target")?,
            path.file_name()
                .and_then(|n| n.to_str())
                .context("Invalid output name")?,
            field(&action, "parent_identity", 200)?,
        )?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        Ok(())
    })();
    let status = if result.is_ok() {
        "verified"
    } else {
        "uncertain"
    };
    s.conn.execute(
        "UPDATE asura_effects SET state=?1,receipt=?2 WHERE digest=?3",
        params![
            status,
            if result.is_ok() {
                "File created"
            } else {
                "Inspect destination before retrying"
            },
            hash
        ],
    )?;
    event(
        s,
        Some(&run),
        None,
        "export.result",
        json!({"state":status}),
    )?;
    result?;
    Ok(json!({"state":status}))
}
pub(super) fn snapshot_tree(source: &Path, identity: &str, destination: &Path) -> Result<String> {
    use std::io::Read;
    let mut manifest = Vec::<(String, String)>::new();
    let mut total = 0usize;
    let mut queue = std::collections::VecDeque::from([(".".to_owned(), 0usize)]);
    while let Some((rel, depth)) = queue.pop_front() {
        let dir = open_scoped(source, &rel, true, identity)?;
        for entry in list_scoped(&dir)? {
            let name = entry["name"].as_str().unwrap_or("");
            if relative_parts(name).is_err() {
                continue;
            }
            let child = if rel == "." {
                name.to_owned()
            } else {
                format!("{rel}/{name}")
            };
            if entry["directory"] == true {
                if depth < 8 {
                    queue.push_back((child, depth + 1));
                }
                continue;
            }
            let ext = Path::new(name)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ![
                "py", "json", "txt", "md", "csv", "toml", "yaml", "yml", "ini", "cfg",
            ]
            .contains(&ext.as_str())
            {
                continue;
            }
            let f = open_scoped(source, &child, false, identity)?;
            if !f.metadata()?.is_file() {
                continue;
            }
            let mut bytes = Vec::new();
            f.take((MAX_TEXT + 1) as u64).read_to_end(&mut bytes)?;
            ensure!(bytes.len() <= MAX_TEXT, "Snapshot file exceeds limit");
            total += bytes.len();
            ensure!(
                total <= 16 * 1024 * 1024 && manifest.len() < 1000,
                "Snapshot exceeds limits"
            );
            let out = destination.join(&child);
            fs::create_dir_all(out.parent().context("Invalid snapshot path")?)?;
            use std::io::Write;
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(out)?
                .write_all(&bytes)?;
            manifest.push((child, digest(&bytes)));
        }
    }
    manifest.sort();
    Ok(digest(&serde_json::to_vec(&manifest)?))
}
pub(super) fn snapshot_digest(dir: &Path) -> Result<String> {
    fn walk(
        base: &Path,
        dir: &Path,
        out: &mut Vec<(String, String)>,
        total: &mut usize,
    ) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let ty = entry.file_type()?;
            ensure!(!ty.is_symlink(), "Snapshot links forbidden");
            if ty.is_dir() {
                walk(base, &entry.path(), out, total)?;
            } else {
                ensure!(ty.is_file(), "Invalid snapshot entry");
                let bytes = fs::read(entry.path())?;
                *total += bytes.len();
                ensure!(
                    *total <= 16 * 1024 * 1024 && out.len() < 1000,
                    "Snapshot exceeds limits"
                );
                out.push((
                    entry
                        .path()
                        .strip_prefix(base)?
                        .to_string_lossy()
                        .replace('\\', " /".trim()),
                    digest(&bytes),
                ));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out, &mut 0)?;
    out.sort();
    Ok(digest(&serde_json::to_vec(&out)?))
}
pub(super) fn request_test(s: &Store, root: &PortableRoot, v: &Value) -> Result<Value> {
    ensure!(v["confirm"] == true, "Confirm isolated test snapshot");
    ensure!(sandbox::available(), "Verified Linux sandbox unavailable");
    let run = field(v, "run_id", 100)?;
    let rid = field(v, "resource_id", 100)?;
    let agent: String = s.conn.query_row(
        "SELECT t.agent_id FROM asura_runs r JOIN asura_tasks t ON t.id=r.task_id WHERE r.id=?1",
        [run],
        |r| r.get(0),
    )?;
    let policy_revision = policy::check(s, &agent, "test.run")?;
    let (source, identity) = resource(s, root, &agent, rid)?;
    let snapshot = id();
    let relative = format!("state/asura-sandboxes/{snapshot}");
    let dir = root.resolve(&relative)?;
    fs::create_dir_all(dir.parent().unwrap())?;
    fs::create_dir(&dir)?;
    let hash = match snapshot_tree(&source, &identity, &dir) {
        Ok(h) => h,
        Err(e) => {
            let _ = fs::remove_dir_all(&dir);
            return Err(e);
        }
    };
    let action = json!({"kind":"test.run","command":"python3 -I -B -m unittest discover -s /work",
      "snapshot":relative,"sha256":hash,"binary_sha256":sandbox::binary_hash()?,"resource_id":rid,"host":host(root),"policy_revision":policy_revision});
    let hash = digest(&serde_json::to_vec(&action)?);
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
        Some(&agent),
        "approval.requested",
        json!({"id":approval,"digest":hash}),
    )?;
    Ok(json!({"id":approval,"digest":hash,"action":action,"expires_at":expires}))
}
pub(super) async fn execute_test(root: &PortableRoot, v: &Value) -> Result<Value> {
    let aid = field(v, "id", 100)?;
    let hash = field(v, "digest", 64)?;
    let (raw, run, agent, expires, state) = {
        let s = Store::open(root)?;
        let row:(String,String,String,String,String)=s.conn.query_row("SELECT action_json,run_id,agent_id,expires_at,state FROM asura_approvals WHERE id=?1 AND digest=?2",params![aid,hash],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
        row
    };
    let _run_lock = lock_run(root, &run)?;
    ensure!(
        state == "approved" && expires > now() && digest(raw.as_bytes()) == hash,
        "Approval invalid"
    );
    let action: Value = serde_json::from_str(&raw)?;
    policy::verify(&Store::open(root)?, &agent, "test.run", &action)?;
    ensure!(
        action["kind"] == "test.run"
            && action["host"] == host(root)
            && action["binary_sha256"] == sandbox::binary_hash()?
            && sandbox::available(),
        "Sandbox capability changed"
    );
    let rel = field(&action, "snapshot", 200)?;
    ensure!(
        rel.starts_with("state/asura-sandboxes/")
            && uuid::Uuid::parse_str(rel.trim_start_matches("state/asura-sandboxes/")).is_ok(),
        "Invalid snapshot"
    );
    let dir = root.resolve(rel)?;
    ensure!(
        action["sha256"] == snapshot_digest(&dir)?,
        "Snapshot changed"
    );
    {
        let s = Store::open(root)?;
        resource(&s, root, &agent, field(&action, "resource_id", 100)?)?;
        let tx = s.conn.unchecked_transaction()?;
        policy::verify(&s, &agent, "test.run", &action)?;
        ensure!(tx.execute("UPDATE asura_approvals SET state='consumed' WHERE id=?1 AND state='approved' AND expires_at>?2",params![aid,now()])?==1,"Approval already consumed");
        tx.execute(
            "INSERT INTO asura_effects VALUES (?1,?2,?3,'dispatched',NULL,?4)",
            params![id(), run, hash, now()],
        )?;
        tx.commit()?;
    }
    let result = sandbox::run(dir.clone()).await;
    let s = Store::open(root)?;
    let state = if result.is_ok() {
        "verified"
    } else {
        "uncertain"
    };
    let receipt = match &result {
        Ok(x) => x.to_string(),
        Err(_) => "Sandbox stopped or failed; inspect snapshot".into(),
    };
    s.conn.execute(
        "UPDATE asura_effects SET state=?1,receipt=?2 WHERE digest=?3",
        params![state, receipt, hash],
    )?;
    event(
        &s,
        Some(&run),
        Some(&agent),
        "test.result",
        json!({"state":state}),
    )?;
    if result.is_ok() {
        let _ = fs::remove_dir_all(dir);
    }
    result
}

pub(super) fn stage(
    s: &Store,
    root: &PortableRoot,
    agent: &str,
    run: Option<&str>,
    v: &Value,
) -> Result<Value> {
    use std::io::Read;
    profile(s, agent)?;
    let rid = field(v, "resource_id", 100)?;
    let rel = field(v, "relative", 1024)?;
    let after = v["content"]
        .as_str()
        .context("Missing replacement content")?;
    ensure!(after.len() <= MAX_TEXT, "Replacement exceeds limit");
    let (path, identity) = resource(s, root, agent, rid)?;
    let file = open_scoped(&path, rel, false, &identity)?;
    ensure!(file.metadata()?.is_file(), "Not a regular file");
    let mut bytes = Vec::new();
    file.take((MAX_TEXT + 1) as u64).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= MAX_TEXT, "Original file exceeds limit");
    let before = String::from_utf8(bytes)?;
    let preimage = digest(before.as_bytes());
    let hash = digest(after.as_bytes());
    let sid = id();
    s.conn.execute(
        "INSERT INTO asura_stages VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![
            sid,
            agent,
            run,
            rid,
            rel,
            preimage,
            hash,
            before,
            after,
            now()
        ],
    )?;
    event(
        s,
        run,
        Some(agent),
        "stage.created",
        json!({"id":sid,"sha256":hash}),
    )?;
    Ok(json!({"id":sid,"preimage_sha256":preimage,"sha256":hash}))
}
pub(super) fn request_apply(s: &Store, root: &PortableRoot, v: &Value) -> Result<Value> {
    ensure!(v["confirm"] == true, "Review the staged change first");
    let sid = field(v, "stage_id", 100)?;
    let (agent,run,rid,rel,pre,hash,before,after):(String,Option<String>,String,String,String,String,String,String)=s.conn.query_row(
        "SELECT agent_id,run_id,resource_id,relative_path,preimage_hash,content_hash,before_text,after_text FROM asura_stages WHERE id=?1",[sid],
        |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?,r.get(7)?)))?;
    let run = run.context("Stage must belong to a task run")?;
    let (path, identity) = resource(s, root, &agent, &rid)?;
    let policy_revision = policy::check(s, &agent, "fs.apply")?;
    let action = json!({"kind":"fs.apply","stage_id":sid,"resource_id":rid,"relative":rel,"target":path.join(&rel),
        "preimage_sha256":pre,"sha256":hash,"host":host(root),"diff":replacement_diff(&before,&after),"policy_revision":policy_revision});
    let hash = digest(&serde_json::to_vec(&action)?);
    let approval = id();
    let expires = (chrono::Utc::now() + chrono::Duration::minutes(10)).to_rfc3339();
    let _ = identity;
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
        Some(&run),
        Some(&agent),
        "approval.requested",
        json!({"id":approval,"digest":hash}),
    )?;
    Ok(json!({"id":approval,"digest":hash,"action":action,"expires_at":expires}))
}
pub(super) fn replacement_diff(before: &str, after: &str) -> String {
    let mut diff = String::from("--- original\n+++ staged\n");
    for l in before.lines() {
        diff.push('-');
        diff.push_str(l);
        diff.push('\n');
    }
    for l in after.lines() {
        diff.push('+');
        diff.push_str(l);
        diff.push('\n');
    }
    diff
}
pub(super) fn reconcile(s: &Store, root: &PortableRoot, v: &Value) -> Result<Value> {
    ensure!(v["confirm"] == true, "Confirm reconciliation");
    let eid = field(v, "id", 100)?;
    let (hash,state,raw,agent,run):(String,String,String,String,String)=s.conn.query_row(
      "SELECT e.digest,e.state,a.action_json,a.agent_id,e.run_id FROM asura_effects e JOIN asura_approvals a ON a.digest=e.digest WHERE e.id=?1",
      [eid],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
    ensure!(
        ["dispatched", "uncertain"].contains(&state.as_str()),
        "Effect already resolved"
    );
    let action: Value = serde_json::from_str(&raw)?;
    ensure!(
        action["host"] == host(root),
        "Effect belongs to another host"
    );
    let verified = if action["kind"] == "fs.apply" {
        let (path, identity) = resource(s, root, &agent, field(&action, "resource_id", 100)?)?;
        let f = open_scoped(&path, field(&action, "relative", 1024)?, false, &identity)?;
        use std::io::Read;
        let mut bytes = Vec::new();
        f.take((MAX_TEXT + 1) as u64).read_to_end(&mut bytes)?;
        bytes.len() <= MAX_TEXT && action["sha256"] == digest(&bytes)
    } else if action["kind"] == "artifact.export" {
        let target = Path::new(field(&action, "target", 4096)?);
        let name = target
            .file_name()
            .and_then(|x| x.to_str())
            .context("Invalid target")?;
        let f = open_scoped(
            target.parent().context("Invalid target")?,
            name,
            false,
            field(&action, "parent_identity", 200)?,
        )?;
        use std::io::Read;
        let mut bytes = Vec::new();
        f.take((MAX_TEXT + 1) as u64).read_to_end(&mut bytes)?;
        bytes.len() <= MAX_TEXT && action["sha256"] == digest(&bytes)
    } else {
        bail!("Unsupported effect")
    };
    if verified {
        s.conn.execute("UPDATE asura_effects SET state='verified',receipt='Destination checksum verified' WHERE id=?1 AND digest=?2",params![eid,hash])?;
        event(
            s,
            Some(&run),
            Some(&agent),
            "effect.reconciled",
            json!({"id":eid,"state":"verified"}),
        )?;
    }
    Ok(json!({"state":if verified{"verified"}else{"uncertain"},"replayed":false}))
}
pub(super) fn execute_apply(s: &Store, root: &PortableRoot, v: &Value) -> Result<Value> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let aid = field(v, "id", 100)?;
    let hash = field(v, "digest", 64)?;
    let (raw,run,agent,expires,state):(String,String,String,String,String)=s.conn.query_row(
        "SELECT action_json,run_id,agent_id,expires_at,state FROM asura_approvals WHERE id=?1 AND digest=?2",params![aid,hash],
        |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
    let _run_lock = lock_run(root, &run)?;
    ensure!(
        state == "approved" && expires > now() && digest(raw.as_bytes()) == hash,
        "Approval invalid or expired"
    );
    let action: Value = serde_json::from_str(&raw)?;
    policy::verify(s, &agent, "fs.apply", &action)?;
    ensure!(
        action["kind"] == "fs.apply" && action["host"] == host(root),
        "Wrong action or host"
    );
    let sid = field(&action, "stage_id", 100)?;
    let (rid,rel,pre,content,expected):(String,String,String,String,String)=s.conn.query_row(
        "SELECT resource_id,relative_path,preimage_hash,after_text,content_hash FROM asura_stages WHERE id=?1 AND agent_id=?2",params![sid,agent],
        |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
    ensure!(
        action["preimage_sha256"] == pre
            && action["sha256"] == expected
            && digest(content.as_bytes()) == expected
            && action["resource_id"] == rid
            && action["relative"] == rel,
        "Staged action changed"
    );
    let (path, identity) = resource(s, root, &agent, &rid)?;
    ensure!(action["target"] == json!(path.join(&rel)), "Target changed");
    let mut file = open_scoped_mode(&path, &rel, false, &identity, true)?;
    ensure!(file.metadata()?.is_file(), "Not a regular file");
    let mut original = Vec::new();
    (&mut file)
        .take((MAX_TEXT + 1) as u64)
        .read_to_end(&mut original)?;
    ensure!(
        original.len() <= MAX_TEXT && digest(&original) == pre,
        "Original file changed; request a new review"
    );
    let tx = s.conn.unchecked_transaction()?;
    policy::verify(s, &agent, "fs.apply", &action)?;
    ensure!(tx.execute("UPDATE asura_approvals SET state='consumed' WHERE id=?1 AND state='approved' AND expires_at>?2",params![aid,now()])?==1,"Approval already consumed");
    tx.execute(
        "INSERT INTO asura_effects VALUES (?1,?2,?3,'dispatched',NULL,?4)",
        params![id(), run, hash, now()],
    )?;
    tx.commit()?;
    let result = (|| -> Result<()> {
        // Re-read immediately before writing through the same validated handle.
        file.seek(SeekFrom::Start(0))?;
        let mut latest = Vec::new();
        (&mut file)
            .take((MAX_TEXT + 1) as u64)
            .read_to_end(&mut latest)?;
        ensure!(digest(&latest) == pre, "Original changed after approval");
        file.seek(SeekFrom::Start(0))?;
        file.write_all(content.as_bytes())?;
        file.set_len(content.len() as u64)?;
        file.sync_all()?;
        file.seek(SeekFrom::Start(0))?;
        let mut actual = Vec::new();
        file.read_to_end(&mut actual)?;
        ensure!(digest(&actual) == expected, "Write verification failed");
        Ok(())
    })();
    let state = if result.is_ok() {
        "verified"
    } else {
        "uncertain"
    };
    s.conn.execute(
        "UPDATE asura_effects SET state=?1,receipt=?2 WHERE digest=?3",
        params![
            state,
            if result.is_ok() {
                "Checksum verified"
            } else {
                "Inspect file before retry"
            },
            hash
        ],
    )?;
    event(
        s,
        Some(&run),
        Some(&agent),
        "apply.result",
        json!({"state":state}),
    )?;
    result?;
    Ok(json!({"state":state,"sha256":expected}))
}
