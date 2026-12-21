//! Local, declarative Pages with immutable revisions and explicit source refresh.
use super::*;

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Block {
    Heading {
        text: String,
    },
    Paragraph {
        text: String,
    },
    Code {
        text: String,
    },
    Checklist {
        items: Vec<Check>,
    },
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Chart {
        points: Vec<Point>,
    },
    Status {
        text: String,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    text: String,
    done: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Point {
    label: String,
    value: f64,
}

fn validate(blocks: &Value) -> Result<()> {
    ensure!(
        blocks.to_string().len() <= MAX_TEXT,
        "Page exceeds size limit"
    );
    let parsed: Vec<Block> = serde_json::from_value(blocks.clone())?;
    ensure!(
        !parsed.is_empty() && parsed.len() <= 100,
        "Invalid block count"
    );
    let text = |s: &str| !s.contains('\0') && s.len() <= 16000;
    for block in parsed {
        let valid = match block {
            Block::Heading { text: s }
            | Block::Paragraph { text: s }
            | Block::Code { text: s }
            | Block::Status { text: s } => text(&s),
            Block::Checklist { items } => items.len() <= 100 && items.iter().all(|i| text(&i.text)),
            Block::Table { headers, rows } => {
                !headers.is_empty()
                    && headers.len() <= 20
                    && rows.len() <= 200
                    && headers.iter().all(|s| text(s))
                    && rows
                        .iter()
                        .all(|r| r.len() == headers.len() && r.iter().all(|s| text(s)))
            }
            Block::Chart { points } => {
                !points.is_empty()
                    && points.len() <= 100
                    && points.iter().all(|p| text(&p.label) && p.value.is_finite())
            }
        };
        ensure!(valid, "Invalid page block");
    }
    Ok(())
}
fn literal(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('|', "\\|")
        .replace(['\r', '\n'], " ")
        .replace(['`', '*', '_', '[', ']'], "")
}
fn markdown(title: &str, blocks: &Value) -> Result<String> {
    validate(blocks)?;
    let parsed: Vec<Block> = serde_json::from_value(blocks.clone())?;
    let mut out = format!("# {}\n\n", literal(title));
    for b in parsed {
        match b {
            Block::Heading { text } => out.push_str(&format!("## {}\n", literal(&text))),
            Block::Paragraph { text } | Block::Status { text } => {
                out.push_str(&format!("{}\n", literal(&text)))
            }
            Block::Code { text } => {
                for line in text.lines() {
                    out.push_str(&format!("    {}\n", line));
                }
            }
            Block::Checklist { items } => {
                for i in items {
                    out.push_str(&format!(
                        "- [{}] {}\n",
                        if i.done { "x" } else { " " },
                        literal(&i.text)
                    ));
                }
            }
            Block::Table { headers, rows } => {
                out.push_str(&format!(
                    "| {} |\n",
                    headers
                        .iter()
                        .map(|s| literal(s))
                        .collect::<Vec<_>>()
                        .join(" | ")
                ));
                out.push_str(&format!("| {} |\n", vec!["---"; headers.len()].join(" | ")));
                for row in rows {
                    out.push_str(&format!(
                        "| {} |\n",
                        row.iter()
                            .map(|s| literal(s))
                            .collect::<Vec<_>>()
                            .join(" | ")
                    ));
                }
            }
            Block::Chart { points } => {
                for p in points {
                    out.push_str(&format!("- {}: {}\n", literal(&p.label), p.value));
                }
            }
        }
        out.push('\n');
    }
    Ok(out)
}
fn head(s: &Store, agent: &str, page: &str) -> Result<i64> {
    s.conn
        .query_row(
            "SELECT revision FROM asura_pages WHERE id=?1 AND agent_id=?2",
            params![page, agent],
            |r| r.get(0),
        )
        .context("Page not found for this agent")
}
fn revision(s: &Store, page: &str, rev: i64) -> Result<Value> {
    let (title, blocks, source, created): (String,String,String,String) = s.conn.query_row(
        "SELECT title,blocks_json,source_json,created_at FROM asura_page_revisions WHERE page_id=?1 AND revision=?2",
        params![page,rev], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
    Ok(
        json!({"id":page,"revision":rev,"title":title,"blocks":serde_json::from_str::<Value>(&blocks)?,
        "source":serde_json::from_str::<Value>(&source)?,"created_at":created}),
    )
}
fn source(s: &Store, root: &PortableRoot, agent: &str, artifact: &str) -> Result<(Value, Value)> {
    let owner: String = s.conn.query_row(
        "SELECT agent_id FROM asura_artifacts WHERE id=?1",
        [artifact],
        |r| r.get(0),
    )?;
    ensure!(owner == agent, "Artifact is not owned by this agent");
    let (text, hash) = artifact_content(s, root, artifact)?;
    let blocks = json!([{"type":"paragraph","text":text}]);
    validate(&blocks)?;
    Ok((
        blocks,
        json!({"artifact_id":artifact,"sha256":hash,"refreshed_at":now()}),
    ))
}
pub(super) fn dispatch(s: &Store, root: &PortableRoot, v: &Value, op: &str) -> Result<Value> {
    let agent = field(v, "agent_id", 100)?;
    profile(s, agent)?;
    if op == "page.list" {
        return rows(s,"SELECT p.id,p.revision,r.title,p.updated_at FROM asura_pages p JOIN asura_page_revisions r ON r.page_id=p.id AND r.revision=p.revision WHERE p.agent_id=?1 ORDER BY p.updated_at DESC LIMIT 100",&[&agent]);
    }
    if op == "page.create" {
        ensure!(v["confirm"] == true, "Confirm page creation");
        let title = field(v, "title", 100)?;
        reject_secrets(title)?;
        let (blocks, src) = if let Some(a) = v["artifact_id"].as_str() {
            source(s, root, agent, a)?
        } else {
            (
                v.get("blocks")
                    .cloned()
                    .unwrap_or_else(|| json!([{"type":"paragraph","text":""}])),
                json!({}),
            )
        };
        validate(&blocks)?;
        reject_secrets(&blocks.to_string())?;
        let page = id();
        let t = now();
        let tx = s.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO asura_pages VALUES (?1,?2,1,?3,?3)",
            params![page, agent, t],
        )?;
        tx.execute(
            "INSERT INTO asura_page_revisions VALUES (?1,1,?2,?3,?4,?5)",
            params![page, title, blocks.to_string(), src.to_string(), t],
        )?;
        tx.commit()?;
        return revision(s, &page, 1);
    }
    let page = field(v, "id", 100)?;
    let current = head(s, agent, page)?;
    match op {
        "page.get" => revision(s,page,v["revision"].as_i64().unwrap_or(current)),
        "page.history" => rows(s,"SELECT revision,title,created_at FROM asura_page_revisions WHERE page_id=?1 ORDER BY revision DESC",&[&page]),
        "page.comments" => rows(s,"SELECT id,revision,body,created_at FROM asura_page_comments WHERE page_id=?1 ORDER BY created_at",&[&page]),
        "page.export" => {
            let r=revision(s,page,v["revision"].as_i64().unwrap_or(current))?;
            Ok(json!({"markdown":markdown(r["title"].as_str().unwrap_or(""),&r["blocks"])?}))
        }
        "page.compare" => {
            let a=revision(s,page,v["from"].as_i64().context("Missing from revision")?)?;
            let b=revision(s,page,v["to"].as_i64().unwrap_or(current))?;
            Ok(json!({"diff":replacement_diff(&markdown(a["title"].as_str().unwrap_or(""),&a["blocks"])?,
                &markdown(b["title"].as_str().unwrap_or(""),&b["blocks"])?)}))
        }
        "page.comment" => {
            ensure!(v["confirm"] == true, "Confirm comment");
            let rev=v["revision"].as_i64().unwrap_or(current);
            revision(s,page,rev)?;
            let body=field(v,"body",4000)?; reject_secrets(body)?;
            let cid=id();
            s.conn.execute("INSERT INTO asura_page_comments VALUES (?1,?2,?3,?4,?5)",params![cid,page,rev,body,now()])?;
            Ok(json!({"id":cid}))
        }
        "page.revise" | "page.restore" | "page.refresh" => {
            ensure!(v["confirm"] == true && v["expected_revision"].as_i64()==Some(current), "Page changed; review the latest revision");
            let old=revision(s,page,current)?;
            let (title,blocks,src) = if op=="page.restore" {
                let r=revision(s,page,v["revision"].as_i64().context("Missing revision")?)?;
                (r["title"].clone(),r["blocks"].clone(),r["source"].clone())
            } else if op=="page.refresh" {
                let (b,src)=source(s,root,agent,field(v,"artifact_id",100)?)?;
                (old["title"].clone(),b,src)
            } else {
                (json!(field(v,"title",100)?),v["blocks"].clone(),old["source"].clone())
            };
            validate(&blocks)?;
            reject_secrets(&title.to_string())?; reject_secrets(&blocks.to_string())?;
            let tx=s.conn.unchecked_transaction()?;
            ensure!(tx.execute("UPDATE asura_pages SET revision=revision+1,updated_at=?1 WHERE id=?2 AND revision=?3",params![now(),page,current])?==1,"Page changed");
            tx.execute("INSERT INTO asura_page_revisions VALUES (?1,?2,?3,?4,?5,?6)",
                params![page,current+1,title.as_str().unwrap_or(""),blocks.to_string(),src.to_string(),now()])?;
            tx.commit()?;
            revision(s,page,current+1)
        }
        _ => bail!("Unknown page operation"),
    }
}
