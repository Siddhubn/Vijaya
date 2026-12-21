use crate::{config::Config, registry, storage::PortableRoot, store::Store};
use anyhow::{Context, Result};
use axum::{
    body::Body,
    http::{Request, Response, StatusCode},
    response::IntoResponse,
};
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper_util::{
    client::legacy::{connect::HttpConnector, Client},
    rt::TokioExecutor,
};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, process::Stdio, time::Duration};
use tokio::{
    net::TcpListener,
    process::{Child, Command},
    sync::Mutex,
};
use uuid::Uuid;
mod queue;

#[derive(Default, Clone, Copy, Serialize)]
pub(crate) struct InferenceMetrics {
    pub queue_wait_ms: Option<u64>,
    pub first_token_ms: Option<u64>,
    pub stream_chunks: u64,
}
tokio::task_local! {
    static INFERENCE_METRICS: std::cell::RefCell<InferenceMetrics>;
}
pub(crate) async fn measure_inference<F: std::future::Future>(
    future: F,
) -> (F::Output, InferenceMetrics) {
    INFERENCE_METRICS
        .scope(Default::default(), async {
            let result = future.await;
            let metrics = INFERENCE_METRICS.with(|m| *m.borrow());
            (result, metrics)
        })
        .await
}
pub(crate) fn record_stream(queue_wait_ms: Option<u64>, first_token_ms: Option<u64>, chunk: bool) {
    let _ = INFERENCE_METRICS.try_with(|m| {
        let mut m = m.borrow_mut();
        if queue_wait_ms.is_some() {
            m.queue_wait_ms = queue_wait_ms;
        }
        if m.first_token_ms.is_none() {
            m.first_token_ms = first_token_ms;
        }
        if chunk {
            m.stream_chunks = m.stream_chunks.saturating_add(1);
        }
    });
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeConfig {
    pub backend: String,
    pub threads: usize,
    pub gpu_layers: u32,
    pub context_tokens: u32,
    pub batch_size: u32,
}
struct Process {
    child: Child,
    model: String,
    port: u16,
    token: String,
    config: RuntimeConfig,
    _ownership: Option<std::fs::File>,
}
pub struct Runtime {
    pub root: PortableRoot,
    embedding: bool,
    process: Mutex<Option<Process>>,
    generation: std::sync::Arc<queue::Queue>,
    client: Client<HttpConnector, Full<Bytes>>,
}
impl Runtime {
    pub fn new(root: PortableRoot) -> Self {
        Self {
            root,
            embedding: false,
            process: Mutex::new(None),
            generation: std::sync::Arc::new(queue::Queue::default()),
            client: Client::builder(TokioExecutor::new()).build_http(),
        }
    }
    pub fn embedding(root: PortableRoot) -> Self {
        Self {
            embedding: true,
            ..Self::new(root)
        }
    }
    fn binary(&self) -> Result<PathBuf> {
        if let Some(p) = std::env::var_os("VIJAYA_LLAMA_SERVER") {
            let p = PathBuf::from(p);
            anyhow::ensure!(p.is_file(), "Runtime binary not found");
            return Ok(p);
        }
        let platform = match std::env::consts::OS {
            "windows" => "windows-x64",
            "linux" => "linux-x64",
            _ => anyhow::bail!("Unsupported runtime platform"),
        };
        let name = if cfg!(windows) {
            "llama-server.exe"
        } else {
            "llama-server"
        };
        let p = self.root.path.join("runtime").join(platform).join(name);
        anyhow::ensure!(
            p.is_file(),
            "Install a compatible llama-server at {}",
            p.display()
        );
        Ok(p)
    }
    pub async fn stop(&self) -> Result<()> {
        let mut guard = self.process.lock().await;
        if let Some(mut p) = guard.take() {
            let _ = p.child.kill().await;
        }
        Ok(())
    }
    pub async fn process_id(&self) -> Option<u32> {
        self.process
            .lock()
            .await
            .as_ref()
            .and_then(|p| p.child.id())
    }
    pub async fn status(&self) -> serde_json::Value {
        let mut g = self.process.lock().await;
        if let Some(p) = g.as_mut() {
            if p.child.try_wait().ok().flatten().is_none() {
                return serde_json::json!({"state":"ready","model":p.model,"config":p.config});
            }
        }
        *g = None;
        serde_json::json!({"state":"unloaded"})
    }
    pub(crate) fn loaded_model(&self) -> Option<String> {
        self.process
            .try_lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(|p| p.model.clone()))
    }
    pub fn binary_checksum(&self) -> Result<String> {
        crate::registry::checksum(&self.binary()?)
    }
    pub async fn warm(&self, model_id: &str) -> Result<()> {
        let _lease = self.generation.acquire(queue::Priority::Interactive).await;
        self.ensure(model_id).await?;
        Ok(())
    }
    async fn ensure(&self, model_id: &str) -> Result<(u16, String)> {
        let mut g = self.process.lock().await;
        if let Some(p) = g.as_mut() {
            if p.model == model_id && p.child.try_wait()?.is_none() {
                return Ok((p.port, p.token.clone()));
            }
        }
        let store = Store::open(&self.root)?;
        let m = registry::get(&store, model_id)?;
        anyhow::ensure!(registry::verify(&self.root, &m)?, "Model checksum mismatch");
        let binary = self.binary()?;
        let h = crate::hardware::scan(&self.root);
        let rec = registry::recommend(&[m.clone()], &h).remove(0);
        anyhow::ensure!(rec.compatible, "{}", rec.reason);
        let cfg = Config::load(&self.root.path)?;
        let context = context_budget(
            cfg.inference.default_context_tokens,
            m.metadata.context_tokens,
            m.metadata.block_count,
            rec.estimated_bytes,
            h.memory.available_bytes,
        )?;
        let requested = std::env::var("VIJAYA_BACKEND").unwrap_or_else(|_| "auto".into());
        anyhow::ensure!(
            ["auto", "cpu", "cuda", "vulkan"].contains(&requested.as_str()),
            "Invalid backend"
        );
        // Probe the installed runtime so GPU hardware alone never implies backend support.
        let detected = if requested == "auto" {
            let mut probe = Command::new(&binary);
            probe.arg("--list-devices").kill_on_drop(true);
            #[cfg(target_os = "linux")]
            if let Some(dir) = binary.parent() {
                let mut paths = vec![dir.to_path_buf()];
                if let Some(old) = std::env::var_os("LD_LIBRARY_PATH") {
                    paths.extend(std::env::split_paths(&old));
                }
                probe.env("LD_LIBRARY_PATH", std::env::join_paths(paths)?);
            }
            let output = tokio::time::timeout(Duration::from_secs(10), probe.output())
                .await
                .ok()
                .and_then(|r| r.ok());
            let text = output
                .map(|o| {
                    format!(
                        "{}{}",
                        String::from_utf8_lossy(&o.stdout),
                        String::from_utf8_lossy(&o.stderr)
                    )
                    .to_lowercase()
                })
                .unwrap_or_default();
            if text.contains("cuda0:") {
                "cuda"
            } else if text.contains("vulkan0:") {
                "vulkan"
            } else {
                "cpu"
            }
        } else {
            requested.as_str()
        };
        if detected == "cuda" {
            anyhow::ensure!(
                h.gpus
                    .iter()
                    .any(|g| g.backends.iter().any(|b| b == "cuda")),
                "CUDA unavailable"
            );
        }
        let mut backend = detected.to_owned();
        let layers = m.metadata.block_count.unwrap_or(32).clamp(1, 1024) as u32;
        let vram = h
            .gpus
            .iter()
            .filter_map(|g| g.vram_bytes)
            .max()
            .unwrap_or(0);
        let gpu_layers = if backend == "cpu" {
            0
        } else if vram == 0 {
            layers
        } else {
            let usable = vram.saturating_sub(1024 * 1024 * 1024);
            ((usable as f64 / (m.size_bytes as f64 * 1.2) * layers as f64) as u32).min(layers)
        };
        let mut config = RuntimeConfig {
            backend: backend.clone(),
            threads: h.cpu.threads.saturating_sub(1).max(1),
            gpu_layers,
            context_tokens: context,
            batch_size: 256,
        };
        if let Some(mut old) = g.take() {
            let _ = old.child.kill().await;
        }
        // A loaded generation model is owned by one Vijaya process per drive.
        // Embeddings have a separate, short-lived V1 runtime.
        let ownership = if self.embedding {
            None
        } else {
            let file = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(self.root.path.join("state/inference.lock"))?;
            file.try_lock().map_err(|_| anyhow::anyhow!("Another Vijaya process owns the local model. Stop its runtime or close it, then retry."))?;
            Some(file)
        };
        loop {
            let listener = TcpListener::bind("127.0.0.1:0").await?;
            let port = listener.local_addr()?.port();
            drop(listener);
            let token = Uuid::new_v4().to_string();
            let mut command = Command::new(&binary);
            command
                .arg("--model")
                .arg(self.root.resolve(&m.path)?)
                .args([
                    "--host",
                    "127.0.0.1",
                    "--port",
                    &port.to_string(),
                    "--api-key",
                    &token,
                    "--ctx-size",
                    &context.to_string(),
                    "--threads",
                    &config.threads.to_string(),
                    "--n-gpu-layers",
                    &config.gpu_layers.to_string(),
                    "--batch-size",
                    &config.batch_size.to_string(),
                ]);
            #[cfg(target_os = "linux")]
            if let Some(dir) = binary.parent() {
                let mut paths = vec![dir.to_path_buf()];
                if let Some(existing) = std::env::var_os("LD_LIBRARY_PATH") {
                    paths.extend(std::env::split_paths(&existing));
                }
                command.env("LD_LIBRARY_PATH", std::env::join_paths(paths)?);
            }
            if self.embedding {
                command.args(["--embedding", "--pooling", "mean"]);
            }
            if !self.embedding {
                if let Some(projector) = crate::vision::projector(&self.root, model_id)? {
                    command.arg("--mmproj").arg(projector);
                }
            }
            let mut child = command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .spawn()
                .context("Cannot start llama-server")?;
            for _ in 0..600 {
                if let Some(status) = child.try_wait()? {
                    if backend != "cpu" {
                        tracing::warn!("GPU runtime exited ({status}); retrying on CPU");
                        break;
                    }
                    anyhow::bail!("llama-server exited: {status}")
                }
                let req = Request::builder()
                    .uri(format!("http://127.0.0.1:{port}/health"))
                    .header("Authorization", format!("Bearer {token}"))
                    .body(Full::new(Bytes::new()))?;
                if let Ok(Ok(r)) =
                    tokio::time::timeout(Duration::from_secs(2), self.client.request(req)).await
                {
                    if r.status().is_success() {
                        *g = Some(Process {
                            child,
                            model: model_id.into(),
                            port,
                            token: token.clone(),
                            config,
                            _ownership: ownership,
                        });
                        return Ok((port, token));
                    }
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            let _ = child.kill().await;
            if backend != "cpu" {
                backend = "cpu".into();
                config.backend = backend.clone();
                config.gpu_layers = 0;
                continue;
            }
            anyhow::bail!("Runtime startup timed out")
        }
    }
    pub async fn proxy(
        &self,
        model: &str,
        path: &str,
        payload: serde_json::Value,
    ) -> Result<Response<Body>> {
        self.proxy_with_priority(model, path, payload, queue::Priority::Interactive)
            .await
    }
    pub(crate) async fn proxy_background(
        &self,
        model: &str,
        path: &str,
        payload: serde_json::Value,
    ) -> Result<Response<Body>> {
        self.proxy_with_priority(model, path, payload, queue::Priority::Background)
            .await
    }
    async fn proxy_with_priority(
        &self,
        model: &str,
        path: &str,
        mut payload: serde_json::Value,
        priority: queue::Priority,
    ) -> Result<Response<Body>> {
        let lease = self.generation.acquire(priority).await;
        let (port, token) = self.ensure(model).await?;
        // llama-server uses its loaded model regardless of the public registry identifier.
        payload
            .as_object_mut()
            .context("Expected JSON object")?
            .remove("model");
        let req = Request::builder()
            .method("POST")
            .uri(format!("http://127.0.0.1:{port}{path}"))
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {token}"))
            .body(Full::new(Bytes::from(serde_json::to_vec(&payload)?)))?;
        let r = self
            .client
            .request(req)
            .await
            .context("Runtime request failed")?;
        let status = r.status();
        let content_type = r.headers().get("content-type").cloned();
        let mut out = Response::builder()
            .status(status)
            .header("x-vijaya-queue-wait-ms", lease.wait_ms.to_string());
        if let Some(ct) = content_type {
            out = out.header("content-type", ct);
        }
        use futures_util::StreamExt;
        let stream = r.into_body().into_data_stream();
        let guarded =
            futures_util::stream::unfold((stream, lease), |(mut stream, lease)| async move {
                stream.next().await.map(|item| (item, (stream, lease)))
            });
        Ok(out.body(Body::from_stream(guarded))?)
    }
}
pub fn error_response(e: anyhow::Error) -> axum::response::Response {
    (
        StatusCode::BAD_REQUEST,
        axum::Json(serde_json::json!({"error":{"message":e.to_string(),"type":"vijaya_error"}})),
    )
        .into_response()
}

/// Consume llama-server's SSE stream without assuming chunk boundaries match events.
pub async fn collect_stream(
    response: Response<Body>,
    mut on_token: impl FnMut(&str),
) -> Result<String> {
    use futures_util::StreamExt;
    anyhow::ensure!(response.status().is_success(), "Inference failed");
    let mut stream = response.into_body().into_data_stream();
    let mut pending = Vec::<u8>::new();
    let mut output = String::new();
    while let Some(chunk) = stream.next().await {
        pending.extend_from_slice(&chunk?);
        anyhow::ensure!(pending.len() <= 8 * 1024 * 1024, "Runtime event too large");
        while let Some(end) = pending.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = pending.drain(..=end).collect();
            let line = std::str::from_utf8(&line)?.trim();
            if let Some(data) = line.strip_prefix("data:") {
                let data = data.trim();
                if data == "[DONE]" {
                    return Ok(output);
                }
                let event: serde_json::Value = serde_json::from_str(data)?;
                if let Some(token) = event["choices"][0]["delta"]["content"].as_str() {
                    output.push_str(token);
                    on_token(token);
                }
            }
        }
    }
    Ok(output)
}

// Conservative RAM-only estimate. GPU offload may improve capacity, but is not
// counted as guaranteed free system memory.
pub(crate) fn context_budget(
    requested: u32,
    model_limit: Option<u64>,
    layers: Option<u64>,
    resident: u64,
    available: u64,
) -> Result<u32> {
    const GIB: u64 = 1024 * 1024 * 1024;
    let reserve = (2 * GIB).min(available / 3);
    let kv_budget = available.saturating_sub(reserve).saturating_sub(resident);
    let per_token = layers.unwrap_or(48).clamp(1, 256).saturating_mul(16 * 1024);
    let capacity = (kv_budget / per_token).min(u32::MAX as u64) as u32;
    anyhow::ensure!(
        capacity >= 128,
        "Insufficient memory for a local model context"
    );
    Ok(requested
        .min(model_limit.unwrap_or(8192).min(u32::MAX as u64) as u32)
        .min(if available < 12 * GIB { 2048 } else { 8192 })
        .min(capacity)
        .max(128))
}

#[cfg(test)]
mod budget_tests {
    use super::*;
    #[test]
    fn context_respects_memory_and_model_limits() {
        let gib = 1024 * 1024 * 1024;
        assert!(context_budget(8192, None, Some(32), 4 * gib, 4 * gib).is_err());
        assert_eq!(
            context_budget(8192, Some(512), Some(32), 2 * gib, 8 * gib).unwrap(),
            512
        );
        assert_eq!(
            context_budget(8192, None, Some(32), 2 * gib, 8 * gib).unwrap(),
            2048
        );
    }
}
