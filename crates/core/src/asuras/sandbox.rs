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
                    (libc::RLIMIT_NPROC, 4096),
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

#[cfg(all(test, target_os = "linux"))]
mod isolation_tests {
    use super::*;
    use std::{fs, process::Command};

    #[tokio::test]
    #[ignore = "Requires Linux bubblewrap and user namespaces"]
    async fn isolated_python_tests() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("test_example.py"), "import unittest\nclass Test(unittest.TestCase):\n def test_sum(self): self.assertEqual(1+1, 2)\n").unwrap();
        let result = run(dir.path().to_owned()).await.unwrap();
        assert_eq!(result["success"], true, "{result}");
        assert!(result["stderr"].as_str().unwrap().contains("Ran 1 test"));
    }

    #[tokio::test]
    #[ignore = "Requires Linux bubblewrap and user namespaces"]
    async fn isolated_python_cannot_read_host_files_or_connect_to_host() {
        let dir = tempfile::tempdir().unwrap();
        let secret = tempfile::NamedTempFile::new().unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let path = serde_json::to_string(secret.path().to_str().unwrap()).unwrap();
        let test = format!(
            r#"import unittest, os, socket
class Isolation(unittest.TestCase):
 def test_isolation(self):
  self.assertFalse(os.path.exists({path}))
  self.assertEqual(os.environ.get("HOME"), "/tmp")
  with socket.socket() as s:
   s.settimeout(1)
   self.assertNotEqual(s.connect_ex(("127.0.0.1", {port})), 0)
"#
        );
        fs::write(dir.path().join("test_isolation.py"), test).unwrap();
        let result = run(dir.path().to_owned()).await.unwrap();
        assert_eq!(result["success"], true, "{result}");
    }

    #[test]
    #[ignore = "Requires Linux bubblewrap, Git and user namespaces"]
    fn isolated_git_reads() {
        let dir = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            assert!(Command::new("/usr/bin/git")
                .current_dir(dir.path())
                .args(args)
                .status()
                .unwrap()
                .success());
        };
        git(&["init", "-q"]);
        fs::write(dir.path().join("example.txt"), "before\n").unwrap();
        git(&["add", "example.txt"]);
        git(&[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-qm",
            "Fixture",
        ]);
        fs::write(dir.path().join("example.txt"), "after\n").unwrap();
        let identity = super::super::root_identity(dir.path()).unwrap();
        assert!(git_read(dir.path(), &identity, "git.status", "example.txt")
            .unwrap()
            .contains(" M example.txt"));
        assert!(git_read(dir.path(), &identity, "git.diff", "example.txt")
            .unwrap()
            .contains("+after"));
        assert!(git_read(dir.path(), &identity, "git.log", ".")
            .unwrap()
            .contains("Fixture"));
    }

    #[test]
    #[ignore = "Requires Linux bubblewrap, pdftotext and user namespaces"]
    fn isolated_pdf_extraction() {
        use std::io::Write;
        let stream = "BT /F1 12 Tf 20 100 Td (Hello Vijaya) Tj ET";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_owned(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
            format!("<< /Length {} >>\nstream\n{}\nendstream", stream.len(), stream),
        ];
        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (i, object) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            writeln!(pdf, "{} 0 obj\n{}\nendobj", i + 1, object).unwrap();
        }
        let xref = pdf.len();
        writeln!(pdf, "xref\n0 6\n0000000000 65535 f ").unwrap();
        for offset in offsets {
            writeln!(pdf, "{offset:010} 00000 n ").unwrap();
        }
        write!(
            pdf,
            "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
        )
        .unwrap();
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(&pdf).unwrap();
        let result = pdf_text(fs::File::open(file.path()).unwrap()).unwrap();
        assert!(result.contains("Hello Vijaya"), "{result}");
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

/// Read Git metadata in an isolated, read-only view of the granted directory.
pub fn git_read(root: &Path, identity: &str, operation: &str, relative: &str) -> Result<String> {
    #[cfg(target_os = "linux")]
    {
        use std::io::Read;
        use std::os::{fd::AsRawFd, unix::process::CommandExt};
        ensure!(
            available()
                && Path::new("/usr/bin/git").is_file()
                && Path::new("/usr/bin/timeout").is_file(),
            "Isolated Git tools unavailable"
        );
        ensure!(
            operation == "git.log" || relative != ".",
            "Select a specific file"
        );
        if relative != "." {
            super::relative_parts(relative)?;
        }
        let dir = super::open_scoped(root, ".", true, identity)?;
        let fd = dir.as_raw_fd();
        // Require a real .git directory. Linked worktrees and symlinks are excluded.
        let dot = std::ffi::CString::new(".git")?;
        let gitfd = unsafe {
            libc::openat(
                fd,
                dot.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            )
        };
        ensure!(gitfd >= 0, "A standard Git directory is required");
        unsafe {
            libc::close(gitfd);
        }
        let empty_config = tempfile::NamedTempFile::new()?;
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
            "--ro-bind",
            &format!("/proc/self/fd/{fd}"),
            "/work",
            "--ro-bind",
        ]);
        cmd.arg(empty_config.path()).args([
            "/work/.git/config",
            "--tmpfs",
            "/tmp",
            "--chdir",
            "/work",
            "--setenv",
            "HOME",
            "/tmp",
            "--setenv",
            "GIT_CONFIG_NOSYSTEM",
            "1",
            "--setenv",
            "GIT_CONFIG_GLOBAL",
            "/dev/null",
            "--setenv",
            "GIT_OPTIONAL_LOCKS",
            "0",
            "--",
            "/usr/bin/timeout",
            "15",
            "/usr/bin/git",
            "--no-pager",
            "--no-optional-locks",
            "--literal-pathspecs",
            "-c",
            "safe.directory=/work",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=/dev/null",
        ]);
        match operation {
            "git.status" => {
                cmd.args([
                    "status",
                    "--porcelain=v1",
                    "--untracked-files=normal",
                    "--ignore-submodules=all",
                    "--",
                ]);
            }
            "git.diff" => {
                cmd.args([
                    "diff",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--ignore-submodules=all",
                    "--",
                ]);
            }
            "git.log" => {
                cmd.args([
                    "log",
                    "-10",
                    "--no-show-signature",
                    "--format=%H %aI %s",
                    "--",
                ]);
            }
            _ => anyhow::bail!("Unknown Git operation"),
        }
        if relative != "." {
            cmd.arg(relative);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        unsafe {
            cmd.pre_exec(move || {
                if libc::fcntl(fd, libc::F_SETFD, 0) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                for (resource, value) in [
                    (libc::RLIMIT_AS, 1024u64 * 1024 * 1024),
                    (libc::RLIMIT_CPU, 15),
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
        let mut bytes = Vec::new();
        child
            .stdout
            .take()
            .context("Missing Git output")?
            .take((super::MAX_TEXT + 1) as u64)
            .read_to_end(&mut bytes)?;
        if bytes.len() > super::MAX_TEXT {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("Git output exceeds limit");
        }
        ensure!(child.wait()?.success(), "Isolated Git operation failed");
        Ok(String::from_utf8(bytes)?)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (root, identity, operation, relative);
        anyhow::bail!("Isolated Git tools unavailable")
    }
}
