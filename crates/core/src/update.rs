//! Opt-in portable releases. Downloaded files are staged and verified before the launcher
//! swaps application directories. User data is never part of an update.
use crate::{
    config::Config,
    registry::checksum,
    storage::{atomic_write, PortableRoot},
};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::{collections::BTreeMap, fs, io, path::Path, process::Command};

const REPOSITORY: &str = "Siddhubn/Vijaya";
const MAX_UNPACKED: u64 = 12 * 1024 * 1024 * 1024;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseManifest {
    pub product: String,
    pub version: String,
    pub platform: String,
    pub runtime_version: String,
    pub files: BTreeMap<String, String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub platform: String,
}
fn platform() -> Result<&'static str> {
    anyhow::ensure!(
        std::env::consts::ARCH == "x86_64",
        "Unsupported architecture"
    );
    match std::env::consts::OS {
        "linux" => Ok("linux-x64"),
        "windows" => Ok("windows-x64"),
        _ => anyhow::bail!("Unsupported platform"),
    }
}
fn version(s: &str) -> Result<semver::Version> {
    Ok(semver::Version::parse(s.strip_prefix('v').unwrap_or(s))?)
}
fn curl(url: &str, output: Option<&Path>) -> Result<Vec<u8>> {
    let mut cmd = Command::new("curl");
    cmd.args([
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--connect-timeout",
        "20",
    ]);
    if let Some(path) = output {
        cmd.arg("--output").arg(path);
    } else {
        cmd.args(["--max-time", "30", "--max-filesize", "4194304"]);
    }
    let out = cmd.arg(url).output().context("Updates require curl")?;
    anyhow::ensure!(out.status.success(), "Release request failed");
    Ok(out.stdout)
}
pub fn check(root: &PortableRoot) -> Result<Option<Release>> {
    release(root, true)
}
fn release(root: &PortableRoot, newer_only: bool) -> Result<Option<Release>> {
    anyhow::ensure!(
        Config::load(&root.path)?.network.updates_enabled,
        "Enable updates in settings first"
    );
    let p = platform()?;
    let body = curl(
        &format!("https://api.github.com/repos/{REPOSITORY}/releases/latest"),
        None,
    )?;
    let data: serde_json::Value = serde_json::from_slice(&body)?;
    let tag = data["tag_name"].as_str().context("Missing release tag")?;
    let remote = version(tag)?;
    let current = version(env!("CARGO_PKG_VERSION"))?;
    if remote < current || (newer_only && remote == current) {
        return Ok(None);
    }
    let name = format!("Vijaya-v{remote}-{p}.zip");
    let asset = data["assets"]
        .as_array()
        .context("Missing release assets")?
        .iter()
        .find(|a| a["name"] == name)
        .context("No portable bundle for this platform")?;
    let sha = asset["digest"]
        .as_str()
        .and_then(|s| s.strip_prefix("sha256:"))
        .context("Release has no SHA-256 digest")?;
    anyhow::ensure!(
        sha.len() == 64 && sha.bytes().all(|c| c.is_ascii_hexdigit()),
        "Invalid digest"
    );
    let url = format!("https://github.com/{REPOSITORY}/releases/download/{tag}/{name}");
    anyhow::ensure!(
        asset["browser_download_url"] == url,
        "Unexpected release URL"
    );
    Ok(Some(Release {
        version: remote.to_string(),
        url,
        sha256: sha.into(),
        platform: p.into(),
    }))
}
fn installed_runtime(root: &Path) -> String {
    fs::read_to_string(root.join("state/installed-runtime-version")).unwrap_or_else(|_| {
        let catalog: serde_json::Value =
            serde_json::from_str(include_str!("../../../catalog/llama-runtime.json")).unwrap();
        catalog["version"].as_str().unwrap_or("unknown").to_owned()
    })
}
fn safe_relative(name: &str) -> bool {
    !name.is_empty()
        && name.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-+@".contains(&b))
        })
}
/// Extract a release into a new directory, rejecting links and unexpected paths.
pub fn unpack(
    archive: &Path,
    destination: &Path,
    expected_platform: &str,
    expected_version: &str,
) -> Result<()> {
    anyhow::ensure!(!destination.exists(), "Staging directory already exists");
    fs::create_dir_all(destination)?;
    let result = (|| -> Result<()> {
        let mut zip = zip::ZipArchive::new(fs::File::open(archive)?)?;
        anyhow::ensure!(zip.len() <= 20000, "Too many archive entries");
        let mut total = 0u64;
        let mut seen = std::collections::HashSet::new();
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            let name = entry.name().to_owned();
            let name = name
                .strip_prefix("Vijaya/")
                .context("Invalid archive root")?
                .trim_end_matches('/');
            if name.is_empty() {
                continue;
            }
            anyhow::ensure!(safe_relative(name), "Unsafe archive path");
            anyhow::ensure!(
                entry.unix_mode().unwrap_or(0) & 0o170000 != 0o120000,
                "Archive links are forbidden"
            );
            anyhow::ensure!(seen.insert(name.to_owned()), "Duplicate archive entry");
            let path = destination.join(name);
            if entry.is_dir() {
                fs::create_dir_all(path)?;
                continue;
            }
            anyhow::ensure!(
                name.starts_with("app/")
                    || name.starts_with("runtime/")
                    || name.starts_with("third_party/")
                    || [
                        "Vijaya",
                        "Vijaya.exe",
                        "LICENSE",
                        "README.md",
                        "release-manifest.json"
                    ]
                    .contains(&name),
                "Unexpected archive file"
            );
            total = total
                .checked_add(entry.size())
                .context("Archive size overflow")?;
            anyhow::ensure!(total <= MAX_UNPACKED, "Archive too large");
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)?;
            let size = entry.size();
            let copied = io::copy(&mut entry.by_ref().take(size + 1), &mut out)?;
            anyhow::ensure!(copied == size, "Archive size mismatch");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if entry.unix_mode().unwrap_or(0) & 0o111 != 0 {
                    fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
                }
            }
        }
        let manifest: ReleaseManifest =
            serde_json::from_slice(&fs::read(destination.join("release-manifest.json"))?)?;
        anyhow::ensure!(
            manifest.product == "Vijaya"
                && manifest.platform.starts_with(expected_platform)
                && manifest.version == expected_version,
            "Release manifest mismatch"
        );
        verify_manifest(destination, &manifest)?;
        let ext = if expected_platform.starts_with("windows") {
            ".exe"
        } else {
            ""
        };
        for required in [
            format!("app/vijaya{ext}"),
            format!("app/vijaya-desktop{ext}"),
            format!("runtime/{expected_platform}/llama-server{ext}"),
        ] {
            anyhow::ensure!(
                manifest.files.contains_key(&required),
                "Missing required file {required}"
            );
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(destination);
    }
    result
}
fn verify_manifest(dir: &Path, manifest: &ReleaseManifest) -> Result<()> {
    for (name, sha) in &manifest.files {
        anyhow::ensure!(
            safe_relative(name) && name != "release-manifest.json",
            "Invalid manifest path"
        );
        let file = dir.join(name);
        anyhow::ensure!(
            file.canonicalize()?.starts_with(dir.canonicalize()?),
            "Manifest path escapes staging directory"
        );
        anyhow::ensure!(
            file.is_file() && checksum(&file)?.eq_ignore_ascii_case(sha),
            "File verification failed: {name}"
        );
    }
    // Files omitted from the manifest cannot be installed.
    fn walk(base: &Path, dir: &Path, files: &BTreeMap<String, String>) -> Result<()> {
        for e in fs::read_dir(dir)? {
            let entry = e?;
            anyhow::ensure!(
                !entry.file_type()?.is_symlink(),
                "Links are forbidden in staged releases"
            );
            let p = entry.path();
            if p.is_dir() {
                walk(base, &p, files)?;
            } else {
                let name = p.strip_prefix(base)?.to_string_lossy().replace('\\', "/");
                anyhow::ensure!(
                    name == "release-manifest.json" || files.contains_key(&name),
                    "Unlisted file {name}"
                );
            }
        }
        Ok(())
    }
    walk(dir, dir, &manifest.files)
}
pub fn stage(root: &PortableRoot) -> Result<Option<Release>> {
    let Some(release) = check(root)? else {
        return Ok(None);
    };
    let base = root.path.join("state/updates");
    fs::create_dir_all(&base)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(base.join("lock"))?;
    lock.try_lock()
        .map_err(|_| anyhow::anyhow!("Update operation already running"))?;
    anyhow::ensure!(
        !base.join("pending").exists(),
        "An update is already pending"
    );
    let archive = base.join("download.zip");
    let temp = base.join("unpacked");
    if temp.exists() {
        fs::remove_dir_all(&temp)?;
    }
    curl(&release.url, Some(&archive))?;
    anyhow::ensure!(
        checksum(&archive)? == release.sha256,
        "Release checksum mismatch"
    );
    unpack(&archive, &temp, &release.platform, &release.version)?;
    let staged = base.join("staged");
    if staged.exists() {
        fs::remove_dir_all(&staged)?;
    }
    fs::rename(temp, staged)?;
    atomic_write(&base.join("pending"), b"install")?;
    let _ = fs::remove_file(archive);
    Ok(Some(release))
}
/// Stage just the runtime from an official portable release, retaining the installed app.
pub fn stage_runtime(root: &PortableRoot) -> Result<Option<String>> {
    let Some(release) = release(root, false)? else {
        return Ok(None);
    };
    let base = root.path.join("state/updates");
    fs::create_dir_all(&base)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(base.join("lock"))?;
    lock.try_lock()
        .map_err(|_| anyhow::anyhow!("Update operation already running"))?;
    anyhow::ensure!(
        !base.join("pending").exists(),
        "An update is already pending"
    );
    let archive = base.join("runtime-download.zip");
    let temp = base.join("runtime-unpacked");
    if temp.exists() {
        fs::remove_dir_all(&temp)?;
    }
    curl(&release.url, Some(&archive))?;
    anyhow::ensure!(
        checksum(&archive)? == release.sha256,
        "Release checksum mismatch"
    );
    unpack(&archive, &temp, &release.platform, &release.version)?;
    let mut manifest: ReleaseManifest =
        serde_json::from_slice(&fs::read(temp.join("release-manifest.json"))?)?;
    if manifest.runtime_version == installed_runtime(&root.path) {
        fs::remove_dir_all(temp)?;
        let _ = fs::remove_file(archive);
        return Ok(None);
    }
    let build_number = |s: &str| s.strip_prefix('b').and_then(|n| n.parse::<u64>().ok());
    if let (Some(incoming), Some(current)) = (
        build_number(&manifest.runtime_version),
        build_number(&installed_runtime(&root.path)),
    ) {
        anyhow::ensure!(
            incoming > current,
            "Runtime release is older than the installed runtime"
        );
    }
    for entry in fs::read_dir(&temp)? {
        let entry = entry?;
        if entry.file_name() != "runtime" && entry.file_name() != "release-manifest.json" {
            if entry.file_type()?.is_dir() {
                fs::remove_dir_all(entry.path())?;
            } else {
                fs::remove_file(entry.path())?;
            }
        }
    }
    manifest
        .files
        .retain(|name, _| name.starts_with("runtime/"));
    atomic_write(
        &temp.join("release-manifest.json"),
        &serde_json::to_vec_pretty(&manifest)?,
    )?;
    let staged = base.join("staged");
    if staged.exists() {
        fs::remove_dir_all(&staged)?;
    }
    fs::rename(temp, staged)?;
    atomic_write(&base.join("pending"), b"install")?;
    let _ = fs::remove_file(archive);
    Ok(Some(manifest.runtime_version))
}
pub fn request_rollback(root: &PortableRoot) -> Result<()> {
    let base = root.path.join("state/updates");
    let previous = base.join("previous");
    anyhow::ensure!(previous.join("runtime").is_dir(), "No previous release");
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(base.join("lock"))?;
    lock.try_lock()
        .map_err(|_| anyhow::anyhow!("Update operation already running"))?;
    let staged = base.join("staged");
    anyhow::ensure!(
        !base.join("pending").exists(),
        "An update is already pending"
    );
    if staged.exists() {
        fs::remove_dir_all(&staged)?;
    }
    fn copy_tree(from: &Path, to: &Path) -> Result<()> {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let ty = entry.file_type()?;
            let target = to.join(entry.file_name());
            if ty.is_dir() {
                copy_tree(&entry.path(), &target)?;
            } else if ty.is_file() {
                fs::copy(entry.path(), target)?;
            } else {
                anyhow::bail!("Unexpected backup file type");
            }
        }
        Ok(())
    }
    for name in ["app", "runtime", "third_party"] {
        if !previous.join(name).exists() {
            continue;
        }
        copy_tree(&previous.join(name), &staged.join(name))?;
    }
    fn hashes(base: &Path, dir: &Path, out: &mut BTreeMap<String, String>) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let p = entry?.path();
            if p.is_dir() {
                hashes(base, &p, out)?;
            } else {
                out.insert(
                    p.strip_prefix(base)?.to_string_lossy().replace('\\', "/"),
                    checksum(&p)?,
                );
            }
        }
        Ok(())
    }
    let mut files = BTreeMap::new();
    hashes(&staged, &staged, &mut files)?;
    let manifest = ReleaseManifest {
        product: "Vijaya".into(),
        version: "rollback".into(),
        platform: platform()?.into(),
        runtime_version: fs::read_to_string(base.join("previous-runtime-version"))
            .unwrap_or_else(|_| installed_runtime(&root.path)),
        files,
    };
    atomic_write(
        &staged.join("release-manifest.json"),
        &serde_json::to_vec_pretty(&manifest)?,
    )?;
    atomic_write(&base.join("pending"), b"install")
}
/// Called by the stable launcher before starting an application process.
pub fn apply_pending(root: &Path) -> Result<()> {
    let base = root.join("state/updates");
    if !base.exists() {
        return Ok(());
    }
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(base.join("lock"))?;
    lock.try_lock()
        .map_err(|_| anyhow::anyhow!("Update operation in progress"))?;
    let _lease = if base.join("pending").exists() || base.join("journal").exists() {
        let root = PortableRoot::existing(root)?;
        Some(root.exclusive_lock()?)
    } else {
        None
    };
    let journal = base.join("journal");
    let previous = base.join("previous");
    if journal.exists() {
        for name in ["app", "runtime", "third_party"] {
            let backup = previous.join(name);
            let current = root.join(name);
            if backup.exists() {
                if current.exists() {
                    fs::remove_dir_all(&current)?;
                }
                fs::rename(backup, current)?;
            }
        }
        fs::remove_file(&journal)?;
        let _ = fs::remove_file(base.join("pending"));
        return Ok(());
    }
    let pending = base.join("pending");
    if !pending.exists() {
        return Ok(());
    }
    let action = fs::read_to_string(&pending)?;
    let staged = base.join("staged");
    if action == "install" {
        let manifest: ReleaseManifest =
            serde_json::from_slice(&fs::read(staged.join("release-manifest.json"))?)?;
        anyhow::ensure!(manifest.product == "Vijaya", "Invalid staged release");
        verify_manifest(&staged, &manifest)?;
        let old_runtime = installed_runtime(root);
        if previous.exists() {
            fs::remove_dir_all(&previous)?;
        }
        fs::create_dir_all(&previous)?;
        atomic_write(&journal, b"install")?;
        let result = (|| -> Result<()> {
            for name in ["app", "runtime", "third_party"] {
                if !staged.join(name).exists() {
                    continue;
                }
                fs::rename(root.join(name), previous.join(name))?;
                fs::rename(staged.join(name), root.join(name))?;
            }
            Ok(())
        })();
        if let Err(e) = result {
            // Leave the journal for deterministic recovery on the next launch.
            return Err(
                e.context("Close other Vijaya processes and restart the launcher to recover")
            );
        }
        fs::remove_file(&pending)?;
        fs::remove_file(&journal)?;
        atomic_write(
            &base.join("previous-runtime-version"),
            old_runtime.as_bytes(),
        )?;
        atomic_write(
            &root.join("state/installed-runtime-version"),
            manifest.runtime_version.as_bytes(),
        )?;
        let _ = fs::remove_dir_all(&staged);
        return Ok(());
    } else {
        anyhow::bail!("Unknown update action")
    }
}
