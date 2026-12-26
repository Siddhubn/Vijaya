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

// Generate a minimal OOXML package with no external relationships or executable content.
fn docx(title: &str, blocks: &Value) -> Result<Vec<u8>> {
    use std::io::{Cursor, Write};
    validate(blocks)?;
    fn xml(text: &str) -> String {
        text.chars()
            .filter(|c| {
                *c == '\t'
                    || *c == '\n'
                    || *c == '\r'
                    || (*c >= ' ' && *c != '\u{fffe}' && *c != '\u{ffff}')
            })
            .collect::<String>()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }
    fn paragraph(text: &str, bold: bool) -> String {
        let runs = text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .split('\n')
            .map(|line| {
                format!(
                    "<w:r>{}<w:t xml:space=\"preserve\">{}</w:t></w:r>",
                    if bold { "<w:rPr><w:b/></w:rPr>" } else { "" },
                    xml(line)
                )
            })
            .collect::<Vec<_>>()
            .join("<w:r><w:br/></w:r>");
        format!("<w:p>{runs}</w:p>")
    }
    fn table(rows: Vec<Vec<String>>) -> String {
        let columns = rows.first().map_or(1, Vec::len);
        let mut out=format!("<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/></w:tblPr><w:tblGrid>{}</w:tblGrid>",
            "<w:gridCol w:w=\"2400\"/>".repeat(columns));
        for (i, row) in rows.into_iter().enumerate() {
            out.push_str("<w:tr>");
            for cell in row {
                out.push_str(&format!("<w:tc>{}</w:tc>", paragraph(&cell, i == 0)));
            }
            out.push_str("</w:tr>");
        }
        out.push_str("</w:tbl>");
        out
    }
    let mut body = paragraph(title, true);
    for block in serde_json::from_value::<Vec<Block>>(blocks.clone())? {
        body.push_str(&match block {
            Block::Heading { text } => paragraph(&text, true),
            Block::Paragraph { text } | Block::Status { text } | Block::Code { text } => {
                paragraph(&text, false)
            }
            Block::Checklist { items } => items
                .into_iter()
                .map(|i| {
                    paragraph(
                        &format!("{} {}", if i.done { "☑" } else { "☐" }, i.text),
                        false,
                    )
                })
                .collect::<String>(),
            Block::Table { headers, rows } => table(std::iter::once(headers).chain(rows).collect()),
            Block::Chart { points } => table(
                std::iter::once(vec!["Label".into(), "Value".into()])
                    .chain(
                        points
                            .into_iter()
                            .map(|p| vec![p.label, p.value.to_string()]),
                    )
                    .collect(),
            ),
        });
    }
    let document=format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>{body}<w:sectPr/></w:body></w:document>");
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in [
        (
            "[Content_Types].xml",
            r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        ("word/document.xml", document.as_str()),
    ] {
        archive.start_file(
            name,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )?;
        archive.write_all(text.as_bytes())?;
    }
    Ok(archive.finish()?.into_inner())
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
        "page.routine" => {
            if v.get("routine_id").is_none() {
                let routine:Option<String>=s.conn.query_row(
                    "SELECT routine_id FROM asura_page_routines WHERE page_id=?1",
                    [page],|r|r.get(0)).optional()?;
                return Ok(json!({"routine_id":routine}));
            }
            ensure!(v["confirm"]==true && v["expected_revision"].as_i64()==Some(current),
                "Review the current Page before changing its routine");
            if v["routine_id"].is_null() {
                s.conn.execute("DELETE FROM asura_page_routines WHERE page_id=?1",[page])?;
                return Ok(json!({"routine_id":null}));
            }
            let routine=field(v,"routine_id",100)?;
            let owner:String=s.conn.query_row(
                "SELECT agent_id FROM asura_routines WHERE id=?1 AND deleted_at IS NULL",
                [routine],|r|r.get(0)).context("Routine not found")?;
            ensure!(owner==agent,"Routine belongs to another agent");
            s.conn.execute("INSERT INTO asura_page_routines(page_id,routine_id,created_at) VALUES (?1,?2,?3) ON CONFLICT(page_id) DO UPDATE SET routine_id=excluded.routine_id,created_at=excluded.created_at",
                params![page,routine,now()])?;
            Ok(json!({"routine_id":routine}))
        }

        "page.get" => revision(s,page,v["revision"].as_i64().unwrap_or(current)),
        "page.history" => rows(s,"SELECT revision,title,created_at FROM asura_page_revisions WHERE page_id=?1 ORDER BY revision DESC",&[&page]),
        "page.comments" => rows(s,"SELECT id,revision,body,created_at FROM asura_page_comments WHERE page_id=?1 ORDER BY created_at",&[&page]),
        "page.export" => {
            let r=revision(s,page,v["revision"].as_i64().unwrap_or(current))?;
            match v["format"].as_str().unwrap_or("markdown") {
                "markdown" => Ok(json!({"markdown":markdown(r["title"].as_str().unwrap_or(""),&r["blocks"])?})),
                "docx" => {
                    use base64::Engine;
                    let bytes=docx(r["title"].as_str().unwrap_or(""),&r["blocks"])?;
                    Ok(json!({"base64":base64::engine::general_purpose::STANDARD.encode(&bytes),
                        "mime":"application/vnd.openxmlformats-officedocument.wordprocessingml.document",
                        "filename":format!("vijaya-page-{page}-r{}.docx",r["revision"]),
                        "sha256":format!("{:x}",Sha256::digest(&bytes))}))
                }
                _ => bail!("Unsupported page export format"),
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn docx_preserves_blocks_and_escapes_xml() {
        use std::io::{Cursor, Read};
        let blocks = json!([
            {"type":"heading","text":"Title & <text>"},
            {"type":"paragraph","text":"Vijaya ವಿಜಯ\nsecond line"},
            {"type":"code","text":"<script> & \u{0001}"},
            {"type":"checklist","items":[{"text":"Ready","done":true}]},
            {"type":"table","headers":["Header"],"rows":[["Cell"]]},
            {"type":"chart","points":[{"label":"Loss","value":-2.5}]},
            {"type":"status","text":"Draft"}
        ]);
        let bytes = docx("Example", &blocks).unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
        for i in 0..zip.len() {
            let mut xml = String::new();
            zip.by_index(i).unwrap().read_to_string(&mut xml).unwrap();
            let mut reader = quick_xml::Reader::from_str(&xml);
            loop {
                match reader.read_event().unwrap() {
                    quick_xml::events::Event::Eof => break,
                    _ => {}
                }
            }
            assert!(!xml.contains("<script>"));
        }
        let mut xml = String::new();
        zip.by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        for expected in [
            "Title &amp; &lt;text&gt;",
            "ವಿಜಯ",
            "<w:br/>",
            "☑ Ready",
            "Cell",
            "-2.5",
            "Draft",
        ] {
            assert!(xml.contains(expected), "{expected}");
        }
        assert!(!xml.contains('\u{0001}'));
        // Optional fixture output supports independent office-reader validation.
        if let Ok(path) = std::env::var("VIJAYA_DOCX_TEST_OUTPUT") {
            std::fs::write(path, bytes).unwrap();
        }
    }
}

// A successful run refreshes only Pages explicitly linked to its routine.
// Each generated revision records the exact artifact and source hash.
pub(super) fn refresh_routine(
    s: &Store,
    root: &PortableRoot,
    run: &str,
    artifact: &str,
) -> Result<usize> {
    let mut statement=s.conn.prepare(
        "SELECT p.id,p.agent_id,p.revision FROM asura_pages p JOIN asura_page_routines b ON b.page_id=p.id JOIN asura_triggers t ON t.routine_id=b.routine_id JOIN asura_routines r ON r.id=b.routine_id WHERE t.run_id=?1 AND p.agent_id=r.agent_id AND r.deleted_at IS NULL")?;
    let pages = statement
        .query_map([run], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut count = 0;
    for (page, agent, revision) in pages {
        let (blocks, src) = source(s, root, &agent, artifact)?;
        let title = s.conn.query_row(
            "SELECT title FROM asura_page_revisions WHERE page_id=?1 AND revision=?2",
            params![page, revision],
            |r| r.get::<_, String>(0),
        )?;
        let tx = s.conn.unchecked_transaction()?;
        if tx.execute(
            "UPDATE asura_pages SET revision=revision+1,updated_at=?1 WHERE id=?2 AND revision=?3",
            params![now(), page, revision],
        )? == 1
        {
            tx.execute(
                "INSERT INTO asura_page_revisions VALUES (?1,?2,?3,?4,?5,?6)",
                params![
                    page,
                    revision + 1,
                    title,
                    blocks.to_string(),
                    src.to_string(),
                    now()
                ],
            )?;
            count += 1;
        }
        tx.commit()?;
    }
    Ok(count)
}
