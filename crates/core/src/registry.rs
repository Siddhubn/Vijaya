use crate::{
    config::Config,
    storage::PortableRoot,
    store::{id, now, Store},
};
use anyhow::{bail, Context, Result};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GgufMeta {
    pub version: u32,
    pub tensors: u64,
    pub architecture: String,
    pub name: String,
    pub context_tokens: Option<u64>,
    pub file_type: Option<u64>,
    #[serde(default)]
    pub block_count: Option<u64>,
}
fn u32r(r: &mut impl Read) -> Result<u32> {
    let mut b = [0; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}
fn u64r(r: &mut impl Read) -> Result<u64> {
    let mut b = [0; 8];
    r.read_exact(&mut b)?;
    Ok(u64::from_le_bytes(b))
}
fn string(r: &mut impl Read) -> Result<String> {
    let n = u64r(r)?;
    anyhow::ensure!(n <= 1024 * 1024, "GGUF string too large");
    let mut b = vec![0; n as usize];
    r.read_exact(&mut b)?;
    Ok(String::from_utf8_lossy(&b).into_owned())
}
fn value(r: &mut (impl Read + Seek), ty: u32, depth: u8) -> Result<serde_json::Value> {
    anyhow::ensure!(depth < 3, "Nested GGUF arrays");
    let n = match ty {
        0 | 1 | 7 => 1,
        2 | 3 => 2,
        4 | 5 | 6 => 4,
        10 | 11 | 12 => 8,
        8 => return Ok(string(r)?.into()),
        9 => {
            let elem = u32r(r)?;
            let count = u64r(r)?;
            anyhow::ensure!(count <= 2_000_000, "GGUF array too large");
            let size = match elem {
                0 | 1 | 7 => 1,
                2 | 3 => 2,
                4 | 5 | 6 => 4,
                10 | 11 | 12 => 8,
                _ => 0,
            };
            if size > 0 {
                r.seek(SeekFrom::Current((count * size) as i64))?;
            } else {
                for _ in 0..count {
                    value(r, elem, depth + 1)?;
                }
            }
            return Ok(serde_json::Value::Null);
        }
        _ => bail!("Unknown GGUF metadata type {ty}"),
    };
    let mut b = [0u8; 8];
    r.read_exact(&mut b[..n])?;
    Ok(serde_json::Value::from(u64::from_le_bytes(b)))
}
pub fn inspect(path: &Path) -> Result<GgufMeta> {
    let mut f = File::open(path).context("Cannot open model")?;
    let len = f.metadata()?.len();
    let mut magic = [0; 4];
    f.read_exact(&mut magic)?;
    anyhow::ensure!(&magic == b"GGUF", "Not a GGUF model");
    let version = u32r(&mut f)?;
    anyhow::ensure!((2..=3).contains(&version), "Unsupported GGUF version");
    let tensors = u64r(&mut f)?;
    let count = u64r(&mut f)?;
    anyhow::ensure!(count <= 100_000 && tensors > 0, "Invalid GGUF header");
    let mut meta = GgufMeta {
        version,
        tensors,
        architecture: String::new(),
        name: String::new(),
        context_tokens: None,
        file_type: None,
        block_count: None,
    };
    let mut contexts = Vec::new();
    let mut blocks = Vec::new();
    for _ in 0..count {
        anyhow::ensure!(
            f.stream_position()? < len.min(128 * 1024 * 1024),
            "GGUF metadata exceeds limit"
        );
        let key = string(&mut f)?;
        let ty = u32r(&mut f)?;
        let v = value(&mut f, ty, 0)?;
        match key.as_str() {
            "general.architecture" => meta.architecture = v.as_str().unwrap_or("").into(),
            "general.name" => meta.name = v.as_str().unwrap_or("").into(),
            "general.file_type" => meta.file_type = v.as_u64(),
            _ if key.ends_with(".block_count") => blocks.push((key, v.as_u64())),
            _ if key.ends_with(".context_length") => contexts.push((key, v.as_u64())),
            _ => {}
        }
    }
    anyhow::ensure!(
        !meta.architecture.is_empty() && f.stream_position()? < len,
        "Incomplete GGUF"
    );
    meta.context_tokens = contexts
        .into_iter()
        .find(|(k, _)| k == &format!("{}.context_length", meta.architecture))
        .and_then(|(_, v)| v);
    meta.block_count = blocks
        .into_iter()
        .find(|(k, _)| k == &format!("{}.block_count", meta.architecture))
        .and_then(|(_, v)| v);
    if meta.name.is_empty() {
        meta.name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
    }
    Ok(meta)
}
pub fn checksum(path: &Path) -> Result<String> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut b = [0; 65536];
    loop {
        let n = f.read(&mut b)?;
        if n == 0 {
            break;
        }
        h.update(&b[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub metadata: GgufMeta,
    pub status: String,
}
pub fn list(store: &Store) -> Result<Vec<Model>> {
    let mut s=store.conn.prepare("SELECT v.id,m.display_name,v.path,v.size_bytes,v.sha256,v.metadata_json,v.status FROM model_variants v JOIN models m ON m.id=v.model_id ORDER BY m.display_name")?;
    let rows = s.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, u64>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, String>(6)?,
        ))
    })?;
    rows.map(|r| {
        let (id, name, path, size_bytes, sha256, meta, status) = r?;
        Ok(Model {
            id,
            name,
            path,
            size_bytes,
            sha256,
            metadata: serde_json::from_str(&meta)?,
            status,
        })
    })
    .collect()
}
pub fn get(store: &Store, id: &str) -> Result<Model> {
    list(store)?
        .into_iter()
        .find(|m| m.id == id)
        .context("Model not found")
}
pub fn rename(root: &PortableRoot, id: &str, name: &str) -> Result<()> {
    anyhow::ensure!(
        !name.trim().is_empty() && name.len() <= 200,
        "Invalid model alias"
    );
    let store = Store::open(root)?;
    let n = store.conn.execute(
        "UPDATE models SET display_name=?1 WHERE id=(SELECT model_id FROM model_variants WHERE id=?2)",
        params![name.trim(), id],
    )?;
    anyhow::ensure!(n == 1, "Model not found");
    Ok(())
}
pub fn import(root: &PortableRoot, source: &Path, expected: Option<&str>) -> Result<Model> {
    let meta = inspect(source)?;
    let size = source.metadata()?.len();
    let hash = checksum(source)?;
    if let Some(e) = expected {
        anyhow::ensure!(hash.eq_ignore_ascii_case(e), "Checksum mismatch");
    }
    let store = Store::open(root)?;
    if let Some(m) = list(&store)?.into_iter().find(|m| m.sha256 == hash) {
        return Ok(m);
    }
    let info = root.info();
    let cfg = Config::load(&root.path)?;
    let reserve = (info
        .total_bytes
        .saturating_mul(cfg.storage.safety_margin_percent)
        / 100)
        .max(cfg.storage.min_free_bytes);
    anyhow::ensure!(
        !info.read_only
            && (info.total_bytes == 0 || info.free_bytes >= size.saturating_add(reserve)),
        "Insufficient free space or read-only storage"
    );
    anyhow::ensure!(
        !(info.filesystem.eq_ignore_ascii_case("vfat") && size >= u32::MAX as u64),
        "FAT32 cannot store this model"
    );
    let rel = format!("models/{hash}.gguf");
    let dest = root.resolve(&rel)?;
    let tmp = root.resolve(&format!("models/{}.partial", id()))?;
    let copied = (|| -> Result<()> {
        let mut input = File::open(source)?;
        let mut out = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        std::io::copy(&mut input, &mut out)?;
        out.flush()?;
        out.sync_all()?;
        drop(out);
        anyhow::ensure!(checksum(&tmp)? == hash, "Copied file checksum mismatch");
        fs::rename(&tmp, &dest)?;
        Ok(())
    })();
    if copied.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    copied?;
    let mid = hash.clone();
    let t = now();
    let tx = store.conn.unchecked_transaction()?;
    tx.execute(
        "INSERT OR IGNORE INTO models VALUES (?1,'Local import',?2,'[\"text\"]','{}','Unknown',?3)",
        params![mid, meta.name, t],
    )?;
    tx.execute("INSERT OR IGNORE INTO model_variants VALUES (?1,?1,'gguf',?2,?3,?4,?5,?6,'installed',?7,?7)",params![mid,meta.file_type.map(|v|v.to_string()).unwrap_or_default(),rel,size,hash,serde_json::to_string(&meta)?,t])?;
    tx.commit()?;
    get(&store, &mid)
}
pub fn verify(root: &PortableRoot, m: &Model) -> Result<bool> {
    Ok(checksum(&root.resolve(&m.path)?)? == m.sha256)
}
pub fn activate(root: &PortableRoot, id: &str, active: bool) -> Result<()> {
    let s = Store::open(root)?;
    let m = get(&s, id)?;
    if active {
        anyhow::ensure!(verify(root, &m)?, "Model checksum mismatch");
    }
    let host = crate::hardware::scan(root);
    s.save_host(&host)?;
    let tx = s.conn.unchecked_transaction()?;
    if active {
        tx.execute(
            "UPDATE model_activations SET active=0 WHERE host_id=?1",
            [&host.fingerprint],
        )?;
    }
    tx.execute(
        "INSERT INTO model_activations VALUES (?1,?2,?3,?4,?5,?5)",
        params![id_(), host.fingerprint, id, active, now()],
    )?;
    tx.commit()?;
    Ok(())
}
fn id_() -> String {
    id()
}
pub fn active(root: &PortableRoot) -> Result<Option<String>> {
    let s = Store::open(root)?;
    let host = crate::hardware::scan(root);
    Ok(s.conn.query_row("SELECT variant_id FROM model_activations WHERE host_id=?1 AND active=1 ORDER BY rowid DESC LIMIT 1",[host.fingerprint],|r|r.get(0)).optional()?)
}
pub fn remove(root: &PortableRoot, id: &str, confirmed: bool) -> Result<()> {
    anyhow::ensure!(confirmed, "Confirmation required");
    let s = Store::open(root)?;
    let m = get(&s, id)?;
    let path = root.resolve(&m.path)?;
    let tx = s.conn.unchecked_transaction()?;
    tx.execute("DELETE FROM model_activations WHERE variant_id=?1", [id])?;
    tx.execute("DELETE FROM benchmarks WHERE variant_id=?1", [id])?;
    tx.execute("DELETE FROM model_variants WHERE id=?1", [id])?;
    tx.execute("DELETE FROM models WHERE id=?1", [id])?;
    // Keep the artifact recoverable if the database transaction fails.
    let trash = root.resolve(&format!("models/{}.removed", id_()))?;
    if path.exists() {
        fs::rename(&path, &trash)?;
    }
    if let Err(e) = tx.commit() {
        if trash.exists() {
            let _ = fs::rename(trash, path);
        }
        return Err(e.into());
    }
    if trash.exists() {
        fs::remove_file(trash)?;
    }
    Ok(())
}
#[derive(Debug, Serialize)]
pub struct Recommendation {
    pub id: String,
    pub name: String,
    pub compatible: bool,
    pub score: f64,
    pub reason: String,
    pub estimated_bytes: u64,
}
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Task {
    #[default]
    General,
    Coding,
    Vision,
    Documents,
    Fast,
}
/// Rank compatible models using task hints and measurements from this host.
pub fn recommend_for(
    root: &PortableRoot,
    models: &[Model],
    h: &crate::hardware::HardwareProfile,
    store: &Store,
    task: Task,
) -> Result<Vec<Recommendation>> {
    let mut ranked = recommend(models, h);
    for rec in &mut ranked {
        if !rec.compatible {
            continue;
        }
        let model = models
            .iter()
            .find(|m| m.id == rec.id)
            .context("Model missing")?;
        let name = format!("{} {}", model.name, model.metadata.architecture).to_lowercase();
        let hint = match task {
            Task::Coding => name.contains("coder") || name.contains("code"),
            Task::Vision => crate::vision::projector(root, &model.id)
                .ok()
                .flatten()
                .is_some(),
            Task::Documents => name.contains("instruct") || name.contains("it"),
            Task::Fast => false,
            Task::General => name.contains("instruct") || name.contains("-it"),
        };
        if hint {
            rec.score += 0.2;
            rec.reason.push_str("; matches task preference");
        }
        let latest: Option<String> = store.conn.query_row(
            "SELECT result_json FROM benchmarks WHERE host_id=?1 AND variant_id=?2 ORDER BY created_at DESC LIMIT 1",
            params![h.fingerprint, model.id], |r| r.get(0)
        ).optional()?;
        if let Some(rate) = latest
            .and_then(|v| serde_json::from_str::<serde_json::Value>(&v).ok())
            .and_then(|v| v["tokens_per_second"].as_f64())
            .filter(|n| n.is_finite() && *n > 0.0)
        {
            let weight = if matches!(task, Task::Fast) { 0.4 } else { 0.1 };
            rec.score += weight * rate / (rate + 20.0);
            rec.reason
                .push_str(&format!("; measured {rate:.1} tokens/s"));
        }
    }
    ranked.sort_by(|a, b| b.score.total_cmp(&a.score));
    Ok(ranked)
}
pub fn recommend(models: &[Model], h: &crate::hardware::HardwareProfile) -> Vec<Recommendation> {
    let budget = h
        .memory
        .available_bytes
        .saturating_sub((2 * 1024 * 1024 * 1024).min(h.memory.available_bytes / 3));
    let mut out: Vec<_> = models
        .iter()
        .map(|m| {
            let estimate = m
                .size_bytes
                .saturating_add(m.size_bytes / 4)
                .saturating_add(512 * 1024 * 1024);
            let fit = budget > 0 && estimate <= budget;
            Recommendation {
                id: m.id.clone(),
                name: m.name.clone(),
                compatible: fit,
                score: if fit {
                    0.7 + 0.3 * (1.0 - estimate as f64 / budget as f64)
                } else {
                    0.0
                },
                reason: if fit {
                    "Estimated memory fits the available system budget"
                } else {
                    "Estimated memory exceeds available system budget"
                }
                .into(),
                estimated_bytes: estimate,
            }
        })
        .collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub repository: String,
    pub provider: String,
    pub license: String,
    pub capabilities: Vec<String>,
}
fn catalog(root: &PortableRoot) -> Result<Vec<CatalogEntry>> {
    let override_path = root.path.join("config/model-catalog.json");
    let text = if override_path.exists() {
        fs::read_to_string(override_path)?
    } else {
        include_str!("../../../catalog/models.json").to_owned()
    };
    let entries: Vec<CatalogEntry> = serde_json::from_str(&text)?;
    anyhow::ensure!(entries.len() <= 100, "Catalog too large");
    for entry in &entries {
        let parts: Vec<_> = entry.repository.split('/').collect();
        anyhow::ensure!(
            parts.len() == 2
                && parts.iter().all(|p| !p.is_empty()
                    && *p != "."
                    && *p != ".."
                    && p.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))),
            "Invalid catalog repository"
        );
    }
    Ok(entries)
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogFile {
    pub repository: String,
    pub filename: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub url: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
}
pub fn discover_catalog(root: &PortableRoot) -> Result<Vec<CatalogFile>> {
    anyhow::ensure!(
        Config::load(&root.path)?.network.model_catalog_enabled,
        "Online catalog is disabled in config"
    );
    let mut files = Vec::new();
    for entry in catalog(root)? {
        let repo = &entry.repository;
        let output = Command::new("curl")
            .args([
                "--fail",
                "--silent",
                "--show-error",
                "--max-time",
                "30",
                &format!("https://huggingface.co/api/models/{repo}?blobs=true"),
            ])
            .output()?;
        anyhow::ensure!(output.status.success(), "Catalog request failed for {repo}");
        let v: serde_json::Value = serde_json::from_slice(&output.stdout)?;
        for x in v["siblings"].as_array().into_iter().flatten() {
            let name = x["rfilename"].as_str().unwrap_or("");
            let sha = x["lfs"]["sha256"].as_str().unwrap_or("");
            if name.ends_with(".gguf")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                && !name.to_lowercase().contains("mmproj")
                && !name.contains("-of-")
                && sha.len() == 64
                && sha.bytes().all(|b| b.is_ascii_hexdigit())
            {
                files.push(CatalogFile {
                    repository: repo.to_string(),
                    filename: name.into(),
                    size_bytes: x["size"].as_u64().unwrap_or(0),
                    sha256: sha.into(),
                    url: format!("https://huggingface.co/{repo}/resolve/main/{name}"),
                    provider: entry.provider.clone(),
                    license: entry.license.clone(),
                    capabilities: entry.capabilities.clone(),
                });
            }
        }
    }
    Ok(files)
}
pub fn download(root: &PortableRoot, file: &CatalogFile) -> Result<Model> {
    anyhow::ensure!(
        Config::load(&root.path)?.network.model_downloads_enabled,
        "Downloads disabled"
    );
    anyhow::ensure!(
        catalog(root)?
            .iter()
            .any(|entry| entry.repository == file.repository)
            && !file.filename.contains('/')
            && file.filename.ends_with(".gguf")
            && file.sha256.len() == 64
            && file.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            && file.url
                == format!(
                    "https://huggingface.co/{}/resolve/main/{}",
                    file.repository, file.filename
                ),
        "Invalid catalog entry"
    );
    // Recheck authoritative metadata before downloading.
    let verified = discover_catalog(root)?
        .into_iter()
        .find(|f| f.url == file.url && f.sha256 == file.sha256)
        .context("Catalog entry changed")?;
    let info = root.info();
    let cfg = Config::load(&root.path)?;
    let reserve = (info.total_bytes * cfg.storage.safety_margin_percent / 100)
        .max(cfg.storage.min_free_bytes);
    anyhow::ensure!(
        info.total_bytes == 0
            || info.free_bytes
                >= verified
                    .size_bytes
                    .saturating_mul(2)
                    .saturating_add(reserve),
        "Insufficient space for download and import"
    );
    let tmp: PathBuf = root.resolve(&format!("cache/{}.gguf", id()))?;
    let result = (|| -> Result<Model> {
        let status = Command::new("curl")
            .args([
                "--fail",
                "--location",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--output",
            ])
            .arg(&tmp)
            .arg(&verified.url)
            .status()?;
        anyhow::ensure!(status.success(), "Download failed");
        import(root, &tmp, Some(&verified.sha256))
    })();
    let _ = fs::remove_file(tmp);
    result
}
/// Install a verified replacement while preserving the previous model and conversations.
pub fn update_model(
    root: &PortableRoot,
    id: &str,
    file: &CatalogFile,
    activate_new: bool,
) -> Result<Model> {
    let old = get(&Store::open(root)?, id)?;
    let new = download(root, file)?;
    anyhow::ensure!(new.sha256 != old.sha256, "This model is already installed");
    if activate_new {
        activate(root, &new.id, true)?;
    }
    Ok(new)
}
