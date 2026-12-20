use crate::{
    registry,
    storage::PortableRoot,
    store::{id, now, Store},
};
use anyhow::{Context, Result};
use rusqlite::params;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

/// Extract paragraph text from the main Word document without running Office or macros.
fn docx_text(path: &Path) -> Result<String> {
    docx_text_reader(fs::File::open(path)?)
}
pub(crate) fn docx_text_reader<R: std::io::Read + std::io::Seek>(input: R) -> Result<String> {
    use quick_xml::{events::Event, Reader};
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(input)?;
    let mut part = archive
        .by_name("word/document.xml")
        .context("Missing DOCX document")?;
    anyhow::ensure!(
        part.size() <= 32 * 1024 * 1024,
        "DOCX document is too large"
    );
    let mut xml = String::new();
    (&mut part)
        .take(32 * 1024 * 1024 + 1)
        .read_to_string(&mut xml)?;
    anyhow::ensure!(xml.len() <= 32 * 1024 * 1024, "DOCX document is too large");
    let mut reader = Reader::from_str(&xml);
    let mut text = String::new();
    let mut in_text = false;
    loop {
        match reader.read_event()? {
            Event::Start(e) if e.local_name().as_ref() == "t" => in_text = true,
            Event::End(e) if e.local_name().as_ref() == "t" => in_text = false,
            Event::End(e) if e.local_name().as_ref() == "p" => text.push_str("\n\n"),
            Event::Empty(e) if e.local_name().as_ref() == "tab" => text.push('\t'),
            Event::Empty(e) if e.local_name().as_ref() == "br" => text.push('\n'),
            Event::Text(e) if in_text => {
                text.push_str(&e.xml_content(quick_xml::XmlVersion::Implicit1_0))
            }
            Event::GeneralRef(e) if in_text => {
                if let Some(c) = e.resolve_char_ref()? {
                    text.push(c);
                } else {
                    let c = match e.as_ref() {
                        "amp" => '&',
                        "lt" => '<',
                        "gt" => '>',
                        "quot" => '"',
                        "apos" => '\'',
                        _ => anyhow::bail!("Unsupported DOCX entity"),
                    };
                    text.push(c);
                }
            }
            Event::DocType(_) => anyhow::bail!("DOCX DTDs are forbidden"),
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(text)
}

#[derive(Debug, Serialize)]
pub struct Source {
    pub document_id: String,
    pub path: String,
    pub source_name: String,
    pub page: Option<usize>,
    pub chunk_index: usize,
    pub content: String,
    pub score: f64,
}
pub fn ingest(root: &PortableRoot, path: &Path) -> Result<String> {
    let meta = fs::metadata(path)?;
    anyhow::ensure!(
        meta.is_file() && meta.len() <= 50 * 1024 * 1024,
        "Document too large or not a file"
    );
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let text = if ext == "pdf" {
        let out = Command::new("pdftotext")
            .arg("-layout")
            .arg(path)
            .arg("-")
            .output()
            .context("PDF support requires pdftotext")?;
        anyhow::ensure!(out.status.success(), "PDF extraction failed");
        String::from_utf8(out.stdout)?
    } else if ext == "docx" {
        docx_text(path)?
    } else if [
        "txt", "md", "rs", "py", "js", "ts", "tsx", "json", "toml", "c", "cpp", "h", "java", "go",
        "yaml", "yml", "sql", "html", "css",
    ]
    .contains(&ext.as_str())
    {
        fs::read_to_string(path)?
    } else {
        anyhow::bail!("Unsupported document format")
    };
    anyhow::ensure!(
        text.len() <= 64 * 1024 * 1024,
        "Extracted document too large"
    );
    let hash = registry::checksum(path)?;
    let doc = id();
    let rel = format!("knowledge/{}.{}", hash, ext);
    let s = Store::open(root)?;
    if let Ok(existing) =
        s.conn
            .query_row("SELECT id FROM documents WHERE sha256=?1", [&hash], |r| {
                r.get::<_, String>(0)
            })
    {
        return Ok(existing);
    }
    let dest = root.resolve(&rel)?;
    if !dest.exists() {
        fs::copy(path, &dest)?;
    }
    let tx = s.conn.unchecked_transaction()?;
    let t = now();
    tx.execute(
        "INSERT INTO documents(id,path,sha256,mime_type,size_bytes,status,created_at,updated_at,source_name) VALUES (?1,?2,?3,?4,?5,'ready',?6,?6,?7)",
        params![doc, rel, hash, ext, meta.len(), t,path.file_name().unwrap_or_default().to_string_lossy()],
    )?;
    let chars: Vec<char> = text.chars().collect();
    let settings = crate::config::Config::load(&root.path)?.rag;
    let mut start = 0;
    let mut index = 0;
    let mut page_number = 1;
    while start < chars.len() {
        let limit = (start + settings.chunk_chars).min(chars.len());
        let page_break = if ext == "pdf" {
            chars[start..limit]
                .iter()
                .position(|c| *c == '\u{c}')
                .map(|i| start + i)
        } else {
            None
        };
        let mut end = page_break.unwrap_or(limit);
        if page_break.is_none() && limit < chars.len() {
            let halfway = start + (limit - start) / 2;
            if let Some(i) = chars[halfway..limit]
                .windows(2)
                .rposition(|w| w == ['\n', '\n'])
            {
                end = halfway + i + 2;
            }
        }
        if end == start {
            start += 1;
            page_number += 1;
            continue;
        }
        let chunk: String = chars[start..end].iter().collect();
        let page = if ext == "pdf" {
            Some(page_number)
        } else {
            None
        };
        tx.execute(
            "INSERT INTO chunks VALUES (?1,?2,?3,?4,?5)",
            params![
                id(),
                doc,
                index,
                chunk,
                serde_json::json!({"page":page}).to_string()
            ],
        )?;
        index += 1;
        if end == chars.len() {
            break;
        }
        if page_break.is_some() {
            start = end + 1;
            page_number += 1;
        } else {
            start = end - settings.overlap_chars;
        }
    }
    tx.commit()?;
    Ok(doc)
}
pub fn retrieve(root: &PortableRoot, query: &str, k: usize) -> Result<Vec<Source>> {
    let terms: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| s.len() > 2)
        .map(str::to_lowercase)
        .collect();
    let s = Store::open(root)?;
    let mut stmt=s.conn.prepare("SELECT d.id,d.path,c.chunk_index,c.content,COALESCE(d.source_name,d.path),c.metadata_json FROM chunks c JOIN documents d ON d.id=c.document_id")?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, usize>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
        ))
    })?;
    let mut results = Vec::new();
    for row in rows {
        let (document_id, path, chunk_index, content, source_name, metadata) = row?;
        let page = serde_json::from_str::<serde_json::Value>(&metadata)
            .ok()
            .and_then(|v| v["page"].as_u64())
            .map(|v| v as usize);
        let lower = content.to_lowercase();
        let score = terms
            .iter()
            .map(|t| lower.matches(t).count() as f64)
            .sum::<f64>();
        if score > 0.0 {
            results.push(Source {
                document_id,
                path,
                source_name,
                page,
                chunk_index,
                content,
                score,
            });
        }
    }
    results.sort_by(|a, b| b.score.total_cmp(&a.score));
    results.truncate(k.min(32));
    Ok(results)
}
pub fn content_hash(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

/// Generate local embeddings in an isolated llama-server process.
async fn embed(root: &PortableRoot, model: &str, texts: &[String]) -> Result<Vec<Vec<f32>>> {
    let runtime = crate::Runtime::embedding(root.clone());
    let result = async {
        let response = runtime
            .proxy(model, "/v1/embeddings", serde_json::json!({"input":texts}))
            .await?;
        anyhow::ensure!(response.status().is_success(), "Embedding runtime failed");
        let body = crate::api::response_bytes(response).await?;
        let data = body["data"].as_array().context("Missing embeddings")?;
        anyhow::ensure!(data.len() == texts.len(), "Embedding count mismatch");
        let mut vectors = vec![Vec::new(); texts.len()];
        for item in data {
            let index = item["index"].as_u64().context("Missing embedding index")? as usize;
            anyhow::ensure!(
                index < vectors.len() && vectors[index].is_empty(),
                "Invalid embedding index"
            );
            let vector: Vec<f32> = serde_json::from_value(item["embedding"].clone())?;
            anyhow::ensure!(
                !vector.is_empty() && vector.len() <= 65536 && vector.iter().all(|v| v.is_finite()),
                "Invalid embedding"
            );
            vectors[index] = vector;
        }
        Ok(vectors)
    }
    .await;
    let _ = runtime.stop().await;
    result
}

/// Index missing chunks, committing each batch only after successful inference.
pub async fn index_embeddings(root: &PortableRoot, document: Option<&str>) -> Result<usize> {
    let cfg = crate::config::Config::load(&root.path)?;
    let model = cfg
        .rag
        .embedding_model_id
        .context("Configure a local embedding model first")?;
    let pending = {
        let store = Store::open(root)?;
        let mut stmt = store.conn.prepare(
            "SELECT id,content,metadata_json FROM chunks WHERE (?1 IS NULL OR document_id=?1)",
        )?;
        let rows = stmt.query_map([document], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        let mut pending = Vec::new();
        for row in rows {
            let (id, text, metadata) = row?;
            let meta: serde_json::Value = serde_json::from_str(&metadata)?;
            if meta["embedding_model"] != model || !meta["embedding"].is_array() {
                pending.push((id, text, meta));
            }
        }
        pending
    };
    if pending.is_empty() {
        return Ok(0);
    }
    // Keep the model loaded across batches.
    let runtime = crate::Runtime::embedding(root.clone());
    let mut count = 0;
    let result: Result<()> = async {
        for batch in pending.chunks(16) {
            let texts: Vec<_> = batch.iter().map(|(_, text, _)| text.clone()).collect();
            let response = runtime
                .proxy(&model, "/v1/embeddings", serde_json::json!({"input":texts}))
                .await?;
            anyhow::ensure!(response.status().is_success(), "Embedding runtime failed");
            let body = crate::api::response_bytes(response).await?;
            let data = body["data"].as_array().context("Missing embeddings")?;
            anyhow::ensure!(data.len() == batch.len(), "Embedding count mismatch");
            let mut vectors = vec![Vec::<f32>::new(); batch.len()];
            for item in data {
                let index = item["index"].as_u64().context("Missing embedding index")? as usize;
                anyhow::ensure!(
                    index < vectors.len() && vectors[index].is_empty(),
                    "Invalid embedding index"
                );
                vectors[index] = serde_json::from_value(item["embedding"].clone())?;
                anyhow::ensure!(
                    !vectors[index].is_empty()
                        && vectors[index].len() <= 65536
                        && vectors[index].iter().all(|v| v.is_finite()),
                    "Invalid embedding"
                );
            }
            let store = Store::open(root)?;
            let tx = store.conn.unchecked_transaction()?;
            for ((id, _, metadata), vector) in batch.iter().zip(vectors) {
                let mut metadata = metadata.clone();
                metadata["embedding_model"] = serde_json::json!(model);
                metadata["embedding"] = serde_json::json!(vector);
                tx.execute(
                    "UPDATE chunks SET metadata_json=?1 WHERE id=?2",
                    params![metadata.to_string(), id],
                )?;
                count += 1;
            }
            tx.commit()?;
        }
        Ok(())
    }
    .await;
    let _ = runtime.stop().await;
    result?;
    Ok(count)
}

pub fn cosine(a: &[f32], b: &[f32]) -> Option<f64> {
    if a.len() != b.len() || a.is_empty() {
        return None;
    }
    let (dot, aa, bb) = a
        .iter()
        .zip(b)
        .fold((0.0f64, 0.0f64, 0.0f64), |(d, x, y), (&u, &v)| {
            let (u, v) = (u as f64, v as f64);
            (d + u * v, x + u * u, y + v * v)
        });
    if aa == 0.0 || bb == 0.0 {
        None
    } else {
        Some(dot / (aa.sqrt() * bb.sqrt()))
    }
}
pub async fn retrieve_local(root: &PortableRoot, query: &str, k: usize) -> Result<Vec<Source>> {
    let cfg = crate::config::Config::load(&root.path)?;
    let Some(model) = cfg.rag.embedding_model_id else {
        return retrieve(root, query, k);
    };
    let vector = embed(root, &model, &[query.to_owned()]).await?.remove(0);
    let store = Store::open(root)?;
    let mut stmt=store.conn.prepare("SELECT d.id,d.path,c.chunk_index,c.content,c.metadata_json,COALESCE(d.source_name,d.path) FROM chunks c JOIN documents d ON d.id=c.document_id")?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, usize>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
        ))
    })?;
    let mut sources = Vec::new();
    for row in rows {
        let (document_id, path, chunk_index, content, metadata, source_name) = row?;
        let meta: serde_json::Value = serde_json::from_str(&metadata)?;
        if meta["embedding_model"] != model {
            continue;
        }
        let page = meta["page"].as_u64().map(|v| v as usize);
        let stored: Vec<f32> = serde_json::from_value(meta["embedding"].clone())?;
        if let Some(score) = cosine(&vector, &stored) {
            sources.push(Source {
                document_id,
                path,
                source_name,
                page,
                chunk_index,
                content,
                score,
            });
        }
    }
    sources.sort_by(|a, b| b.score.total_cmp(&a.score));
    sources.truncate(k.min(32));
    Ok(sources)
}
