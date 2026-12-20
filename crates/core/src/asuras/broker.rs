//! Explicit model selection using host capacity and recorded structured-output probes.
use super::*;

pub(super) fn probe_key(model: &str, binary: &str, host: &str, backend: &str) -> Result<String> {
    let key = json!({"model_sha256":model,"runtime_sha256":binary,"host":host,"backend":backend,"probe":2});
    Ok(digest(&serde_json::to_vec(&key)?))
}

fn capacity(
    m: &registry::Model,
    h: &hardware::HardwareProfile,
    cfg: &crate::config::Config,
) -> Result<(u32, u64)> {
    ensure!(m.status == "installed", "Model is not installed");
    ensure!(
        h.memory.available_bytes >= 1536 * 1024 * 1024,
        "Insufficient free RAM for an Asura"
    );
    let rec = registry::recommend(std::slice::from_ref(m), h).remove(0);
    ensure!(rec.compatible, "{}", rec.reason);
    let context = crate::runtime::context_budget(
        cfg.inference.default_context_tokens,
        m.metadata.context_tokens,
        m.metadata.block_count,
        rec.estimated_bytes,
        h.memory.available_bytes,
    )?;
    Ok((context, rec.estimated_bytes))
}

pub(super) fn resolve(root: &PortableRoot, p: &Profile, rt: &Runtime) -> Result<Value> {
    let s = Store::open(root)?;
    let h = hardware::scan(root);
    let cfg = crate::config::Config::load(&root.path)?;
    if p.model_mode != "auto" {
        let id = if p.model_mode == "pinned" {
            p.variant_id.clone()
        } else {
            registry::active(root)?
        }
        .context("Install and activate a local model first")?;
        let m = registry::get(&s, &id)?;
        let (context, estimated) = capacity(&m, &h, &cfg)?;
        return Ok(
            json!({"model":id,"mode":p.model_mode,"context_tokens":context,
            "estimated_ram_bytes":estimated,"reason":"Explicit model preference"}),
        );
    }
    let binary = rt
        .binary_checksum()
        .context("Install the local runtime before using automatic selection")?;
    let backend = std::env::var("VIJAYA_BACKEND").unwrap_or_else(|_| "auto".into());
    ensure!(
        ["auto", "cpu", "cuda", "vulkan"].contains(&backend.as_str()),
        "Invalid backend"
    );
    let loaded = rt.loaded_model();
    select_auto(root, &s, &h, &cfg, &binary, &backend, loaded.as_deref())
}

fn select_auto(
    root: &PortableRoot,
    s: &Store,
    h: &hardware::HardwareProfile,
    cfg: &crate::config::Config,
    binary: &str,
    backend: &str,
    loaded: Option<&str>,
) -> Result<Value> {
    let models = registry::list(s)?;
    let ranked = registry::recommend_for(root, &models, h, s, registry::Task::General)?;
    let mut candidates = Vec::new();
    for rec in ranked {
        let m = models
            .iter()
            .find(|m| m.id == rec.id)
            .context("Model missing")?;
        let fit = capacity(m, h, cfg);
        let key = probe_key(&m.sha256, binary, &h.fingerprint, backend)?;
        let passed: Option<bool> = s
            .conn
            .query_row(
                "SELECT passed FROM asura_model_evaluations WHERE fingerprint=?1",
                [&key],
                |r| r.get(0),
            )
            .optional()?;
        let reason = if let Err(e) = &fit {
            e.to_string()
        } else if passed != Some(true) {
            if passed == Some(false) {
                "Structured-output probe failed".into()
            } else {
                "Structured-output probe not recorded".into()
            }
        } else {
            "Capacity and structured-output probe passed".into()
        };
        candidates.push((
            m,
            fit,
            passed,
            rec.score,
            loaded == Some(m.id.as_str()),
            reason,
        ));
    }
    candidates.sort_by(|a, b| b.4.cmp(&a.4).then_with(|| b.3.total_cmp(&a.3)));
    let mut details = Vec::new();
    let mut chosen = None;
    for (m, fit, passed, score, is_loaded, reason) in candidates {
        let eligible = fit.is_ok() && passed == Some(true);
        details.push(json!({"model":m.id,"eligible":eligible,"loaded":is_loaded,"score":score,"reason":reason}));
        if chosen.is_none() && eligible {
            if registry::verify(root, m).unwrap_or(false) {
                let (context, estimated) = fit?;
                chosen = Some(json!({"model":m.id,"mode":"auto","context_tokens":context,
                    "estimated_ram_bytes":estimated,"reason":if is_loaded {"Prefer loaded eligible model"} else {"Highest-ranked eligible model"}}));
            } else if let Some(last) = details.last_mut() {
                last["eligible"] = json!(false);
                last["reason"] = json!("Model integrity check failed");
            }
        }
    }
    let mut result=chosen.context("No eligible model. Pin an installed model and run an Asuras task to record its structured-output probe")?;
    result["candidates"] = json!(details);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gguf(path: &Path, marker: u8) {
        let mut b = b"GGUF".to_vec();
        b.extend(3u32.to_le_bytes());
        b.extend(1u64.to_le_bytes());
        b.extend(2u64.to_le_bytes());
        for (key, val) in [
            ("general.architecture", "llama"),
            ("general.name", "Test model"),
        ] {
            b.extend((key.len() as u64).to_le_bytes());
            b.extend(key.as_bytes());
            b.extend(8u32.to_le_bytes());
            b.extend((val.len() as u64).to_le_bytes());
            b.extend(val.as_bytes());
        }
        b.extend([marker; 64]);
        fs::write(path, b).unwrap();
    }

    #[test]
    fn automatic_selection_requires_matching_probe_and_integrity() {
        let temp = tempfile::tempdir().unwrap();
        let root = PortableRoot::open(temp.path().join("drive")).unwrap();
        let s = Store::open(&root).unwrap();
        let mut host = hardware::scan(&root);
        host.memory.available_bytes = 16 * 1024 * 1024 * 1024;
        host.fingerprint = "fixture-host".into();
        let cfg = crate::config::Config::default();
        let path = temp.path().join("a.gguf");
        gguf(&path, 1);
        let a = registry::import(&root, &path, None).unwrap();
        gguf(&path, 2);
        let b = registry::import(&root, &path, None).unwrap();
        assert!(select_auto(&root, &s, &host, &cfg, "binary", "cpu", None).is_err());
        for m in [&a, &b] {
            let key = probe_key(&m.sha256, "binary", &host.fingerprint, "cpu").unwrap();
            s.conn
                .execute(
                    "INSERT INTO asura_model_evaluations VALUES (?1,?2,?3,1,?4)",
                    params![key, m.id, host.fingerprint, now()],
                )
                .unwrap();
        }
        let chosen = select_auto(&root, &s, &host, &cfg, "binary", "cpu", Some(&b.id)).unwrap();
        assert_eq!(chosen["model"], b.id);
        assert!(select_auto(&root, &s, &host, &cfg, "different-binary", "cpu", None).is_err());
        assert!(select_auto(&root, &s, &host, &cfg, "binary", "cuda", None).is_err());
        fs::write(root.resolve(&b.path).unwrap(), b"corrupt").unwrap();
        assert_eq!(
            select_auto(&root, &s, &host, &cfg, "binary", "cpu", Some(&b.id)).unwrap()["model"],
            a.id
        );
        host.memory.available_bytes = 1;
        assert!(select_auto(&root, &s, &host, &cfg, "binary", "cpu", None).is_err());
    }
}
