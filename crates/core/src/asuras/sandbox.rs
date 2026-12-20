//! Optional Linux test isolation. If user namespaces or bubblewrap are
//! unavailable, commands remain disabled. No shell or package installation.
use anyhow::{ensure, Context, Result};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
pub fn available() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("/usr/bin/bwrap")
            .args([
                "--unshare-all",
                "--die-with-parent",
                "--new-session",
                "--cap-drop",
                "ALL",
                "--ro-bind",
                "/usr",
                "/usr",
                "--symlink",
                "usr/bin",
                "/bin",
                "--symlink",
                "usr/lib",
                "/lib",
                "--symlink",
                "usr/lib64",
                "/lib64",
                "--proc",
                "/proc",
                "--dev",
                "/dev",
                "--",
                "/usr/bin/true",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}
pub fn binary_hash() -> Result<String> {
    #[cfg(target_os = "linux")]
    {
        let a = crate::registry::checksum(Path::new("/usr/bin/bwrap"))?;
        let b = crate::registry::checksum(Path::new("/usr/bin/python3"))?;
        Ok(super::digest(format!("{a}:{b}").as_bytes()))
    }
    #[cfg(not(target_os = "linux"))]
    {
        anyhow::bail!("Sandbox unavailable")
    }
}
pub async fn run(workspace: PathBuf) -> Result<serde_json::Value> {
    ensure!(available(), "Verified Linux sandbox unavailable");
    #[cfg(target_os = "linux")]
    {
        use tokio::io::AsyncReadExt;
        let mut cmd = tokio::process::Command::new("/usr/bin/bwrap");
        cmd.args([
            "--unshare-all",
            "--die-with-parent",
            "--new-session",
            "--cap-drop",
            "ALL",
            "--clearenv",
            "--ro-bind",
            "/usr",
            "/usr",
            "--symlink",
            "usr/bin",
            "/bin",
            "--symlink",
            "usr/lib",
            "/lib",
            "--symlink",
            "usr/lib64",
            "/lib64",
            "--proc",
            "/proc",
            "--dev",
            "/dev",
            "--tmpfs",
            "/tmp",
            "--bind",
        ])
        .arg(workspace)
        .args([
            "/work",
            "--chdir",
            "/work",
            "--setenv",
            "HOME",
            "/tmp",
            "--setenv",
            "PATH",
            "/usr/bin",
            "--",
            "/usr/bin/python3",
            "-I",
            "-B",
            "-m",
            "unittest",
            "discover",
            "-s",
            "/work",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
        unsafe {
            cmd.pre_exec(|| {
                for (resource, value) in [
                    (libc::RLIMIT_AS, 1024u64 * 1024 * 1024),
                    (libc::RLIMIT_CPU, 60),
                    (libc::RLIMIT_FSIZE, 16 * 1024 * 1024),
                    (libc::RLIMIT_NPROC, 64),
                    (libc::RLIMIT_NOFILE, 128),
                ] {
                    let limit = libc::rlimit {
                        rlim_cur: value,
                        rlim_max: value,
                    };
                    if libc::setrlimit(resource, &limit) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                }
                Ok(())
            });
        }
        let mut child = cmd.spawn()?;
        let stdout = child.stdout.take().context("Missing stdout")?;
        let stderr = child.stderr.take().context("Missing stderr")?;
        let result = tokio::time::timeout(Duration::from_secs(75), async {
            let read = |r: tokio::process::ChildStdout| async move {
                let mut b = Vec::new();
                r.take(32769).read_to_end(&mut b).await?;
                Ok::<_, std::io::Error>(b)
            };
            let read_err = async move {
                let mut b = Vec::new();
                stderr.take(32769).read_to_end(&mut b).await?;
                Ok::<_, std::io::Error>(b)
            };
            let (out, err) = tokio::try_join!(read(stdout), read_err)?;
            ensure!(
                out.len() <= 32768 && err.len() <= 32768,
                "Sandbox output limit exceeded"
            );
            let status = child.wait().await?;
            Ok::<_, anyhow::Error>(
                serde_json::json!({"exit_code":status.code(),"success":status.success(),
                "stdout":String::from_utf8_lossy(&out),"stderr":String::from_utf8_lossy(&err)}),
            )
        })
        .await;
        if result.is_err() {
            let _ = child.kill().await;
        }
        result.context("Sandbox timed out")?
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = workspace;
        anyhow::bail!("Sandbox unavailable")
    }
}

/// Extract text from an already scoped PDF handle in the Linux sandbox.
pub fn pdf_text(input: std::fs::File) -> Result<String> {
    #[cfg(target_os = "linux")]
    {
        use std::io::Read;
        use std::os::unix::process::CommandExt;
        ensure!(
            available()
                && Path::new("/usr/bin/pdftotext").is_file()
                && Path::new("/usr/bin/timeout").is_file(),
            "Isolated PDF extraction unavailable"
        );
        let mut cmd = std::process::Command::new("/usr/bin/bwrap");
        cmd.args([
            "--unshare-all",
            "--die-with-parent",
            "--new-session",
            "--cap-drop",
            "ALL",
            "--clearenv",
            "--ro-bind",
            "/usr",
            "/usr",
            "--symlink",
            "usr/bin",
            "/bin",
            "--symlink",
            "usr/lib",
            "/lib",
            "--symlink",
            "usr/lib64",
            "/lib64",
            "--proc",
            "/proc",
            "--dev",
            "/dev",
            "--tmpfs",
            "/tmp",
            "--",
            "/usr/bin/timeout",
            "15",
            "/usr/bin/pdftotext",
            "-layout",
            "-",
            "-",
        ])
        .stdin(Stdio::from(input))
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
        unsafe {
            cmd.pre_exec(|| {
                for (resource, value) in [
                    (libc::RLIMIT_AS, 1024u64 * 1024 * 1024),
                    (libc::RLIMIT_CPU, 15),
                    (libc::RLIMIT_NOFILE, 64),
                ] {
                    let limit = libc::rlimit {
                        rlim_cur: value,
                        rlim_max: value,
                    };
                    if libc::setrlimit(resource, &limit) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                }
                Ok(())
            });
        }
        let mut child = cmd.spawn()?;
        let mut bytes = Vec::new();
        let read = child
            .stdout
            .take()
            .context("Missing PDF output")?
            .take((super::MAX_TEXT + 1) as u64)
            .read_to_end(&mut bytes);
        if read.is_err() || bytes.len() > super::MAX_TEXT {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("PDF extraction exceeded output limit");
        }
        ensure!(child.wait()?.success(), "PDF extraction failed");
        Ok(String::from_utf8(bytes)?)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = input;
        anyhow::bail!("Isolated PDF extraction unavailable")
    }
}
