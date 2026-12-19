use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct PortableRoot {
    pub path: PathBuf,
    identity: String,
}
impl PortableRoot {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        fs::create_dir_all(path.as_ref())?;
        let path = path.as_ref().canonicalize()?;
        for dir in [
            "app",
            "launcher",
            "runtime",
            "models",
            "conversations",
            "knowledge",
            "config",
            "cache",
            "logs",
            "backups",
            "diagnostics",
            "state",
        ] {
            let p = path.join(dir);
            if p.exists() {
                anyhow::ensure!(
                    !fs::symlink_metadata(&p)?.file_type().is_symlink(),
                    "Portable directory is a symlink: {dir}"
                );
            }
            fs::create_dir_all(p)?;
        }
        let id = path.join("state/device-id");
        if !id.exists() {
            atomic_write(&id, Uuid::new_v4().to_string().as_bytes())?;
        }
        Self::existing(&path)
    }
    /// Open an already mounted installation without creating anything.
    pub fn existing(path: &Path) -> Result<Self> {
        let identity = fs::read_to_string(path.join("state/device-id"))
            .context("Portable storage is disconnected")?;
        anyhow::ensure!(!identity.trim().is_empty(), "Invalid portable identity");
        Ok(Self {
            path: path.to_path_buf(),
            identity,
        })
    }
    pub fn validate_identity(&self) -> Result<()> {
        let current = fs::read_to_string(self.path.join("state/device-id"))
            .context("Portable storage is disconnected")?;
        anyhow::ensure!(
            current == self.identity,
            "A different portable drive is connected"
        );
        Ok(())
    }
    pub fn discover(explicit: Option<PathBuf>) -> Result<Self> {
        if let Some(p) = explicit.or_else(|| std::env::var_os("VIJAYA_ROOT").map(PathBuf::from)) {
            return Self::open(p);
        }
        let exe = std::env::current_exe()?;
        let parent = exe.parent().context("Executable has no parent")?;
        let root = parent
            .ancestors()
            .find(|p| p.join("state/device-id").exists())
            .unwrap_or(parent);
        Self::open(root)
    }
    pub fn resolve(&self, relative: &str) -> Result<PathBuf> {
        self.validate_identity()?;
        let p = Path::new(relative);
        anyhow::ensure!(
            !p.is_absolute()
                && p.components()
                    .all(|c| matches!(c, std::path::Component::Normal(_))),
            "Invalid relative path"
        );
        let joined = self.path.join(p);
        let mut ancestor = joined.as_path();
        while !ancestor.exists() {
            ancestor = ancestor.parent().context("Invalid path")?;
        }
        anyhow::ensure!(
            ancestor.canonicalize()?.starts_with(&self.path),
            "Path escapes portable root"
        );
        Ok(joined)
    }
    pub fn info(&self) -> StorageInfo {
        storage_info(&self.path)
    }
    /// Hold a shared lease while any application process uses portable state.
    pub fn session_lock(&self) -> Result<File> {
        self.validate_identity()?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.path.join("state/session.lock"))?;
        file.try_lock_shared().map_err(|_| {
            anyhow::anyhow!("Portable storage is being updated or prepared for removal")
        })?;
        Ok(file)
    }
    pub fn exclusive_lock(&self) -> Result<File> {
        self.validate_identity()?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.path.join("state/session.lock"))?;
        file.try_lock()
            .map_err(|_| anyhow::anyhow!("Close other Vijaya processes first"))?;
        Ok(file)
    }
    pub fn safe_remove(&self) -> Result<()> {
        let _lease = self.exclusive_lock()?;
        let db = crate::store::Store::open(self)?;
        db.checkpoint()?;
        atomic_write(&self.path.join("state/clean"), b"clean")?;
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StorageInfo {
    pub path: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub filesystem: String,
    pub read_only: bool,
}
#[cfg(unix)]
fn storage_info(path: &Path) -> StorageInfo {
    use std::os::unix::ffi::OsStrExt;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    let c = std::ffi::CString::new(path.as_os_str().as_bytes()).ok();
    let ok = c
        .as_ref()
        .map(|p| unsafe { libc::statvfs(p.as_ptr(), &mut s) == 0 })
        .unwrap_or(false);
    let mut info = StorageInfo {
        path: path.display().to_string(),
        ..Default::default()
    };
    if ok {
        info.total_bytes = s.f_blocks as u64 * s.f_frsize as u64;
        info.free_bytes = s.f_bavail as u64 * s.f_frsize as u64;
        info.read_only = s.f_flag & libc::ST_RDONLY as u64 != 0;
    }
    #[cfg(target_os = "linux")]
    if let Ok(mounts) = fs::read_to_string("/proc/mounts") {
        let mut best = 0;
        for line in mounts.lines() {
            let v: Vec<_> = line.split_whitespace().collect();
            if v.len() > 2 {
                let mount = v[1].replace("\\040", " ");
                if path.starts_with(&mount) && mount.len() > best {
                    best = mount.len();
                    info.filesystem = v[2].into();
                }
            }
        }
    }
    info
}
#[cfg(windows)]
fn storage_info(path: &Path) -> StorageInfo {
    let mut info = StorageInfo {
        path: path.display().to_string(),
        ..Default::default()
    };
    if let Some(prefix) = path.to_str().and_then(|s| s.get(..2)) {
        if let Ok(out)=std::process::Command::new("powershell").args(["-NoProfile","-NonInteractive","-Command",&format!("Get-CimInstance Win32_LogicalDisk -Filter \"DeviceID='{}'\" | Select-Object Size,FreeSpace,FileSystem | ConvertTo-Json",prefix)]).output() {
            if let Ok(v)=serde_json::from_slice::<serde_json::Value>(&out.stdout) { info.total_bytes=v["Size"].as_u64().unwrap_or(0);info.free_bytes=v["FreeSpace"].as_u64().unwrap_or(0);info.filesystem=v["FileSystem"].as_str().unwrap_or("").into(); }
        }
    }
    info
}
pub fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path.parent().context("Missing parent")?;
    fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(".{}.tmp", Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)?;
        sync_dir(parent);
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
fn sync_dir(path: &Path) {
    #[cfg(unix)]
    {
        if let Ok(f) = File::open(path) {
            let _ = f.sync_all();
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}
pub fn probe(root: &PortableRoot, bytes: usize) -> Result<(f64, f64)> {
    use std::io::Read;
    use std::time::Instant;
    let n = bytes.clamp(4096, 8 * 1024 * 1024);
    let path = root
        .path
        .join("cache")
        .join(format!("probe-{}", Uuid::new_v4()));
    let data = vec![0x5a; n];
    let start = Instant::now();
    let result = (|| -> Result<(f64, f64)> {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        f.write_all(&data)?;
        f.sync_all()?;
        let write = n as f64 / 1e6 / start.elapsed().as_secs_f64();
        drop(f);
        let start = Instant::now();
        File::open(&path)?.read_exact(&mut vec![0; n])?;
        Ok((n as f64 / 1e6 / start.elapsed().as_secs_f64(), write))
    })();
    let _ = fs::remove_file(path);
    result
}
