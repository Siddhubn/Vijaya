use super::*;

pub(super) fn relative_parts(relative: &str) -> Result<Vec<&str>> {
    ensure!(
        relative.len() <= 1024
            && !relative.chars().any(char::is_control)
            && !relative.contains(['\\', '\0', ':'])
            && !relative.starts_with('/'),
        "Invalid relative path"
    );
    if relative == "." {
        return Ok(vec![]);
    }
    let parts: Vec<_> = relative.split('/').collect();
    ensure!(
        !parts.iter().any(|p| {
            let n = p.to_ascii_lowercase();
            [
                "credentials",
                "secrets",
                "passwords",
                "id_rsa",
                "id_ed25519",
            ]
            .iter()
            .any(|x| n == *x || n.starts_with(&format!("{x}.")))
                || n.ends_with(".pem")
                || n.ends_with(".key")
                || n.ends_with(".p12")
                || n.ends_with(".pfx")
        }),
        "Credential paths are excluded"
    );
    ensure!(
        !parts.is_empty()
            && parts.len() <= 16
            && parts.iter().all(|p| !p.is_empty()
                && !p.starts_with('.')
                && !p.ends_with([' ', '.'])
                && !matches!(
                    p.to_ascii_uppercase().split('.').next().unwrap_or(""),
                    "CON"
                        | "PRN"
                        | "AUX"
                        | "NUL"
                        | "COM1"
                        | "COM2"
                        | "COM3"
                        | "COM4"
                        | "LPT1"
                        | "LPT2"
                        | "LPT3"
                )),
        "Unsafe path"
    );
    Ok(parts)
}
// Handle-relative no-follow traversal prevents symlink swaps on Unix. Unsupported
// platforms fail closed until a verified handle-relative adapter is available.
#[cfg(unix)]
pub(super) fn open_scoped_mode(
    root: &Path,
    relative: &str,
    directory: bool,
    identity: &str,
    write: bool,
) -> Result<fs::File> {
    use std::{
        ffi::CString,
        os::unix::{
            ffi::OsStrExt,
            io::{AsRawFd, FromRawFd},
        },
    };
    let parts = relative_parts(relative)?;
    let root_c = CString::new(root.as_os_str().as_bytes())?;
    let fd = unsafe {
        libc::open(
            root_c.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    ensure!(fd >= 0, "Cannot open granted root");
    let mut file = unsafe { fs::File::from_raw_fd(fd) };
    use std::os::unix::fs::MetadataExt;
    let metadata = file.metadata()?;
    ensure!(
        format!("{}:{}", metadata.dev(), metadata.ino()) == identity,
        "Granted directory changed"
    );
    for (i, part) in parts.iter().enumerate() {
        let c = CString::new(*part)?;
        let access = if write && i + 1 == parts.len() {
            libc::O_RDWR
        } else {
            libc::O_RDONLY
        };
        let flags = access
            | libc::O_NOFOLLOW
            | libc::O_CLOEXEC
            | libc::O_NONBLOCK
            | if i + 1 < parts.len() || directory {
                libc::O_DIRECTORY
            } else {
                0
            };
        #[cfg(target_os = "linux")]
        let fd = {
            #[repr(C)]
            struct OpenHow {
                flags: u64,
                mode: u64,
                resolve: u64,
            }
            let how = OpenHow {
                flags: flags as u64,
                mode: 0,
                resolve: 0x01 | 0x04 | 0x08,
            };
            unsafe {
                libc::syscall(
                    libc::SYS_openat2,
                    file.as_raw_fd(),
                    c.as_ptr(),
                    &how,
                    std::mem::size_of::<OpenHow>(),
                ) as i32
            }
        };
        #[cfg(not(target_os = "linux"))]
        let fd = unsafe { libc::openat(file.as_raw_fd(), c.as_ptr(), flags) };
        ensure!(fd >= 0, "Path unavailable or unsafe");
        file = unsafe { fs::File::from_raw_fd(fd) };
    }
    Ok(file)
}
#[cfg(windows)]
pub(super) fn open_scoped_mode(
    root: &Path,
    relative: &str,
    directory: bool,
    identity: &str,
    write: bool,
) -> Result<fs::File> {
    windows::open_scoped(root, &relative_parts(relative)?, directory, identity, write)
}
#[cfg(not(any(unix, windows)))]
pub(super) fn open_scoped_mode(_: &Path, _: &str, _: bool, _: &str, _: bool) -> Result<fs::File> {
    bail!("Scoped filesystem tools unavailable")
}
pub(super) fn open_scoped(
    root: &Path,
    relative: &str,
    directory: bool,
    identity: &str,
) -> Result<fs::File> {
    open_scoped_mode(root, relative, directory, identity, false)
}
pub(super) fn resource(
    s: &Store,
    root: &PortableRoot,
    agent: &str,
    resource_id: &str,
) -> Result<(PathBuf, String)> {
    let (path, binding, revoked, identity): (String, String, bool, String) = s
        .conn
        .query_row(
            "SELECT path,host,revoked,identity FROM asura_resources WHERE id=?1 AND agent_id=?2",
            params![resource_id, agent],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .context("Resource not granted to this Asura")?;
    ensure!(
        !revoked && binding == host(root),
        "Resource grant revoked or belongs to another host"
    );
    let path = PathBuf::from(path);
    Ok((path, identity))
}
pub(super) fn tool(
    s: &Store,
    root: &PortableRoot,
    agent: &str,
    name: &str,
    args: &Value,
    allowed: &[String],
) -> Result<Value> {
    ensure!(args.is_object(), "Invalid tool arguments");
    ensure!(
        ["resource_id", "relative"]
            .iter()
            .all(|k| args.get(k).is_some())
            && args
                .as_object()
                .unwrap()
                .keys()
                .all(|k| ["resource_id", "relative"].contains(&k.as_str())),
        "Unknown tool arguments"
    );
    let rid = field(args, "resource_id", 100)?;
    ensure!(
        allowed.iter().any(|x| x == rid),
        "Resource outside task scope"
    );
    let rel = field(args, "relative", 1024)?;
    let (dir, identity) = resource(s, root, agent, rid)?;
    match name {
        "git.status" | "git.diff" | "git.log" => {
            ensure!(
                name == "git.log" || rel != ".",
                "Select a specific file for Git status or diff"
            );
            if rel != "." {
                let file = open_scoped(&dir, rel, false, &identity)?;
                ensure!(file.metadata()?.is_file(), "Select a regular file");
            }
            let text = sandbox::git_read(&dir, &identity, name, rel)?;
            Ok(
                json!({"resource_id":rid,"relative":rel,"sha256":digest(text.as_bytes()),"text":text}),
            )
        }
        "fs.stat" | "fs.checksum" => {
            use std::io::Read;
            let mut file = open_scoped(&dir, rel, false, &identity)?;
            let meta = file.metadata()?;
            ensure!(meta.is_file(), "Not a regular file");
            let mut result = json!({"resource_id":rid,"relative":rel,"size":meta.len()});
            if name == "fs.checksum" {
                const LIMIT: u64 = 50 * 1024 * 1024;
                ensure!(meta.len() <= LIMIT, "File exceeds checksum limit");
                let mut hash = Sha256::new();
                let mut buffer = [0u8; 65536];
                let mut total = 0u64;
                loop {
                    let n = file.read(&mut buffer)?;
                    if n == 0 {
                        break;
                    }
                    total += n as u64;
                    ensure!(total <= LIMIT, "File exceeds checksum limit");
                    hash.update(&buffer[..n]);
                }
                result["sha256"] = json!(format!("{:x}", hash.finalize()));
            }
            Ok(result)
        }
        "fs.read_text" => {
            use std::io::Read;
            let f = open_scoped(&dir, rel, false, &identity)?;
            ensure!(f.metadata()?.is_file(), "Not a regular file");
            let is_docx = rel.to_ascii_lowercase().ends_with(".docx");
            let is_pdf = rel.to_ascii_lowercase().ends_with(".pdf");
            let limit = if is_docx || is_pdf {
                8 * 1024 * 1024
            } else {
                MAX_TEXT
            };
            let mut bytes = Vec::new();
            f.take((limit + 1) as u64).read_to_end(&mut bytes)?;
            ensure!(bytes.len() <= limit, "File exceeds read limit");
            let hash = digest(&bytes);
            let text = if is_pdf {
                use std::io::{Seek, SeekFrom};
                // Reuse the verified handle so the input cannot be swapped by name.
                let mut input = open_scoped(&dir, rel, false, &identity)?;
                input.seek(SeekFrom::Start(0))?;
                // Check the reopened handle against the bytes used for provenance.
                let mut check = Vec::new();
                input
                    .by_ref()
                    .take((limit + 1) as u64)
                    .read_to_end(&mut check)?;
                ensure!(digest(&check) == hash, "PDF changed during read");
                input.seek(SeekFrom::Start(0))?;
                sandbox::pdf_text(input)?
            } else if is_docx {
                crate::rag::docx_text_reader(std::io::Cursor::new(bytes))?
            } else {
                String::from_utf8(bytes).context("File is not UTF-8 text")?
            };
            ensure!(text.len() <= MAX_TEXT, "Extracted text exceeds read limit");
            Ok(json!({"resource_id":rid,"relative":rel,"sha256":hash,"text":text}))
        }
        "fs.list" => {
            let f = open_scoped(&dir, rel, true, &identity)?;
            Ok(json!({"resource_id":rid,"relative":rel,"entries":list_scoped(&f)?}))
        }
        _ => bail!("Tool is not registered"),
    }
}
pub(super) fn list_scoped(f: &fs::File) -> Result<Vec<Value>> {
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        let mut list = Vec::new();
        for entry in fs::read_dir(format!("/proc/self/fd/{}", f.as_raw_fd()))?.take(501) {
            let e = entry?;
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with('.') || e.file_type()?.is_symlink() {
                continue;
            }
            let m = e.metadata()?;
            list.push(json!({"name":n,"directory":m.is_dir(),"size":m.len(),
                "modified":m.modified().ok().and_then(|t|t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d|d.as_nanos().to_string())}));
        }
        ensure!(list.len() <= 500, "Directory exceeds listing limit");
        list.sort_by_key(|v| v["name"].as_str().unwrap_or("").to_owned());
        Ok(list)
    }
    #[cfg(windows)]
    {
        windows::list(f)
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = f;
        bail!("Directory listing unavailable")
    }
}
pub(super) fn root_identity(path: &Path) -> Result<String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let m = fs::metadata(path)?;
        Ok(format!("{}:{}", m.dev(), m.ino()))
    }
    #[cfg(windows)]
    {
        windows::root_identity(path)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        bail!("Scoped filesystem grants unavailable")
    }
}
pub(super) fn grant(s: &Store, root: &PortableRoot, v: &Value) -> Result<Value> {
    let agent = field(v, "agent_id", 100)?;
    profile(s, agent)?;
    ensure!(v["confirm"] == true, "Explicit resource grant required");
    let path = Path::new(field(v, "path", 4096)?).canonicalize()?;
    ensure!(
        path.is_dir() && path.parent().is_some(),
        "Select a specific directory"
    );
    let identity = root_identity(&path)?;
    let rid = id();
    s.conn.execute("INSERT INTO asura_resources(id,agent_id,host,path,revoked,created_at,identity) VALUES (?1,?2,?3,?4,0,?5,?6)",params![rid,agent,host(root),path.to_string_lossy(),now(),identity])?;
    event(
        s,
        None,
        Some(agent),
        "resource.granted",
        json!({"resource_id":rid}),
    )?;
    Ok(json!({"id":rid}))
}
pub(super) fn csv_inspect(
    s: &Store,
    root: &PortableRoot,
    agent: &str,
    args: &Value,
    allowed: &[String],
) -> Result<Value> {
    let read = tool(
        s,
        root,
        agent,
        "fs.read_text",
        &json!({"resource_id":args["resource_id"],"relative":args["relative"]}),
        allowed,
    )?;
    let text = read["text"].as_str().context("Missing CSV")?;
    let mut csv = csv::Reader::from_reader(text.as_bytes());
    let headers = csv.headers()?.clone();
    ensure!(headers.len() <= 100, "Too many columns");
    let mut count = 0usize;
    let mut numeric = vec![Vec::<f64>::new(); headers.len()];
    for row in csv.records() {
        let row = row?;
        count += 1;
        ensure!(count <= 10000, "Too many rows");
        for (i, value) in row.iter().enumerate() {
            if let Ok(n) = value.trim().parse::<f64>() {
                if n.is_finite() {
                    numeric[i].push(n)
                }
            }
        }
    }
    let columns:Vec<_>=headers.iter().enumerate().map(|(i,name)|{
        let values=&numeric[i];let sum:f64=values.iter().sum();
        json!({"name":name,"numeric_count":values.len(),"sum":if sum.is_finite() && !values.is_empty(){Some(sum)}else{None},
          "min":values.iter().copied().reduce(f64::min),"max":values.iter().copied().reduce(f64::max),
          "mean":if sum.is_finite() && !values.is_empty(){Some(sum/values.len() as f64)}else{None}})
    }).collect();
    Ok(
        json!({"source_sha256":read["sha256"],"resource_id":args["resource_id"],"relative":args["relative"],"rows":count,"columns":columns}),
    )
}
pub(super) fn calculate(args: &Value) -> Result<Value> {
    let values: Vec<f64> = serde_json::from_value(args["values"].clone())?;
    ensure!(
        !values.is_empty() && values.len() <= 1000 && values.iter().all(|n| n.is_finite()),
        "Invalid numeric inputs"
    );
    let op = field(args, "operation", 10)?;
    let value = match op {
        "sum" => values.iter().sum(),
        "mean" => values.iter().sum::<f64>() / values.len() as f64,
        "min" => values.iter().copied().reduce(f64::min).unwrap(),
        "max" => values.iter().copied().reduce(f64::max).unwrap(),
        _ => bail!("Unknown calculation"),
    };
    ensure!(value.is_finite(), "Calculation overflow");
    Ok(json!({"operation":op,"value":value,"count":values.len()}))
}
pub(super) fn search_files(
    s: &Store,
    root: &PortableRoot,
    agent: &str,
    args: &Value,
    allowed: &[String],
) -> Result<Value> {
    let rid = field(args, "resource_id", 100)?;
    let start = field(args, "relative", 1024)?;
    let query = field(args, "query", 100)?.to_lowercase();
    ensure!(
        allowed.iter().any(|r| r == rid),
        "Resource outside task scope"
    );
    let (path, identity) = resource(s, root, agent, rid)?;
    let mut queue = std::collections::VecDeque::from([(start.to_owned(), 0usize)]);
    let mut matches = Vec::new();
    let mut examined = 0;
    while let Some((rel, depth)) = queue.pop_front() {
        let dir = open_scoped(&path, &rel, true, &identity)?;
        for e in list_scoped(&dir)? {
            examined += 1;
            ensure!(examined <= 1000, "Search exceeds 1000 entries");
            let name = e["name"].as_str().unwrap_or("");
            if relative_parts(name).is_err() {
                continue;
            }
            let child = if rel == "." {
                name.to_owned()
            } else {
                format!("{rel}/{name}")
            };
            if name.to_lowercase().contains(&query) {
                matches.push(json!({"relative":child,"directory":e["directory"]}));
            }
            if e["directory"] == true && depth < 3 {
                queue.push_back((child, depth + 1));
            }
            if matches.len() >= 50 {
                return Ok(json!({"resource_id":rid,"matches":matches,"truncated":true}));
            }
        }
    }
    Ok(json!({"resource_id":rid,"matches":matches,"truncated":false}))
}

// Search bounded UTF-8 files using the same handle-relative scope checks as reads.
pub(super) fn search_text(
    s: &Store,
    root: &PortableRoot,
    agent: &str,
    args: &Value,
    allowed: &[String],
) -> Result<Value> {
    use std::io::Read;
    let rid = field(args, "resource_id", 100)?;
    let start = field(args, "relative", 1024)?;
    let query = field(args, "query", 100)?.to_lowercase();
    ensure!(
        allowed.iter().any(|r| r == rid),
        "Resource outside task scope"
    );
    let (path, identity) = resource(s, root, agent, rid)?;
    let mut queue = std::collections::VecDeque::from([(start.to_owned(), 0usize)]);
    let mut matches = Vec::new();
    let mut entries = 0usize;
    let mut bytes = 0usize;
    let mut skipped = 0usize;
    let mut truncated = false;
    'scan: while let Some((rel, depth)) = queue.pop_front() {
        let dir = open_scoped(&path, &rel, true, &identity)?;
        for entry in list_scoped(&dir)? {
            entries += 1;
            if entries > 1000 {
                truncated = true;
                break 'scan;
            }
            let name = entry["name"].as_str().unwrap_or("");
            let child = if rel == "." {
                name.to_owned()
            } else {
                format!("{rel}/{name}")
            };
            if relative_parts(&child).is_err() {
                skipped += 1;
                continue;
            }
            if entry["directory"] == true {
                if depth < 3 {
                    queue.push_back((child, depth + 1));
                } else {
                    truncated = true;
                }
                continue;
            }
            let extension = Path::new(name)
                .extension()
                .and_then(|x| x.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ![
                "txt", "md", "rs", "py", "js", "ts", "tsx", "jsx", "json", "csv", "log", "sql",
                "toml", "yaml", "yml", "html", "css", "java", "c", "h", "cpp", "go", "sh",
            ]
            .contains(&extension.as_str())
            {
                skipped += 1;
                continue;
            }
            let mut file = match open_scoped(&path, &child, false, &identity) {
                Ok(f) => f,
                Err(_) => {
                    skipped += 1;
                    continue;
                }
            };
            let meta = file.metadata()?;
            if !meta.is_file() || meta.len() > MAX_TEXT as u64 {
                skipped += 1;
                continue;
            }
            if bytes + meta.len() as usize > 2 * 1024 * 1024 {
                truncated = true;
                break 'scan;
            }
            let mut data = Vec::new();
            file.by_ref()
                .take((MAX_TEXT + 1) as u64)
                .read_to_end(&mut data)?;
            bytes += data.len();
            if data.len() > MAX_TEXT {
                skipped += 1;
                continue;
            }
            let Ok(text) = std::str::from_utf8(&data) else {
                skipped += 1;
                continue;
            };
            let hash = digest(&data);
            for (index, line) in text.lines().enumerate() {
                if line.to_lowercase().contains(&query) {
                    matches.push(json!({"relative":child,"line":index+1,"snippet":line.chars().take(300).collect::<String>(),"sha256":hash}));
                    if matches.len() >= 50 {
                        truncated = true;
                        break 'scan;
                    }
                }
            }
        }
    }
    Ok(
        json!({"resource_id":rid,"relative":start,"matches":matches,"files_skipped":skipped,
        "bytes_read":bytes,"truncated":truncated}),
    )
}

pub(super) fn knowledge_query(
    s: &Store,
    agent: &str,
    args: &Value,
    allowed: &[String],
) -> Result<Value> {
    let doc = field(args, "document_id", 100)?;
    let query = field(args, "query", 500)?;
    ensure!(
        allowed.iter().any(|d| d == doc),
        "Document outside task scope"
    );
    let terms: Vec<_> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() > 2)
        .map(str::to_lowercase)
        .collect();
    let _:String=s.conn.query_row("SELECT document_id FROM asura_knowledge WHERE agent_id=?1 AND document_id=?2 AND revoked=0",params![agent,doc],|r|r.get(0)).context("Document grant revoked")?;
    let mut stmt=s.conn.prepare("SELECT d.id,d.sha256,coalesce(d.source_name,d.path),c.chunk_index,c.content,c.metadata_json FROM chunks c JOIN documents d ON d.id=c.document_id JOIN asura_knowledge g ON g.document_id=d.id WHERE g.agent_id=?1 AND g.revoked=0 AND d.id=?2 LIMIT 10000")?;
    let mut cursor = stmt.query(params![agent, doc])?;
    let mut results = Vec::new();
    while let Some(r) = cursor.next()? {
        let content: String = r.get(4)?;
        let lower = content.to_lowercase();
        let score: usize = terms.iter().map(|t| lower.matches(t).count()).sum();
        if score > 0 {
            let metadata: String = r.get(5)?;
            let page = serde_json::from_str::<Value>(&metadata)
                .ok()
                .and_then(|v| v["page"].as_u64());
            results.push((score,json!({"document_id":r.get::<_,String>(0)?,"sha256":r.get::<_,String>(1)?,
              "source":r.get::<_,String>(2)?,"chunk":r.get::<_,i64>(3)?,"page":page,"text":content.chars().take(1800).collect::<String>()})));
        }
    }
    results.sort_by(|a, b| b.0.cmp(&a.0));
    results.truncate(5);
    Ok(json!({"document_id":doc,"matches":results.into_iter().map(|(_,v)|v).collect::<Vec<_>>()}))
}
