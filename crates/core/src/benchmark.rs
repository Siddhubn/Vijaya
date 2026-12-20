//! Best-effort process memory sampling during local generation.
use serde::Serialize;
use std::process::Command;
use tokio::sync::oneshot;

#[derive(Default, Debug, Serialize)]
pub struct Peaks {
    pub peak_ram_bytes: Option<u64>,
    pub peak_vram_bytes: Option<u64>,
}
fn sample(pid: u32) -> Peaks {
    #[cfg(target_os = "linux")]
    let ram = std::fs::read_to_string(format!("/proc/{pid}/status"))
        .ok()
        .and_then(|s| {
            s.lines().find_map(|l| {
                l.strip_prefix("VmHWM:")
                    .and_then(|v| v.split_whitespace().next()?.parse::<u64>().ok())
                    .map(|n| n * 1024)
            })
        });
    #[cfg(windows)]
    let ram = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!("(Get-Process -Id {pid} -ErrorAction SilentlyContinue).PeakWorkingSet64"),
        ])
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse::<u64>()
                .ok()
        });
    #[cfg(not(any(target_os = "linux", windows)))]
    let ram: Option<u64> = None;
    let gpu = Command::new("nvidia-smi")
        .args([
            "--query-compute-apps=pid,used_gpu_memory",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| {
            let total: u64 = String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter_map(|l| {
                    let (p, mem) = l.split_once(',')?;
                    (p.trim().parse::<u32>().ok()? == pid)
                        .then(|| mem.trim().parse::<u64>().ok())
                        .flatten()
                })
                .sum();
            (total > 0).then_some(total * 1024 * 1024)
        });
    Peaks {
        peak_ram_bytes: ram,
        peak_vram_bytes: gpu,
    }
}
pub fn start(pid: u32) -> (oneshot::Sender<()>, tokio::task::JoinHandle<Peaks>) {
    let (tx, mut rx) = oneshot::channel();
    let task = tokio::spawn(async move {
        let mut peaks = Peaks::default();
        loop {
            if let Ok(s) = tokio::task::spawn_blocking(move || sample(pid)).await {
                peaks.peak_ram_bytes = peaks.peak_ram_bytes.max(s.peak_ram_bytes);
                peaks.peak_vram_bytes = peaks.peak_vram_bytes.max(s.peak_vram_bytes);
            }
            tokio::select! {
                _ = &mut rx => break,
                _ = tokio::time::sleep(std::time::Duration::from_millis(500)) => {}
            }
        }
        peaks
    });
    (tx, task)
}

pub async fn run(root: &crate::PortableRoot, id: &str) -> anyhow::Result<serde_json::Value> {
    let rt = crate::Runtime::new(root.clone());
    let result = run_with(root, id, &rt).await;
    let _ = rt.stop().await;
    result
}
pub async fn run_with(
    root: &crate::PortableRoot,
    id: &str,
    rt: &crate::Runtime,
) -> anyhow::Result<serde_json::Value> {
    use serde_json::json;
    use std::time::Instant;
    let start = Instant::now();
    rt.warm(id).await?;
    let load = start.elapsed().as_secs_f64();
    let (stop, monitor) = self::start(
        rt.process_id()
            .await
            .ok_or_else(|| anyhow::anyhow!("Runtime not running"))?,
    );
    let start = Instant::now();
    let response = rt.proxy(id, "/v1/chat/completions", json!({"messages":[{"role":"user","content":"Count from one to ten."}],"max_tokens":64,"stream":true})).await?;
    let mut first = None;
    let output = crate::runtime::collect_stream(response, |_| {
        if first.is_none() {
            first = Some(start.elapsed().as_secs_f64());
        }
    })
    .await?;
    let duration = start.elapsed().as_secs_f64();
    let _ = stop.send(());
    let peaks = monitor.await?;
    let body =
        crate::api::response_bytes(rt.proxy(id, "/tokenize", json!({"content":output})).await?)
            .await?;
    let tokens = body["tokens"].as_array().map(Vec::len);
    let rate = tokens
        .and_then(|n| first.and_then(|f| (duration > f).then_some(n as f64 / (duration - f))));
    let result = json!({"load_seconds":load,"first_token_seconds":first,"generation_seconds":duration,
        "output_tokens":tokens,"tokens_per_second":rate,"peak_ram_bytes":peaks.peak_ram_bytes,
        "peak_vram_bytes":peaks.peak_vram_bytes});
    let config = rt.status().await;
    let h = crate::hardware::scan(root);
    let store = crate::Store::open(root)?;
    store.save_host(&h)?;
    store.conn.execute(
        "INSERT INTO benchmarks VALUES (?1,?2,?3,?4,?5,?6)",
        rusqlite::params![
            crate::store::id(),
            h.fingerprint,
            id,
            config.to_string(),
            result.to_string(),
            crate::store::now()
        ],
    )?;
    Ok(result)
}
