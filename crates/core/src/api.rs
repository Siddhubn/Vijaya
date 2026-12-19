use crate::{
    config::Config,
    hardware, rag, registry,
    runtime::{error_response, Runtime},
    storage::PortableRoot,
    store::Store,
};
use anyhow::Result;
use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, Request, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

#[derive(Clone)]
pub struct App {
    pub root: PortableRoot,
    pub runtime: Arc<Runtime>,
    pub token: String,
}
impl App {
    pub fn new(root: PortableRoot) -> Self {
        let runtime = Arc::new(Runtime::new(root.clone()));
        Self {
            root,
            runtime,
            token: uuid::Uuid::new_v4().to_string(),
        }
    }
}
type ApiResult = std::result::Result<Json<Value>, (StatusCode, Json<Value>)>;
fn fail(e: anyhow::Error) -> (StatusCode, Json<Value>) {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({"error":{"message":e.to_string()}})),
    )
}
async fn auth(State(app): State<App>, req: Request<Body>, next: Next) -> Response {
    let headers = req.headers();
    // Reject browser cross-origin requests even when the local port is discoverable.
    let origin = headers.get("origin").and_then(|v| v.to_str().ok());
    if origin.is_some_and(|o| {
        !o.starts_with("tauri://localhost")
            && !o.starts_with("http://tauri.localhost")
            && !o.starts_with("http://localhost:")
            && !o.starts_with("http://127.0.0.1:")
    }) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let public = req.uri().path() == "/health";
    let bearer = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !public && bearer != format!("Bearer {}", app.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    next.run(req).await
}
pub fn router(app: App) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/v1/hardware", get(hw))
        .route("/v1/models", get(models))
        .route("/v1/models/{id}", get(model))
        .route("/v1/models/{id}/activate", post(activate))
        .route("/v1/recommendations", post(recommend))
        .route("/v1/chat/completions", post(chat))
        .route(
            "/v1/conversations",
            get(conversations).post(create_conversation),
        )
        .route(
            "/v1/conversations/{id}",
            get(conversation).delete(delete_conversation),
        )
        .route("/v1/doctor", get(doctor))
        .route("/v1/runtime", get(runtime_status).delete(stop))
        .route("/v1/knowledge/search", post(search))
        .layer(DefaultBodyLimit::max(8 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(app.clone(), auth))
        .with_state(app)
}
async fn health() -> Json<Value> {
    Json(json!({"status":"ok","version":env!("CARGO_PKG_VERSION"),"product":"Vijaya"}))
}
async fn hw(State(a): State<App>) -> ApiResult {
    Ok(Json(json!(hardware::scan(&a.root))))
}
async fn models(State(a): State<App>) -> ApiResult {
    Ok(Json(
        json!({"object":"list","data":registry::list(&Store::open(&a.root).map_err(fail)?).map_err(fail)?}),
    ))
}
async fn model(State(a): State<App>, Path(id): Path<String>) -> ApiResult {
    Ok(Json(json!(registry::get(
        &Store::open(&a.root).map_err(fail)?,
        &id
    )
    .map_err(fail)?)))
}
async fn activate(State(a): State<App>, Path(id): Path<String>) -> ApiResult {
    registry::activate(&a.root, &id, true).map_err(fail)?;
    Ok(Json(json!({"active":id})))
}
async fn recommend(State(a): State<App>, Json(_): Json<Value>) -> ApiResult {
    let s = Store::open(&a.root).map_err(fail)?;
    Ok(Json(json!(registry::recommend(
        &registry::list(&s).map_err(fail)?,
        &hardware::scan(&a.root)
    ))))
}
#[derive(Deserialize)]
struct Chat {
    model: String,
    messages: Vec<Value>,
    #[serde(default)]
    stream: bool,
    temperature: Option<f32>,
    top_p: Option<f32>,
    max_tokens: Option<u32>,
    stop: Option<Value>,
}
pub fn valid_message(message: &Value, model: &str, root: &PortableRoot) -> bool {
    let role = message["role"].as_str().unwrap_or("");
    if !["system", "user", "assistant"].contains(&role) {
        return false;
    }
    if message["content"].is_string() {
        return true;
    }
    if role != "user"
        || !crate::vision::projector(root, model)
            .ok()
            .flatten()
            .is_some()
    {
        return false;
    }
    let Some(parts) = message["content"].as_array() else {
        return false;
    };
    if parts.is_empty() || parts.len() > 8 {
        return false;
    }
    parts.iter().all(|part| match part["type"].as_str() {
        Some("text") => part["text"].is_string(),
        Some("image_url") => {
            use base64::Engine;
            let url = part["image_url"]["url"].as_str().unwrap_or("");
            let (prefix, encoded) = url.split_once(",").unwrap_or(("", ""));
            if encoded.len() > 6_000_000 {
                return false;
            }
            let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(encoded) else {
                return false;
            };
            let dimensions = if prefix == "data:image/png;base64" {
                if bytes.len() < 24
                    || !bytes.starts_with(b"\x89PNG\r\n\x1a\n")
                    || &bytes[12..16] != b"IHDR"
                {
                    return false;
                }
                Some((
                    u32::from_be_bytes(bytes[16..20].try_into().unwrap()),
                    u32::from_be_bytes(bytes[20..24].try_into().unwrap()),
                ))
            } else if prefix == "data:image/jpeg;base64" {
                jpeg_dimensions(&bytes)
            } else {
                None
            };
            dimensions.is_some_and(|(w, h)| {
                w > 0
                    && h > 0
                    && w <= 8192
                    && h <= 8192
                    && u64::from(w) * u64::from(h) <= 32_000_000
            })
        }
        _ => false,
    })
}
fn jpeg_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if !bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut i = 2;
    while i + 3 < bytes.len() {
        if bytes[i] != 0xff {
            return None;
        }
        while i < bytes.len() && bytes[i] == 0xff {
            i += 1;
        }
        let marker = *bytes.get(i)?;
        i += 1;
        if marker == 0xda || marker == 0xd9 {
            return None;
        }
        if marker == 0x01 || (0xd0..=0xd7).contains(&marker) {
            continue;
        }
        let size = u16::from_be_bytes(bytes.get(i..i + 2)?.try_into().ok()?) as usize;
        if size < 2 || i + size > bytes.len() {
            return None;
        }
        if matches!(marker, 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf) && size >= 7 {
            let h = u16::from_be_bytes(bytes[i + 3..i + 5].try_into().ok()?) as u32;
            let w = u16::from_be_bytes(bytes[i + 5..i + 7].try_into().ok()?) as u32;
            return Some((w, h));
        }
        i += size;
    }
    None
}
async fn chat(State(a): State<App>, Json(c): Json<Chat>) -> Response {
    if c.messages.is_empty()
        || c.messages.len() > 256
        || c.messages
            .iter()
            .any(|m| !valid_message(m, &c.model, &a.root))
        || c.temperature.is_some_and(|v| !(0.0..=2.0).contains(&v))
        || c.top_p.is_some_and(|v| !(0.0..=1.0).contains(&v))
        || c.max_tokens.is_some_and(|v| v == 0 || v > 32768)
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let payload = json!({"messages":c.messages,"stream":c.stream,"temperature":c.temperature.unwrap_or(0.7),"top_p":c.top_p.unwrap_or(0.9),"max_tokens":c.max_tokens.unwrap_or(1024),"stop":c.stop});
    match a
        .runtime
        .proxy(&c.model, "/v1/chat/completions", payload)
        .await
    {
        Ok(r) => r,
        Err(e) => error_response(e),
    }
}
async fn conversations(State(a): State<App>) -> ApiResult {
    Ok(Json(json!(Store::open(&a.root)
        .map_err(fail)?
        .conversations()
        .map_err(fail)?)))
}
#[derive(Deserialize)]
struct NewConversation {
    title: String,
    model_variant_id: Option<String>,
}
async fn create_conversation(State(a): State<App>, Json(c): Json<NewConversation>) -> ApiResult {
    Ok(Json(json!(Store::open(&a.root)
        .map_err(fail)?
        .create_conversation(&c.title, c.model_variant_id.as_deref())
        .map_err(fail)?)))
}
async fn conversation(State(a): State<App>, Path(id): Path<String>) -> ApiResult {
    let (c, m) = Store::open(&a.root)
        .map_err(fail)?
        .conversation(&id)
        .map_err(fail)?;
    Ok(Json(json!({"conversation":c,"messages":m})))
}
async fn delete_conversation(
    State(a): State<App>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> ApiResult {
    let confirmed = headers.get("x-confirm-delete").is_some_and(|v| v == "true");
    Store::open(&a.root)
        .map_err(fail)?
        .delete_conversation(&id, confirmed)
        .map_err(fail)?;
    Ok(Json(json!({"deleted":id})))
}
async fn doctor(State(a): State<App>) -> ApiResult {
    let s = Store::open(&a.root).map_err(fail)?;
    let integrity = s.checkpoint().is_ok();
    Ok(Json(
        json!({"database_ok":integrity,"storage":a.root.info(),"models":registry::list(&s).map_err(fail)?.len(),"runtime":a.runtime.status().await}),
    ))
}
async fn runtime_status(State(a): State<App>) -> Json<Value> {
    Json(a.runtime.status().await)
}
async fn stop(State(a): State<App>) -> ApiResult {
    a.runtime.stop().await.map_err(fail)?;
    Ok(Json(json!({"state":"unloaded"})))
}
#[derive(Deserialize)]
struct Search {
    query: String,
    k: Option<usize>,
}
async fn search(State(a): State<App>, Json(q): Json<Search>) -> ApiResult {
    Ok(Json(json!(rag::retrieve_local(
        &a.root,
        &q.query,
        q.k.unwrap_or(8)
    )
    .await
    .map_err(fail)?)))
}
pub async fn serve(root: PortableRoot, port: Option<u16>) -> Result<()> {
    let cfg = Config::load(&root.path)?;
    anyhow::ensure!(cfg.api.enabled, "API disabled");
    let app = App::new(root.clone());
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(root.path.join("state/daemon.lock"))?;
    lock.try_lock()
        .map_err(|_| anyhow::anyhow!("Another daemon is running"))?;
    let token_path = root.path.join("state/api-token");
    crate::storage::atomic_write(&token_path, app.token.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&token_path, std::fs::Permissions::from_mode(0o600))?;
    }
    let listener =
        tokio::net::TcpListener::bind(("127.0.0.1", port.unwrap_or(cfg.api.port))).await?;
    let runtime = app.runtime.clone();
    tracing::info!("Local API listening on {}", listener.local_addr()?);
    let result = axum::serve(listener, router(app))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await;
    runtime.stop().await?;
    let _ = std::fs::remove_file(token_path);
    drop(lock);
    result?;
    Ok(())
}

pub async fn response_bytes(r: axum::http::Response<Body>) -> Result<Value> {
    let bytes = axum::body::to_bytes(r.into_body(), 16 * 1024 * 1024).await?;
    Ok(serde_json::from_slice(&bytes)?)
}
