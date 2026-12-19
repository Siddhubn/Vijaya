//! Read-only, bounded local context for developer prompts.
use anyhow::{Context, Result};
use std::{
    fs,
    io::Read,
    path::Path,
    process::{Command, Stdio},
};

pub const PRESETS: &[(&str, &str)] = &[
    (
        "Code generation",
        "Implement the requested code and explain the changes.",
    ),
    (
        "Code explanation",
        "Explain the code, its behavior and potential issues.",
    ),
    (
        "Repository analysis",
        "Analyze this repository's structure and dependencies.",
    ),
    (
        "Git diff analysis",
        "Review this diff for bugs and regressions.",
    ),
    (
        "Log analysis",
        "Analyze these logs and identify likely causes.",
    ),
    (
        "JSON processing",
        "Transform or validate the provided JSON.",
    ),
    ("SQL assistance", "Help write or explain the requested SQL."),
    (
        "API testing",
        "Draft local API test cases for the provided specification.",
    ),
    (
        "Documentation search",
        "Use the local knowledge sources to answer the question.",
    ),
];
pub fn preset(name: &str) -> Result<&'static str> {
    PRESETS
        .iter()
        .find(|(label, _)| *label == name)
        .map(|(_, prompt)| *prompt)
        .context("Unknown developer task")
}
const LIMIT: usize = 128 * 1024;
pub fn context(path: &Path, diff: bool) -> Result<String> {
    let root = path.canonicalize().context("Cannot open project path")?;
    anyhow::ensure!(root.is_dir(), "Project path must be a directory");
    if diff {
        let mut child = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args([
                "-c",
                "core.fsmonitor=false",
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("Git is required for diff analysis")?;
        let mut bytes = Vec::new();
        child
            .stdout
            .take()
            .unwrap()
            .take((LIMIT + 1) as u64)
            .read_to_end(&mut bytes)?;
        if bytes.len() > LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("Git diff exceeds context limit");
        }
        anyhow::ensure!(child.wait()?.success(), "Git diff failed");
        return Ok(String::from_utf8_lossy(&bytes).into_owned());
    }
    fn visit(
        root: &Path,
        dir: &Path,
        out: &mut String,
        count: &mut usize,
        depth: usize,
    ) -> Result<()> {
        if depth > 8 {
            return Ok(());
        }
        let mut entries = fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            if *count >= 64 || out.len() >= LIMIT {
                break;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.')
                || [
                    "node_modules",
                    "target",
                    "dist",
                    "build",
                    "vendor",
                    "models",
                ]
                .contains(&name.as_str())
            {
                continue;
            }
            let ty = e.file_type()?;
            if ty.is_symlink() {
                continue;
            }
            if ty.is_dir() {
                visit(root, &e.path(), out, count, depth + 1)?;
                continue;
            }
            if !ty.is_file()
                || name.to_lowercase().contains("secret")
                || name.ends_with(".pem")
                || name.ends_with(".key")
            {
                continue;
            }
            let path = e.path();
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if ![
                "rs", "py", "js", "jsx", "ts", "tsx", "json", "toml", "md", "txt", "sql", "yaml",
                "yml", "c", "cpp", "h", "java", "go", "log",
            ]
            .contains(&ext)
            {
                continue;
            }
            if e.metadata()?.len() > 32 * 1024 {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            if text.contains('\0') {
                continue;
            }
            let block = format!(
                "\n--- {} ---\n{}\n",
                path.strip_prefix(root)?.display(),
                text
            );
            if out.len() + block.len() > LIMIT {
                continue;
            }
            out.push_str(&block);
            *count += 1;
        }
        Ok(())
    }
    let mut out = String::new();
    visit(&root, &root, &mut out, &mut 0, 0)?;
    Ok(out)
}
