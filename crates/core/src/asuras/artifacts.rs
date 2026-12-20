//! User-edited revisions remain immutable and inherit source attribution.
use super::*;

fn owned(s: &Store, agent: &str, aid: &str) -> Result<(String, String, i64, String, String)> {
    s.conn
        .query_row(
            "SELECT x.run_id,r.root_id,r.revision,coalesce(m.format,'markdown'),coalesce(m.sources_json,'[]')
        FROM asura_artifacts x JOIN asura_artifact_revisions r ON r.artifact_id=x.id
        LEFT JOIN asura_artifact_metadata m ON m.artifact_id=x.id WHERE x.id=?1 AND x.agent_id=?2",
            params![aid, agent],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .context("Artifact revision is not owned by this agent")
}

pub(super) fn dispatch(s: &Store, root: &PortableRoot, v: &Value, op: &str) -> Result<Value> {
    let agent = field(v, "agent_id", 100)?;
    profile(s, agent)?;
    let aid = field(v, "id", 100)?;
    let (run, group, revision, format, raw_sources) = owned(s, agent, aid)?;
    let (before, hash) = artifact_content(s, root, aid)?;
    match op {
        "artifact.revisions" => rows(
            s,
            "SELECT a.id,a.sha256,a.created_at,r.revision,r.parent_id
            FROM asura_artifact_revisions r JOIN asura_artifacts a ON a.id=r.artifact_id
            WHERE r.root_id=?1 AND a.agent_id=?2 ORDER BY r.revision DESC",
            &[&group, &agent],
        ),
        "artifact.compare" => {
            let other = field(v, "other_id", 100)?;
            let (_, other_group, _, _, _) = owned(s, agent, other)?;
            ensure!(
                group == other_group,
                "Revisions belong to different artifacts"
            );
            let (after, other_hash) = artifact_content(s, root, other)?;
            Ok(
                json!({"from_sha256":hash,"to_sha256":other_hash,"diff":replacement_diff(&before,&after)}),
            )
        }
        "artifact.revise" => {
            ensure!(
                v["confirm"] == true && v["expected_sha256"] == hash,
                "Review the current revision first"
            );
            let content = field(v, "content", MAX_TEXT)?;
            validate_report(content, &format)?;
            let sources: Vec<String> = serde_json::from_str(&raw_sources)?;
            let tx = s.conn.unchecked_transaction()?;
            let head: i64 = s.conn.query_row(
                "SELECT max(revision) FROM asura_artifact_revisions WHERE root_id=?1",
                [&group],
                |r| r.get(0),
            )?;
            ensure!(
                head == revision,
                "A newer revision exists; review it before saving"
            );
            let result = artifact_with_format(s, root, &run, agent, content, &format, &sources)?;
            let new_id = result["id"].as_str().context("Missing new artifact")?;
            s.conn.execute("UPDATE asura_artifacts SET title=(SELECT title FROM asura_artifacts WHERE id=?1) WHERE id=?2", params![aid,new_id])?;
            s.conn.execute("UPDATE asura_artifact_revisions SET root_id=?1,parent_id=?2,revision=?3 WHERE artifact_id=?4",
                params![group,aid,revision+1,new_id])?;
            event(
                s,
                Some(&run),
                Some(agent),
                "artifact.revised",
                json!({"id":new_id,"source_id":aid,"revision":revision+1}),
            )?;
            tx.commit()?;
            Ok(
                json!({"id":new_id,"sha256":result["sha256"],"revision":revision+1,"parent_id":aid,
                "diff":replacement_diff(&before,content),"grants_copied":false}),
            )
        }
        _ => bail!("Unknown artifact revision operation"),
    }
}
