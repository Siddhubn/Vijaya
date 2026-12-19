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

#[derive(Debug, Serialize)]
pub struct Source {
    pub document_id: String,
    pub path: String,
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
        "INSERT INTO documents VALUES (?1,?2,?3,?4,?5,'ready',?6,?6)",
        params![doc, rel, hash, ext, meta.len(), t],
    )?;
    let chars: Vec<char> = text.chars().collect();
    let mut start = 0;
    let mut index = 0;
    while start < chars.len() {
        let end = (start + 1500).min(chars.len());
        let chunk: String = chars[start..end].iter().collect();
        tx.execute(
            "INSERT INTO chunks VALUES (?1,?2,?3,?4,'{}')",
            params![id(), doc, index, chunk],
        )?;
        index += 1;
        if end == chars.len() {
            break;
        }
        start = end - 200;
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
    let mut stmt=s.conn.prepare("SELECT d.id,d.path,c.chunk_index,c.content FROM chunks c JOIN documents d ON d.id=c.document_id")?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, usize>(2)?,
            r.get::<_, String>(3)?,
        ))
    })?;
    let mut results = Vec::new();
    for row in rows {
        let (document_id, path, chunk_index, content) = row?;
        let lower = content.to_lowercase();
        let score = terms
            .iter()
            .map(|t| lower.matches(t).count() as f64)
            .sum::<f64>();
        if score > 0.0 {
            results.push(Source {
                document_id,
                path,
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
