//! Reviewed Python MCP servers run only inside the networkless Linux sandbox.
use super::*;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};

const MAX_SCRIPT: usize = 128 * 1024;
const MAX_MESSAGE: usize = 64 * 1024;

fn script_bytes(path: &Path) -> Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    ensure!(
        meta.is_file() && !meta.file_type().is_symlink() && meta.len() <= MAX_SCRIPT as u64,
        "Invalid MCP script"
    );
    let bytes = fs::read(path)?;
    ensure!(
        bytes.len() <= MAX_SCRIPT && std::str::from_utf8(&bytes).is_ok(),
        "Invalid MCP script"
    );
    reject_secrets(std::str::from_utf8(&bytes)?)?;
    Ok(bytes)
}

fn descriptor(raw: &Value) -> Result<Value> {
    let name = field(raw, "name", 80)?;
    ensure!(
        name.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.'),
        "Invalid MCP tool name"
    );
    let schema = &raw["inputSchema"];
    ensure!(
        schema["type"] == "object" && schema["additionalProperties"] == false,
        "MCP tools must have a closed object schema"
    );
    ensure!(
        schema.as_object().is_some_and(|o| o.keys().all(|k| [
            "type",
            "properties",
            "required",
            "additionalProperties",
            "description",
            "title",
            "$schema"
        ]
        .contains(&k.as_str()))),
        "Unsupported MCP schema constraint"
    );
    let properties = schema["properties"]
        .as_object()
        .context("Missing MCP properties")?;
    ensure!(properties.len() <= 16, "Too many MCP properties");
    for (key, prop) in properties {
        ensure!(
            key.len() <= 80 && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
            "Invalid MCP argument name"
        );
        ensure!(
            ["string", "number", "integer", "boolean"]
                .contains(&prop["type"].as_str().unwrap_or("")),
            "Unsupported MCP argument type"
        );
        ensure!(
            prop.as_object().is_some_and(|o| o.keys().all(|k| [
                "type",
                "description",
                "title",
                "enum",
                "minimum",
                "maximum",
                "maxLength",
                "minLength"
            ]
            .contains(&k.as_str()))),
            "Unsupported MCP argument constraint"
        );
        if let Some(values) = prop["enum"].as_array() {
            ensure!(
                !values.is_empty()
                    && values.len() <= 32
                    && values
                        .iter()
                        .all(|v| v.is_string() || v.is_number() || v.is_boolean()),
                "Invalid MCP enum"
            );
        }
    }
    let required: Vec<String> =
        serde_json::from_value(schema.get("required").cloned().unwrap_or_else(|| json!([])))?;
    ensure!(
        required.iter().all(|k| properties.contains_key(k)),
        "Invalid MCP required arguments"
    );
    let result = json!({"name":name,"description":raw["description"].as_str().unwrap_or("").chars().take(1000).collect::<String>(),
        "inputSchema":schema});
    ensure!(result.to_string().len() <= 8192, "MCP descriptor too large");
    Ok(result)
}

pub(super) fn arguments(desc: &Value, args: &Value) -> Result<()> {
    let schema = &desc["inputSchema"];
    let props = schema["properties"]
        .as_object()
        .context("Invalid MCP schema")?;
    let obj = args.as_object().context("Invalid MCP arguments")?;
    ensure!(
        obj.keys().all(|k| props.contains_key(k)),
        "Unknown MCP argument"
    );
    if let Some(required) = schema["required"].as_array() {
        ensure!(
            required
                .iter()
                .all(|k| k.as_str().is_some_and(|s| obj.contains_key(s))),
            "Missing MCP argument"
        );
    }
    for (key, value) in obj {
        let p = &props[key];
        let valid = match p["type"].as_str().unwrap_or("") {
            "string" => value.as_str().is_some_and(|s| {
                s.len() <= 4096
                    && !s.contains('\0')
                    && s.chars().count() >= p["minLength"].as_u64().unwrap_or(0) as usize
                    && s.chars().count()
                        <= p["maxLength"].as_u64().unwrap_or(4096).min(4096) as usize
            }),
            "number" => value.is_number(),
            "integer" => value.as_i64().is_some(),
            "boolean" => value.is_boolean(),
            _ => false,
        };
        ensure!(valid, "Invalid MCP argument type");
        if let Some(options) = p["enum"].as_array() {
            ensure!(options.contains(value), "Invalid MCP argument value");
        }
        if let Some(n) = value.as_f64() {
            ensure!(
                n >= p["minimum"].as_f64().unwrap_or(f64::MIN)
                    && n <= p["maximum"].as_f64().unwrap_or(f64::MAX),
                "MCP argument out of range"
            );
        }
    }
    ensure!(args.to_string().len() <= 8192, "MCP arguments too large");
    Ok(())
}

async fn send<W: tokio::io::AsyncWrite + Unpin>(w: &mut W, value: Value) -> Result<()> {
    let mut bytes = serde_json::to_vec(&value)?;
    bytes.push(b'\n');
    w.write_all(&bytes).await?;
    w.flush().await?;
    Ok(())
}
async fn response<R: tokio::io::AsyncBufRead + Unpin>(r: &mut R, id: i64) -> Result<Value> {
    for _ in 0..16 {
        let mut line = Vec::new();
        let n = r
            .take((MAX_MESSAGE + 1) as u64)
            .read_until(b'\n', &mut line)
            .await?;
        ensure!(
            n > 0 && n <= MAX_MESSAGE && line.last() == Some(&b'\n'),
            "Invalid MCP response length"
        );
        let message: Value = serde_json::from_slice(&line)?;
        ensure!(message["jsonrpc"] == "2.0", "Invalid MCP response");
        if message.get("id").is_none() {
            continue;
        }
        ensure!(
            message["id"] == id && message.get("error").is_none(),
            "MCP request failed"
        );
        return message.get("result").cloned().context("Missing MCP result");
    }
    bail!("Too many MCP notifications")
}

async fn protocol<R: tokio::io::AsyncBufRead + Unpin, W: tokio::io::AsyncWrite + Unpin>(
    reader: &mut R,
    writer: &mut W,
    call: Option<(&str, &Value, &Value)>,
) -> Result<Value> {
    send(writer,json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26",
        "capabilities":{},"clientInfo":{"name":"Vijaya","version":"2.0"}}})).await?;
    let init = response(reader, 1).await?;
    ensure!(
        ["2024-11-05", "2025-03-26", "2025-06-18"]
            .contains(&init["protocolVersion"].as_str().unwrap_or("")),
        "Unsupported MCP protocol version"
    );
    send(
        writer,
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
    )
    .await?;
    send(
        writer,
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
    )
    .await?;
    let list = response(reader, 2).await?;
    let tools = list["tools"].as_array().context("Missing MCP tools")?;
    ensure!(
        tools.len() <= 50 && list.get("nextCursor").is_none(),
        "MCP tool list exceeds supported limits"
    );
    let descriptors = tools.iter().map(descriptor).collect::<Result<Vec<_>>>()?;
    if let Some((name, args, expected)) = call {
        let desc = descriptors
            .iter()
            .find(|d| d["name"] == name)
            .context("MCP tool changed")?;
        ensure!(desc == expected, "MCP descriptor changed");
        arguments(desc, args)?;
        send(writer,json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":name,"arguments":args}})).await?;
        let result = response(reader, 3).await?;
        ensure!(result["isError"] != true, "MCP tool returned an error");
        return Ok(json!({"descriptor":desc,"result":result}));
    }
    Ok(json!({"tools":descriptors}))
}

async fn exchange(bytes: &[u8], call: Option<(&str, &Value, &Value)>) -> Result<Value> {
    ensure!(sandbox::available(), "Isolated Linux sandbox unavailable");
    #[cfg(target_os = "linux")]
    {
        use std::process::Stdio;
        let temp = tempfile::tempdir()?;
        let script = temp.path().join("server.py");
        fs::write(&script, bytes)?;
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
            "--ro-bind",
        ])
        .arg(&script)
        .args([
            "/server.py",
            "--tmpfs",
            "/tmp",
            "--chdir",
            "/tmp",
            "--",
            "/usr/bin/python3",
            "-I",
            "-B",
            "/server.py",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
        unsafe {
            cmd.pre_exec(|| {
                for (resource, value) in [
                    (libc::RLIMIT_AS, 512u64 * 1024 * 1024),
                    (libc::RLIMIT_CPU, 20),
                    (libc::RLIMIT_FSIZE, 1024 * 1024),
                    (libc::RLIMIT_NPROC, 4096),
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
        let mut writer = child.stdin.take().context("Missing MCP stdin")?;
        let mut reader =
            tokio::io::BufReader::new(child.stdout.take().context("Missing MCP stdout")?);
        let result = tokio::time::timeout(
            Duration::from_secs(25),
            protocol(&mut reader, &mut writer, call),
        )
        .await
        .context("MCP request timed out")?;
        let _ = child.kill().await;
        result
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (bytes, call);
        bail!("MCP isolation unavailable on this host")
    }
}

pub(super) fn stored(s: &Store, agent: &str, tid: &str) -> Result<Value> {
    let (raw,status):(String,String)=s.conn.query_row(
        "SELECT fixture_json,status FROM asura_custom_tools WHERE id=?1 AND agent_id=?2 AND base_tool='mcp.call'",
        params![tid,agent],|r|Ok((r.get(0)?,r.get(1)?))).context("MCP tool not found")?;
    let data: Value = serde_json::from_str(&raw)?;
    Ok(json!({"data":data,"status":status}))
}
fn script_from_store(root: &PortableRoot, data: &Value) -> Result<Vec<u8>> {
    let hash = field(data, "script_sha256", 64)?;
    ensure!(
        hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid script checksum"
    );
    let path = root.resolve(&format!("state/asura-mcp/{hash}.py"))?;
    let bytes = script_bytes(&path)?;
    ensure!(digest(&bytes) == hash, "MCP script changed");
    Ok(bytes)
}
pub(super) fn validate_call(s: &Store, agent: &str, args: &Value) -> Result<()> {
    let tid = field(args, "tool_id", 100)?;
    let info = stored(s, agent, tid)?;
    ensure!(info["status"] == "approved", "MCP tool not approved");
    arguments(&info["data"]["descriptor"], &args["arguments"])
}
pub(super) async fn call(
    root: &PortableRoot,
    agent: &str,
    args: &Value,
    selected: &[String],
) -> Result<Value> {
    let data = {
        let s = Store::open(root)?;
        validate_call(&s, agent, args)?;
        stored(&s, agent, field(args, "tool_id", 100)?)?["data"].clone()
    };
    let tid = field(args, "tool_id", 100)?;
    ensure!(
        selected.iter().any(|id| id == tid),
        "MCP tool outside task scope"
    );
    let bytes = script_from_store(root, &data)?;
    let name = field(&data["descriptor"], "name", 80)?;
    let result = exchange(
        &bytes,
        Some((name, &args["arguments"], &data["descriptor"])),
    )
    .await?;
    ensure!(
        result["descriptor"] == data["descriptor"],
        "MCP descriptor changed"
    );
    {
        let s = Store::open(root)?;
        validate_call(&s, agent, args)?;
        ensure!(stored(&s, agent, tid)?["data"] == data, "MCP tool changed");
    }
    Ok(result["result"].clone())
}

pub(super) async fn dispatch(root: &PortableRoot, v: &Value, op: &str) -> Result<Value> {
    let s = Store::open(root)?;
    let agent = field(v, "agent_id", 100)?;
    profile(&s, agent)?;
    if op == "mcp.list" {
        return rows(&s,"SELECT id,name,status,fixture_json,test_result FROM asura_custom_tools WHERE agent_id=?1 AND base_tool='mcp.call' ORDER BY created_at DESC LIMIT 100",&[&agent]);
    }
    if op == "mcp.preview" {
        let bytes = script_bytes(Path::new(field(v, "path", 4096)?))?;
        return Ok(
            json!({"sha256":digest(&bytes),"bytes":bytes.len(),"source":std::str::from_utf8(&bytes)?,
            "sandbox_available":sandbox::available()}),
        );
    }
    ensure!(v["confirm"] == true, "Confirm the MCP action");
    if op == "mcp.inspect" || op == "mcp.install" {
        let bytes = script_bytes(Path::new(field(v, "path", 4096)?))?;
        let hash = digest(&bytes);
        ensure!(v["sha256"] == hash, "MCP script changed; review it again");
        if op == "mcp.inspect" {
            drop(s);
            let result = exchange(&bytes, None).await?;
            let tools: Vec<_> = result["tools"]
                .as_array()
                .context("Missing MCP tools")?
                .iter()
                .map(|d| json!({"descriptor":d,"sha256":digest(d.to_string().as_bytes())}))
                .collect();
            return Ok(json!({"script_sha256":hash,"tools":tools}));
        }
        let desc = descriptor(&v["descriptor"])?;
        ensure!(
            digest(desc.to_string().as_bytes()) == field(v, "descriptor_sha256", 64)?,
            "MCP descriptor changed"
        );
        let dir = root.resolve("state/asura-mcp")?;
        if dir.exists() {
            ensure!(
                !fs::symlink_metadata(&dir)?.file_type().is_symlink(),
                "Unsafe MCP storage"
            );
        }
        fs::create_dir_all(&dir)?;
        let path = root.resolve(&format!("state/asura-mcp/{hash}.py"))?;
        if path.exists() {
            ensure!(script_bytes(&path)? == bytes, "MCP script mismatch");
        } else {
            crate::storage::atomic_write(&path, &bytes)?;
        }
        let tid = format!("mcp.{}", id());
        let revision:i64=s.conn.query_row("SELECT coalesce(max(revision),0)+1 FROM asura_custom_tools WHERE agent_id=?1 AND name=?2",
            params![agent,desc["name"].as_str()],|r|r.get(0))?;
        let data = json!({"script_sha256":hash,"descriptor":desc});
        s.conn.execute(
            "INSERT INTO asura_custom_tools VALUES (?1,?2,?3,?4,'mcp.call',?5,?6,'draft',NULL,?7)",
            params![
                tid,
                agent,
                desc["name"].as_str(),
                revision,
                desc["description"].as_str(),
                data.to_string(),
                now()
            ],
        )?;
        event(
            &s,
            None,
            Some(agent),
            "mcp.installed_draft",
            json!({"id":tid,"sha256":hash}),
        )?;
        return Ok(json!({"id":tid,"status":"draft"}));
    }
    let tid = field(v, "id", 100)?;
    let info = stored(&s, agent, tid)?;
    let data = &info["data"];
    let desc = &data["descriptor"];
    if op == "mcp.test" {
        ensure!(
            info["status"] == "draft",
            "Only draft MCP tools can be tested"
        );
        let args = &v["arguments"];
        ensure!(v.to_string().len() <= MAX_TEXT, "MCP fixture exceeds limit");
        reject_secrets(&v["arguments"].to_string())?;
        reject_secrets(&v["expected"].to_string())?;
        arguments(desc, args)?;
        let bytes = script_from_store(root, data)?;
        let name = field(desc, "name", 80)?;
        drop(s);
        let result = exchange(&bytes, Some((name, args, desc))).await?;
        ensure!(result["descriptor"] == *desc, "MCP descriptor changed");
        ensure!(
            result["result"] == v["expected"],
            "MCP fixture result mismatch"
        );
        let s = Store::open(root)?;
        let evidence = json!({"arguments":args,"result":result["result"],"descriptor_sha256":digest(desc.to_string().as_bytes())});
        ensure!(s.conn.execute("UPDATE asura_custom_tools SET status='tested',test_result=?1 WHERE id=?2 AND agent_id=?3 AND status='draft'",
            params![evidence.to_string(),tid,agent])?==1,"MCP tool changed");
        return Ok(json!({"status":"tested","evidence":evidence}));
    }
    let status = match op {
        "mcp.approve" => {
            ensure!(
                info["status"] == "tested"
                    && v["descriptor_sha256"] == digest(desc.to_string().as_bytes()),
                "Review the tested MCP descriptor"
            );
            script_from_store(root, data)?;
            "approved"
        }
        "mcp.revoke" => "revoked",
        _ => bail!("Unknown MCP operation"),
    };
    ensure!(
        s.conn.execute(
            "UPDATE asura_custom_tools SET status=?1 WHERE id=?2 AND agent_id=?3 AND status=?4",
            params![status, tid, agent, info["status"].as_str()]
        )? == 1,
        "MCP tool changed"
    );
    event(&s, None, Some(agent), op, json!({"id":tid}))?;
    Ok(json!({"status":status}))
}

pub(super) fn schema_for(desc: &Value) -> Result<Value> {
    descriptor(desc)?;
    Ok(desc["inputSchema"].clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn desc() -> Value {
        json!({"name":"sum","description":"Add values","inputSchema":{
        "type":"object","additionalProperties":false,"properties":{"n":{"type":"integer","minimum":0}},"required":["n"]}})
    }
    #[test]
    fn validates_closed_schemas_and_arguments() {
        let d = descriptor(&desc()).unwrap();
        arguments(&d, &json!({"n":2})).unwrap();
        assert!(arguments(&d, &json!({"n":-1})).is_err());
        assert!(arguments(&d, &json!({"n":2,"extra":1})).is_err());
        let mut bad = desc();
        bad["inputSchema"]["additionalProperties"] = json!(true);
        assert!(descriptor(&bad).is_err());
    }
    #[test]
    fn selected_scope_is_required_for_mcp_plans() {
        let plan: Plan = serde_json::from_value(json!({"steps":[{"key":"m","tool":"mcp.call",
            "args":{"tool_id":"mcp.test","arguments":{"n":2}},"depends_on":[]}]}))
        .unwrap();
        check_plan(&plan, &["mcp.test".into()]).unwrap();
        assert!(check_plan(&plan, &[]).is_err());
    }
    #[tokio::test]
    #[ignore = "Requires Linux bubblewrap and user namespaces"]
    async fn isolated_python_server_round_trip() {
        let script=br#"import json,sys
for line in sys.stdin:
    m=json.loads(line)
    if 'id' not in m: continue
    method=m['method']
    if method=='initialize': result={'protocolVersion':'2025-03-26'}
    elif method=='tools/list': result={'tools':[{'name':'sum','description':'Add values','inputSchema':{'type':'object','additionalProperties':False,'properties':{'n':{'type':'integer','minimum':0}},'required':['n']}}]}
    else: result={'content':[{'type':'text','text':str(m['params']['arguments']['n'])}]}
    print(json.dumps({'jsonrpc':'2.0','id':m['id'],'result':result}),flush=True)
"#;
        let result = exchange(script, Some(("sum", &json!({"n":2}), &desc())))
            .await
            .unwrap();
        assert_eq!(result["result"]["content"][0]["text"], "2");
    }
    #[tokio::test]
    async fn protocol_lists_and_calls_a_synthetic_server() {
        let (client, server) = tokio::io::duplex(8192);
        let (cr, cw) = tokio::io::split(client);
        let (sr, mut sw) = tokio::io::split(server);
        let server = tokio::spawn(async move {
            let mut reader = tokio::io::BufReader::new(sr);
            for result in [
                json!({"protocolVersion":"2025-03-26"}),
                json!({"tools":[desc()]}),
                json!({"content":[{"type":"text","text":"2"}]}),
            ] {
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).await.unwrap();
                    let msg: Value = serde_json::from_str(&line).unwrap();
                    if let Some(id) = msg.get("id") {
                        send(&mut sw, json!({"jsonrpc":"2.0","id":id,"result":result}))
                            .await
                            .unwrap();
                        break;
                    }
                }
            }
        });
        let mut reader = tokio::io::BufReader::new(cr);
        let mut writer = cw;
        let result = protocol(
            &mut reader,
            &mut writer,
            Some(("sum", &json!({"n":2}), &desc())),
        )
        .await
        .unwrap();
        assert_eq!(result["result"]["content"][0]["text"], "2");
        server.await.unwrap();
    }
}

pub(super) fn check_plan(plan: &Plan, selected: &[String]) -> Result<()> {
    for step in &plan.steps {
        if step.tool == "mcp.call" {
            let tid = field(&step.args, "tool_id", 100)?;
            ensure!(
                selected.iter().any(|id| id == tid),
                "MCP tool outside task scope"
            );
        }
    }
    Ok(())
}
