//! Explicit local exports. Archives never include API tokens or process locks.
use crate::{
    storage::PortableRoot,
    store::{id, Store},
};
use anyhow::{Context, Result};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use zip::{write::SimpleFileOptions, ZipWriter};

#[derive(Debug, Clone, Copy, clap::ValueEnum, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportKind {
    Config,
    Conversations,
    Knowledge,
    Full,
}

fn add_file(zip: &mut ZipWriter<fs::File>, path: &Path, name: &str) -> Result<()> {
    anyhow::ensure!(
        !fs::symlink_metadata(path)?.file_type().is_symlink(),
        "Export links are forbidden"
    );
    zip.start_file(
        name,
        SimpleFileOptions::default()
            .large_file(true)
            .compression_method(
                if name.starts_with("models/") || name.starts_with("runtime/") {
                    zip::CompressionMethod::Stored
                } else {
                    zip::CompressionMethod::Deflated
                },
            ),
    )?;
    io::copy(&mut fs::File::open(path)?, zip)?;
    Ok(())
}
fn tree(zip: &mut ZipWriter<fs::File>, root: &Path, path: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    anyhow::ensure!(
        !fs::symlink_metadata(path)?.file_type().is_symlink(),
        "Export links are forbidden"
    );
    if path.is_dir() {
        for entry in fs::read_dir(path)? {
            tree(zip, root, &entry?.path())?;
        }
    } else if path.is_file() {
        let name = path
            .strip_prefix(root)?
            .to_string_lossy()
            .replace('\\', "/");
        add_file(zip, path, &name)?;
    }
    Ok(())
}
pub fn export(root: &PortableRoot, destination: &Path, kind: ExportKind) -> Result<()> {
    anyhow::ensure!(!destination.exists(), "Export destination already exists");
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let dest = parent
        .canonicalize()?
        .join(destination.file_name().context("Invalid destination")?);
    anyhow::ensure!(
        !dest.starts_with(&root.path),
        "Choose an export destination outside the portable directory"
    );
    let temp = dest.with_extension(format!("{}.partial", id()));
    let snapshot: PathBuf = root.path.join("cache").join(format!("{}.sqlite3", id()));
    let result = (|| -> Result<()> {
        let store = Store::open(root)?;
        let mut zip = ZipWriter::new(
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp)?,
        );
        zip.start_file("export.json", SimpleFileOptions::default())?;
        zip.write_all(
            serde_json::to_string_pretty(
                &serde_json::json!({"product":"Vijaya","kind":format!("{kind:?}"),"version":1}),
            )?
            .as_bytes(),
        )?;
        if matches!(kind, ExportKind::Config | ExportKind::Full) {
            tree(&mut zip, &root.path, &root.path.join("config"))?;
            if !root.path.join("config/settings.toml").exists() {
                zip.start_file("config/settings.toml", SimpleFileOptions::default())?;
                zip.write_all(
                    toml::to_string_pretty(&crate::config::Config::load(&root.path)?)?.as_bytes(),
                )?;
            }
        }
        if matches!(kind, ExportKind::Conversations) {
            for c in store.conversations()? {
                let messages = store.message_payloads(&c.id)?;
                zip.start_file(
                    format!("conversations/{}.json", c.id),
                    SimpleFileOptions::default(),
                )?;
                zip.write_all(&serde_json::to_vec_pretty(
                    &serde_json::json!({"conversation":c,"messages":messages}),
                )?)?;
            }
        }
        if matches!(kind, ExportKind::Knowledge | ExportKind::Full) {
            tree(&mut zip, &root.path, &root.path.join("knowledge"))?;
        }
        if matches!(kind, ExportKind::Knowledge) {
            // Export only knowledge rows, including embeddings, without conversations.
            for (name, sql) in [
                (
                    "documents",
                    "SELECT id,path,sha256,mime_type,size_bytes,status,source_name FROM documents",
                ),
                (
                    "chunks",
                    "SELECT id,document_id,chunk_index,content,metadata_json FROM chunks",
                ),
            ] {
                zip.start_file(
                    format!("knowledge-index/{name}.jsonl"),
                    SimpleFileOptions::default(),
                )?;
                let mut stmt = store.conn.prepare(sql)?;
                let count = stmt.column_count();
                let names: Vec<String> =
                    stmt.column_names().iter().map(|s| s.to_string()).collect();
                let mut rows = stmt.query([])?;
                while let Some(row) = rows.next()? {
                    let mut obj = serde_json::Map::new();
                    for i in 0..count {
                        let value = match row.get_ref(i)? {
                            rusqlite::types::ValueRef::Null => serde_json::Value::Null,
                            rusqlite::types::ValueRef::Integer(v) => v.into(),
                            rusqlite::types::ValueRef::Real(v) => v.into(),
                            rusqlite::types::ValueRef::Text(v) => {
                                String::from_utf8_lossy(v).into_owned().into()
                            }
                            rusqlite::types::ValueRef::Blob(_) => {
                                anyhow::bail!("Unexpected knowledge binary value")
                            }
                        };
                        obj.insert(names[i].clone(), value);
                    }
                    serde_json::to_writer(&mut zip, &obj)?;
                    zip.write_all(b"\n")?;
                }
            }
        }
        if matches!(kind, ExportKind::Full) {
            // A consistent SQLite snapshot includes conversations and local embeddings.
            store
                .conn
                .execute("VACUUM INTO ?1", [snapshot.to_string_lossy().as_ref()])?;
            add_file(&mut zip, &snapshot, "state/vijaya.sqlite3")?;
            tree(
                &mut zip,
                &root.path,
                &root.path.join("state/asura-artifacts"),
            )?;
        }
        if matches!(kind, ExportKind::Full) {
            for dir in ["app", "runtime", "models", "third_party"] {
                tree(&mut zip, &root.path, &root.path.join(dir))?;
            }
            for file in [
                "Vijaya",
                "Vijaya.exe",
                "LICENSE",
                "README.md",
                "release-manifest.json",
            ] {
                tree(&mut zip, &root.path, &root.path.join(file))?;
            }
            tree(&mut zip, &root.path, &root.path.join("state/device-id"))?;
        }
        zip.finish()?.sync_all()?;
        fs::rename(&temp, &dest)?;
        Ok(())
    })();
    let _ = fs::remove_file(snapshot);
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

/// Restore a full backup into a new directory. Existing installations are never overwritten.
pub fn restore(archive: &Path, destination: &Path) -> Result<()> {
    use std::path::Component;
    anyhow::ensure!(!destination.exists(), "Restore destination must not exist");
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    let name = destination
        .file_name()
        .context("Invalid restore destination")?;
    let dest = parent.join(name);
    let temp = parent.join(format!(".vijaya-restore-{}", id()));
    fs::create_dir(&temp)?;
    let result = (|| -> Result<()> {
        let mut zip = zip::ZipArchive::new(fs::File::open(archive)?)?;
        anyhow::ensure!(zip.len() <= 100000, "Too many backup entries");
        let mut total = 0u64;
        let mut seen = std::collections::HashSet::new();
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            let name = entry.name().to_owned();
            let path = Path::new(&name);
            anyhow::ensure!(
                !name.contains('\\')
                    && !name.contains(':')
                    && !path.is_absolute()
                    && path.components().all(|c| matches!(c, Component::Normal(_))),
                "Invalid backup path"
            );
            anyhow::ensure!(
                entry.unix_mode().unwrap_or(0) & 0o170000 != 0o120000,
                "Backup links are forbidden"
            );
            anyhow::ensure!(seen.insert(name.clone()), "Duplicate backup entry");
            if entry.is_dir() {
                continue;
            }
            let allowed = [
                "export.json",
                "Vijaya",
                "Vijaya.exe",
                "LICENSE",
                "README.md",
                "release-manifest.json",
                "state/vijaya.sqlite3",
                "state/device-id",
            ]
            .contains(&name.as_str())
                || [
                    "app/",
                    "runtime/",
                    "models/",
                    "third_party/",
                    "config/",
                    "knowledge/",
                    "state/asura-artifacts/",
                ]
                .iter()
                .any(|p| name.starts_with(p));
            anyhow::ensure!(allowed, "Unexpected backup entry");
            total = total
                .checked_add(entry.size())
                .context("Backup size overflow")?;
            anyhow::ensure!(
                total <= 12 * 1024 * 1024 * 1024 * 1024u64,
                "Backup too large"
            );
            let out = temp.join(path);
            if let Some(p) = out.parent() {
                fs::create_dir_all(p)?;
            }
            let mut file = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&out)?;
            let size = entry.size();
            anyhow::ensure!(
                io::copy(&mut (&mut entry).take(size + 1), &mut file)? == size,
                "Backup size mismatch"
            );
            #[cfg(unix)]
            if entry.unix_mode().unwrap_or(0) & 0o111 != 0 {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&out, fs::Permissions::from_mode(0o755))?;
            }
        }
        let meta: serde_json::Value = serde_json::from_slice(&fs::read(temp.join("export.json"))?)?;
        anyhow::ensure!(
            meta["product"] == "Vijaya" && meta["kind"] == "Full",
            "Not a full Vijaya backup"
        );
        anyhow::ensure!(
            temp.join("state/vijaya.sqlite3").is_file(),
            "Missing database"
        );
        let root = PortableRoot::existing(&temp)?;
        Store::open(&root)?.checkpoint()?;
        fs::remove_file(temp.join("export.json"))?;
        fs::rename(&temp, &dest)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(temp);
    }
    result
}
