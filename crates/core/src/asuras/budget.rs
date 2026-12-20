//! Durable limits shared by a root run and all of its delegated descendants.
use super::*;

const MAX_CHILDREN: i64 = 3;
const MAX_TOOL_CALLS: i64 = 24;

fn root_run(s: &Store, run: &str) -> Result<String> {
    let mut current = run.to_owned();
    for _ in 0..3 {
        let parent: Option<String> = s
            .conn
            .query_row(
                "SELECT parent_id FROM asura_runs WHERE id=?1",
                [&current],
                |r| r.get(0),
            )
            .context("Run not found")?;
        match parent {
            Some(id) => current = id,
            None => return Ok(current),
        }
    }
    bail!("Invalid delegation ancestry")
}

fn initialize(s: &Store, root: &str) -> Result<()> {
    // Include existing descendants and checkpoints when upgrading an in-progress run.
    s.conn.execute("WITH RECURSIVE tree(id) AS (SELECT ?1 UNION ALL SELECT r.id FROM asura_runs r JOIN tree t ON r.parent_id=t.id)
        INSERT OR IGNORE INTO asura_run_budgets(root_run_id,tool_calls,children,started_at)
        SELECT ?1,(SELECT count(*) FROM asura_steps WHERE run_id IN (SELECT id FROM tree)),
        (SELECT count(*)-1 FROM tree),?2",params![root,now()])?;
    Ok(())
}

pub(super) fn charge(s: &Store, run: &str) -> Result<()> {
    let status: String =
        s.conn
            .query_row("SELECT status FROM asura_runs WHERE id=?1", [run], |r| {
                r.get(0)
            })?;
    ensure!(
        ["planning", "running"].contains(&status.as_str()),
        "Run stopped"
    );
    ensure_ancestors(s, run)?;
    let root = root_run(s, run)?;
    initialize(s, &root)?;
    ensure!(
        s.conn.execute(
            "UPDATE asura_run_budgets SET tool_calls=tool_calls+1 WHERE root_run_id=?1
        AND tool_calls<?2 AND (julianday('now')-julianday(started_at))*86400<=600",
            params![root, MAX_TOOL_CALLS]
        )? == 1,
        "Root tool or wall-time budget exhausted"
    );
    Ok(())
}

pub(super) fn reserve_child(
    s: &Store,
    run: &str,
    key: &str,
    target: &str,
    objective: &str,
) -> Result<Option<String>> {
    let root = root_run(s, run)?;
    let existing:Option<String>=s.conn.query_row(
        "SELECT r.id FROM asura_runs r JOIN asura_tasks t ON t.id=r.task_id WHERE r.parent_id=?1 AND t.request_key=?2 LIMIT 1",
        params![run,key],|r|r.get(0)).optional()?;
    if existing.is_some() {
        return Ok(None);
    }
    let duplicate:i64=s.conn.query_row("WITH RECURSIVE tree(id) AS (SELECT ?1 UNION ALL SELECT r.id FROM asura_runs r JOIN tree t ON r.parent_id=t.id)
        SELECT count(*) FROM tree x JOIN asura_runs r ON r.id=x.id JOIN asura_tasks t ON t.id=r.task_id
        WHERE t.agent_id=?2 AND lower(trim(t.objective))=lower(trim(?3))
        AND r.status IN ('queued','preparing','planning','running','paused','planned','awaiting_clarification')",
        params![root,target,objective],|r|r.get(0))?;
    ensure!(duplicate == 0, "Duplicate active delegated objective");
    initialize(s, &root)?;
    ensure!(
        s.conn.execute(
            "UPDATE asura_run_budgets SET children=children+1 WHERE root_run_id=?1
        AND children<?2 AND (julianday('now')-julianday(started_at))*86400<=600",
            params![root, MAX_CHILDREN]
        )? == 1,
        "Root delegation budget exhausted"
    );
    Ok(Some(root))
}

pub(super) fn release_child(s: &Store, root: &str) -> Result<()> {
    s.conn.execute(
        "UPDATE asura_run_budgets SET children=children-1 WHERE root_run_id=?1 AND children>0",
        [root],
    )?;
    Ok(())
}

pub(super) fn inspect(s: &Store, run: &str) -> Result<Value> {
    let root = root_run(s, run)?;
    let counts: Option<(i64, i64, String)> = s
        .conn
        .query_row(
            "SELECT tool_calls,children,started_at FROM asura_run_budgets WHERE root_run_id=?1",
            [&root],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    Ok(match counts {
        Some((calls, children, started)) => {
            json!({"root_run_id":root,"tool_calls":calls,"children":children,
            "started_at":started,"max_tool_calls":MAX_TOOL_CALLS,"max_children":MAX_CHILDREN,"wall_seconds":600})
        }
        None => {
            json!({"root_run_id":root,"tool_calls":0,"children":0,"max_tool_calls":MAX_TOOL_CALLS,
            "max_children":MAX_CHILDREN,"wall_seconds":600})
        }
    })
}

pub(super) fn cancel_tree(s: &Store, run: &str) -> Result<()> {
    let tx = s.conn.unchecked_transaction()?;
    let ids: Vec<String> = {
        let mut stmt=s.conn.prepare("WITH RECURSIVE tree(id) AS (SELECT ?1 UNION ALL SELECT r.id FROM asura_runs r JOIN tree t ON r.parent_id=t.id) SELECT id FROM tree")?;
        let ids = stmt
            .query_map([run], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        ids
    };
    let changed=s.conn.execute("UPDATE asura_runs SET status='cancelled',updated_at=?1 WHERE id=?2
        AND status IN ('queued','preparing','planning','running','verifying','paused','planned','blocked','interrupted','awaiting_clarification')",
        params![now(),run])?;
    ensure!(changed == 1, "Run is terminal");
    event(s, Some(run), None, "cancelled", json!({}))?;
    for child in ids.iter().filter(|id| id.as_str() != run) {
        let n=s.conn.execute("UPDATE asura_runs SET status='cancelled',updated_at=?1 WHERE id=?2
            AND status IN ('queued','preparing','planning','running','verifying','paused','planned','blocked','interrupted','awaiting_clarification')",
            params![now(),child])?;
        if n > 0 {
            event(s, Some(child), None, "cancelled", json!({"parent":run}))?;
        }
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_deduplicate_and_cancel_descendants() {
        let tmp = tempfile::tempdir().unwrap();
        let root = PortableRoot::open(tmp.path().join("drive")).unwrap();
        let s = Store::open(&root).unwrap();
        s.set_setting("asuras.enabled", "true").unwrap();
        let a = create_agent(&s, &json!({"name":"Leader","brief":"Coordinate"})).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let b = create_agent(&s, &json!({"name":"Reviewer","brief":"Review"})).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let job = submit(
            &s,
            &json!({"agent_id":a,"objective":"Coordinate review","delegates":[b]}),
            None,
        )
        .unwrap();
        let run = job["run_id"].as_str().unwrap();
        transition(&s, run, "queued", "running", None).unwrap();
        let make_step = |key: &str, objective: &str| -> PlanStep {
            serde_json::from_value(json!({"key":key,"tool":"asura.delegate",
                "args":{"agent_id":b,"objective":objective,"resources":[]},"depends_on":[]}))
            .unwrap()
        };
        let first = engine::delegate(
            &s,
            &root,
            run,
            &a,
            &make_step("one", "Review one"),
            &[],
            &[b.clone()],
        )
        .unwrap();
        assert_eq!(
            first,
            engine::delegate(
                &s,
                &root,
                run,
                &a,
                &make_step("one", "Review one"),
                &[],
                &[b.clone()]
            )
            .unwrap()
        );
        assert!(engine::delegate(
            &s,
            &root,
            run,
            &a,
            &make_step("duplicate", " review ONE "),
            &[],
            &[b.clone()]
        )
        .is_err());
        for (key, objective) in [("two", "Review two"), ("three", "Review three")] {
            engine::delegate(
                &s,
                &root,
                run,
                &a,
                &make_step(key, objective),
                &[],
                &[b.clone()],
            )
            .unwrap();
        }
        assert!(engine::delegate(
            &s,
            &root,
            run,
            &a,
            &make_step("four", "Review four"),
            &[],
            &[b]
        )
        .is_err());
        for _ in 0..MAX_TOOL_CALLS {
            charge(&s, run).unwrap();
        }
        assert!(charge(&s, run).is_err());
        cancel_tree(&s, run).unwrap();
        let cancelled: i64 = s
            .conn
            .query_row(
                "SELECT count(*) FROM asura_runs WHERE parent_id=?1 AND status='cancelled'",
                [run],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(cancelled, 3);
        assert!(charge(&s, run).is_err());
    }
}
