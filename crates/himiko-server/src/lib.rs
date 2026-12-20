//! API local de HIMIKO AI HUB: expone los crates de Rust a la interfaz (HTTP en 127.0.0.1).
use ai_providers::{ChatMessage, Protocol, ProviderSpec};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use database::Database;
use himiko_core::HimikoError;
use net::CancellationToken;
use security::{EncryptedFileStore, SecretStore};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

mod projects;
mod remote;

pub struct AppState {
    pub db: Mutex<Database>,
    pub secrets: Arc<dyn SecretStore>,
    pub http: reqwest::Client,
    pub data_dir: std::path::PathBuf,
    pub chats: Mutex<HashMap<String, CancellationToken>>,
}
pub type St = Arc<AppState>;

impl AppState {
    pub fn open(dir: &std::path::Path) -> himiko_core::Result<St> {
        std::fs::create_dir_all(dir.join("projects"))
            .map_err(|e| HimikoError::Security(e.to_string()))?;
        let key = security::load_or_create_master_key(&dir.join("master.key"))?;
        Ok(Arc::new(Self {
            db: Mutex::new(Database::open(&dir.join("himiko.db").to_string_lossy())?),
            secrets: Arc::new(EncryptedFileStore::new(dir.join("secrets.enc.json"), key)),
            http: net::client(),
            data_dir: dir.to_path_buf(),
            chats: Mutex::new(HashMap::new()),
        }))
    }
}

pub struct ApiError(pub HimikoError);
impl<E: Into<HimikoError>> From<E> for ApiError {
    fn from(e: E) -> Self {
        Self(e.into())
    }
}
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (code, msg) = match &self.0 {
            HimikoError::NotFound(_) => (StatusCode::NOT_FOUND, self.0.to_string()),
            HimikoError::Security(_) => (StatusCode::FORBIDDEN, self.0.to_string()),
            HimikoError::Http { status, body } => (
                StatusCode::BAD_GATEWAY,
                format!(
                    "El proveedor respondió {status}: {}",
                    body.chars().take(300).collect::<String>()
                ),
            ),
            HimikoError::Network(_) => (StatusCode::BAD_GATEWAY, self.0.to_string()),
            HimikoError::Cancelled => (StatusCode::REQUEST_TIMEOUT, "cancelado".into()),
            _ => (StatusCode::BAD_REQUEST, self.0.to_string()),
        };
        (code, Json(json!({ "error": msg }))).into_response()
    }
}
pub type ApiResult<T = Json<Value>> = Result<T, ApiError>;

pub(crate) fn bad(msg: &str) -> ApiError {
    ApiError(HimikoError::Invalid(msg.into()))
}

pub fn proto_name(p: Protocol) -> &'static str {
    match p {
        Protocol::OpenAiCompat => "openai",
        Protocol::Anthropic => "anthropic",
        Protocol::Gemini => "gemini",
    }
}

pub(crate) fn spec_for(st: &St, id: &str) -> himiko_core::Result<ProviderSpec> {
    if let Some(s) = ai_providers::catalog().into_iter().find(|s| s.id == id) {
        return Ok(s);
    }
    let c = st
        .db
        .lock()
        .unwrap()
        .list_custom_providers()?
        .into_iter()
        .find(|c| c.id == id);
    let c = c.ok_or_else(|| HimikoError::NotFound(format!("proveedor {id}")))?;
    let protocol = match c.protocol.as_str() {
        "anthropic" => Protocol::Anthropic,
        "gemini" => Protocol::Gemini,
        _ => Protocol::OpenAiCompat,
    };
    Ok(ProviderSpec {
        id: c.id,
        name: c.name,
        base_url: c.base_url,
        protocol,
        key_required: true,
    })
}

/// Clave activa del proveedor, o cadena vacía si no la necesita.
pub(crate) fn key_for(
    st: &St,
    spec: &ProviderSpec,
) -> himiko_core::Result<(String, Option<String>)> {
    let row = st.db.lock().unwrap().active_key_for(&spec.id)?;
    match row {
        Some(r) => {
            let v = st
                .secrets
                .get(&r.secret_ref)?
                .ok_or_else(|| HimikoError::NotFound("secreto de la clave".into()))?;
            Ok((v, Some(r.id)))
        }
        None if !spec.key_required => Ok((String::new(), None)),
        None => Err(HimikoError::Security(format!(
            "No hay una clave activa para {}. Añádela en API Manager.",
            spec.name
        ))),
    }
}

/// Respuesta completa (sin streaming) con reintentos ante 429/5xx. Devuelve texto y latencia.
pub(crate) async fn complete(
    st: &St,
    provider: &str,
    model: &str,
    msgs: &[ChatMessage],
) -> himiko_core::Result<(String, u32)> {
    let spec = spec_for(st, provider)?;
    let (key, key_id) = key_for(st, &spec)?;
    let req = ai_providers::build_chat_request(&spec, &key, model, msgs, false);
    let t = Instant::now();
    let r = net::send_with_retry(&st.http, &req, 2, Duration::from_millis(800)).await?;
    if r.status == 401 || r.status == 403 {
        if let Some(id) = key_id {
            let _ = st.db.lock().unwrap().set_key_status(&id, false);
        }
    }
    if !(200..300).contains(&r.status) {
        return Err(HimikoError::Http {
            status: r.status,
            body: r.body,
        });
    }
    Ok((
        ai_providers::parse_chat_response(spec.protocol, &r.body)?,
        t.elapsed().as_millis() as u32,
    ))
}

// ---------- proveedores y claves ----------

async fn health() -> Json<Value> {
    Json(json!({ "ok": true, "version": env!("CARGO_PKG_VERSION") }))
}

async fn stats(State(st): State<St>) -> ApiResult {
    let db = st.db.lock().unwrap();
    let keys = db.list_keys()?;
    let models = db.list_models(None)?;
    let providers_ok: std::collections::HashSet<_> = keys
        .iter()
        .filter(|k| k.active)
        .map(|k| k.provider_id.clone())
        .collect();
    Ok(Json(json!({
        "providers_connected": providers_ok.len(),
        "models": models.len(),
        "models_free": models.iter().filter(|m| m.is_free == Some(true)).count(),
        "keys": keys.len(),
        "projects": db.list_projects()?.len(),
        "conversations": db.list_conversations(None)?.len(),
    })))
}

async fn providers(State(st): State<St>) -> ApiResult {
    let keys = st.db.lock().unwrap().list_keys()?;
    let mut out: Vec<Value> = ai_providers::catalog()
        .into_iter()
        .map(|p| json!({"id":p.id,"name":p.name,"base_url":p.base_url,"protocol":proto_name(p.protocol),"key_required":p.key_required,"custom":false}))
        .collect();
    for c in st.db.lock().unwrap().list_custom_providers()? {
        out.push(json!({"id":c.id,"name":c.name,"base_url":c.base_url,"protocol":c.protocol,"key_required":true,"custom":true}));
    }
    for p in out.iter_mut() {
        let id = p["id"].as_str().unwrap().to_string();
        let mine: Vec<_> = keys.iter().filter(|k| k.provider_id == id).collect();
        p["keys"] = json!(mine.len());
        p["active_keys"] = json!(mine.iter().filter(|k| k.active).count());
    }
    Ok(Json(json!(out)))
}

#[derive(Deserialize)]
struct CustomBody {
    id: String,
    name: String,
    base_url: String,
    protocol: String,
}
async fn add_custom(State(st): State<St>, Json(b): Json<CustomBody>) -> ApiResult {
    let id_ok = !b.id.is_empty()
        && b.id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !id_ok || !(b.base_url.starts_with("https://") || b.base_url.starts_with("http://")) {
        return Err(bad(
            "ID (a-z, 0-9, -) y URL http(s) válidos son obligatorios",
        ));
    }
    if ai_providers::catalog().iter().any(|p| p.id == b.id) {
        return Err(bad("ese ID pertenece a un proveedor integrado"));
    }
    st.db
        .lock()
        .unwrap()
        .add_custom_provider(&database::CustomProvider {
            id: b.id,
            name: b.name,
            base_url: b.base_url.trim_end_matches('/').into(),
            protocol: b.protocol,
        })?;
    Ok(Json(json!({"ok":true})))
}
async fn del_custom(State(st): State<St>, Path(id): Path<String>) -> ApiResult {
    st.db.lock().unwrap().delete_custom_provider(&id)?;
    Ok(Json(json!({"ok":true})))
}

async fn list_keys(State(st): State<St>) -> ApiResult {
    let rows = st.db.lock().unwrap().list_keys()?;
    let out: Vec<Value> = rows
        .into_iter()
        .map(|k| {
            let masked = st.secrets.get(&k.secret_ref).ok().flatten().map(|s| security::mask_secret(&s)).unwrap_or_default();
            json!({"id":k.id,"provider":k.provider_id,"label":k.label,"masked":masked,"active":k.active,"last_checked_at":k.last_checked_at})
        })
        .collect();
    Ok(Json(json!(out)))
}

#[derive(Deserialize)]
struct KeyBody {
    provider: String,
    label: String,
    key: String,
}
async fn add_key(State(st): State<St>, Json(b): Json<KeyBody>) -> ApiResult {
    let spec = spec_for(&st, &b.provider)?;
    let key = b.key.trim();
    if key.is_empty() {
        return Err(bad("la clave está vacía"));
    }
    let secret_ref = format!("key:{}", uuid::Uuid::new_v4());
    st.secrets.put(&secret_ref, key)?;
    let db = st.db.lock().unwrap();
    db.ensure_provider(&spec.id, &spec.name, &spec.base_url)?;
    let id = db.add_key(
        &spec.id,
        if b.label.is_empty() {
            "principal"
        } else {
            &b.label
        },
        &secret_ref,
    )?;
    Ok(Json(json!({"id":id})))
}
async fn del_key(State(st): State<St>, Path(id): Path<String>) -> ApiResult {
    let row = st.db.lock().unwrap().get_key(&id)?;
    st.secrets.delete(&row.secret_ref)?;
    st.db.lock().unwrap().delete_key(&id)?;
    Ok(Json(json!({"ok":true})))
}

/// Valida la clave pidiendo el catálogo de modelos al proveedor.
async fn check_key(State(st): State<St>, Path(id): Path<String>) -> ApiResult {
    let row = st.db.lock().unwrap().get_key(&id)?;
    let spec = spec_for(&st, &row.provider_id)?;
    let secret = st
        .secrets
        .get(&row.secret_ref)?
        .ok_or_else(|| HimikoError::NotFound("secreto".into()))?;
    let r = net::send(
        &st.http,
        &ai_providers::build_models_request(&spec, &secret),
    )
    .await?;
    let ok = (200..300).contains(&r.status);
    st.db.lock().unwrap().set_key_status(&id, ok)?;
    Ok(Json(json!({"valid":ok,"status":r.status})))
}

// ---------- modelos ----------

#[derive(Deserialize)]
struct ScanBody {
    provider: String,
}
async fn scan_models(State(st): State<St>, Json(b): Json<ScanBody>) -> ApiResult {
    let spec = spec_for(&st, &b.provider)?;
    let (key, _) = key_for(&st, &spec)?;
    let body = net::send_ok(&st.http, &ai_providers::build_models_request(&spec, &key)).await?;
    let models = ai_providers::parse_models(spec.protocol, &body)?;
    let n = models.len();
    let db = st.db.lock().unwrap();
    db.ensure_provider(&spec.id, &spec.name, &spec.base_url)?;
    for m in models {
        db.upsert_model(&spec.id, &m.id, m.is_free, m.context_length)?;
    }
    Ok(Json(json!({"count":n})))
}

#[derive(Deserialize)]
struct ModelsQuery {
    provider: Option<String>,
}
async fn list_models(State(st): State<St>, Query(q): Query<ModelsQuery>) -> ApiResult {
    let rows = st.db.lock().unwrap().list_models(q.provider.as_deref())?;
    let out: Vec<Value> = rows
        .into_iter()
        .map(|m| {
            let caps: Vec<_> = model_scanner::infer_capabilities(&m.name).into_iter().map(|c| format!("{c:?}")).collect();
            json!({"id":m.id,"provider":m.provider_id,"name":m.name,"is_free":m.is_free,"available":m.available,"favorite":m.favorite,"latency_ms":m.latency_ms,"context_length":m.context_length,"capabilities":caps})
        })
        .collect();
    Ok(Json(json!(out)))
}
async fn toggle_fav(State(st): State<St>, Json(b): Json<Value>) -> ApiResult {
    st.db
        .lock()
        .unwrap()
        .toggle_favorite(b["id"].as_str().ok_or_else(|| bad("falta id"))?)?;
    Ok(Json(json!({"ok":true})))
}

#[derive(Deserialize)]
struct CheckModelBody {
    provider: String,
    model: String,
}
/// Prueba real de disponibilidad: envía un mensaje mínimo y mide la latencia.
async fn check_model(State(st): State<St>, Json(b): Json<CheckModelBody>) -> ApiResult {
    let msgs = [ChatMessage {
        role: "user".into(),
        content: "Responde solo: ok".into(),
    }];
    let res = complete(&st, &b.provider, &b.model, &msgs).await;
    let (ok, ms, err) = match res {
        Ok((_, ms)) => (true, Some(ms), None),
        Err(e) => (
            false,
            None,
            Some(ApiError(e).into_response().status().as_u16()),
        ),
    };
    st.db
        .lock()
        .unwrap()
        .set_model_availability(&b.provider, &b.model, ok, ms)?;
    Ok(Json(
        json!({"available":ok,"latency_ms":ms,"error_status":err}),
    ))
}

// ---------- AUTO AI ----------

pub(crate) fn parse_mode(s: &str) -> auto_ai::Mode {
    use auto_ai::Mode::*;
    match s {
        "free" => FreeOnly,
        "fast" => Fastest,
        "quality" => BestQuality,
        "coding" => Coding,
        "reasoning" => Reasoning,
        _ => Auto,
    }
}

/// Modelos candidatos: solo de proveedores con clave activa (o que no la necesitan).
pub(crate) fn candidates(st: &St) -> himiko_core::Result<Vec<auto_ai::Candidate>> {
    let db = st.db.lock().unwrap();
    let keys = db.list_keys()?;
    let mut out = vec![];
    for m in db.list_models(None)? {
        let spec = spec_for_locked(&db, &m.provider_id);
        let usable = keys
            .iter()
            .any(|k| k.provider_id == m.provider_id && k.active)
            || spec.map(|s| !s.key_required).unwrap_or(false);
        if !usable {
            continue;
        }
        let capabilities = model_scanner::infer_capabilities(&m.name);
        out.push(auto_ai::Candidate {
            model: model_scanner::ScannedModel {
                provider: m.provider_id,
                info: ai_providers::ModelInfo {
                    id: m.name,
                    is_free: m.is_free,
                    context_length: m.context_length,
                },
                available: m.available,
                favorite: m.favorite,
                capabilities,
            },
            latency_ms: m.latency_ms,
        });
    }
    Ok(out)
}

fn spec_for_locked(db: &Database, id: &str) -> Option<ProviderSpec> {
    ai_providers::catalog()
        .into_iter()
        .find(|s| s.id == id)
        .or_else(|| {
            db.list_custom_providers()
                .ok()?
                .into_iter()
                .find(|c| c.id == id)
                .map(|c| ProviderSpec {
                    id: c.id,
                    name: c.name,
                    base_url: c.base_url,
                    key_required: true,
                    protocol: match c.protocol.as_str() {
                        "anthropic" => Protocol::Anthropic,
                        "gemini" => Protocol::Gemini,
                        _ => Protocol::OpenAiCompat,
                    },
                })
        })
}

#[derive(Deserialize)]
struct RankBody {
    mode: Option<String>,
    allow_paid: Option<bool>,
}
async fn auto_rank(State(st): State<St>, Json(b): Json<RankBody>) -> ApiResult {
    let c = candidates(&st)?;
    let ranked = auto_ai::rank(
        &c,
        parse_mode(b.mode.as_deref().unwrap_or("auto")),
        b.allow_paid.unwrap_or(false),
    );
    Ok(Json(json!(ranked.iter().map(|c| json!({"provider":c.model.provider,"model":c.model.info.id,"is_free":c.model.info.is_free,"latency_ms":c.latency_ms})).collect::<Vec<_>>())))
}

// ---------- chat ----------

#[derive(Deserialize)]
struct ChatBody {
    conversation_id: Option<String>,
    project_id: Option<String>,
    /// "auto" elige y prueba modelos según `mode`.
    provider: String,
    model: Option<String>,
    mode: Option<String>,
    allow_paid: Option<bool>,
    message: String,
    /// Regenera: elimina la última respuesta y vuelve a pedirla.
    regenerate: Option<bool>,
    /// Edita: borra este mensaje y los posteriores antes de añadir el texto nuevo.
    edit_from: Option<String>,
}

fn ev(name: &str, data: Value) -> Event {
    Event::default().event(name).data(data.to_string())
}

async fn chat(
    State(st): State<St>,
    Json(b): Json<ChatBody>,
) -> ApiResult<Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>>> {
    if b.message.trim().is_empty() && !b.regenerate.unwrap_or(false) {
        return Err(bad("el mensaje está vacío"));
    }
    let conv = {
        let db = st.db.lock().unwrap();
        let conv = match &b.conversation_id {
            Some(id) => db.get_conversation(id)?,
            None => db.create_conversation(
                &b.message.chars().take(48).collect::<String>(),
                b.project_id.as_deref(),
            )?,
        };
        if let Some(mid) = &b.edit_from {
            db.truncate_from_message(&conv.id, mid)?;
        }
        if b.regenerate.unwrap_or(false) {
            db.delete_last_assistant_message(&conv.id)?;
        } else {
            db.add_message(&conv.id, "user", &b.message, None, None)?;
        }
        conv
    };
    let history: Vec<ChatMessage> = st
        .db
        .lock()
        .unwrap()
        .list_messages(&conv.id)?
        .into_iter()
        .map(|m| ChatMessage {
            role: m.role,
            content: m.content,
        })
        .collect();

    let targets: Vec<(String, String)> = if b.provider == "auto" {
        let c = candidates(&st)?;
        let r: Vec<_> = auto_ai::rank(
            &c,
            parse_mode(b.mode.as_deref().unwrap_or("auto")),
            b.allow_paid.unwrap_or(false),
        )
        .into_iter()
        .take(3)
        .map(|c| (c.model.provider.clone(), c.model.info.id.clone()))
        .collect();
        if r.is_empty() {
            return Err(bad(
                "AUTO AI no encontró modelos usables: añade una clave y escanea modelos primero",
            ));
        }
        r
    } else {
        vec![(
            b.provider.clone(),
            b.model.clone().ok_or_else(|| bad("falta el modelo"))?,
        )]
    };

    let token = CancellationToken::new();
    st.chats
        .lock()
        .unwrap()
        .insert(conv.id.clone(), token.clone());
    let (tx, rx) = mpsc::unbounded_channel::<Event>();
    let cid = conv.id.clone();
    tokio::spawn(async move {
        let _ = tx.send(ev("meta", json!({"conversation_id": cid})));
        let mut text = String::new();
        let mut last_err = String::from("sin modelos");
        let mut used: Option<(String, String)> = None;
        'targets: for (prov, model) in &targets {
            let attempt: himiko_core::Result<()> = async {
                let spec = spec_for(&st, prov)?;
                let (key, key_id) = key_for(&st, &spec)?;
                let req = ai_providers::build_chat_request(&spec, &key, model, &history, true);
                let _ = tx.send(ev("model", json!({"provider": prov, "model": model})));
                let r = net::stream_lines(&st.http, &req, &token, |line| {
                    if let Some(t) = ai_providers::parse_stream_line(spec.protocol, line) {
                        text.push_str(&t);
                        if tx.send(ev("delta", json!({"t": t}))).is_err() {
                            token.cancel();
                            return false;
                        }
                    }
                    true
                })
                .await;
                if let (Err(HimikoError::Http { status, .. }), Some(id)) = (&r, key_id) {
                    if *status == 401 || *status == 403 {
                        let _ = st.db.lock().unwrap().set_key_status(&id, false);
                    }
                }
                r
            }
            .await;
            match attempt {
                Ok(()) => {
                    used = Some((prov.clone(), model.clone()));
                    break 'targets;
                }
                Err(HimikoError::Cancelled) => {
                    used = Some((prov.clone(), model.clone()));
                    last_err = "cancelado".into();
                    break 'targets;
                }
                Err(e) => {
                    last_err = match &e {
                        HimikoError::Http { status, .. } => {
                            format!("el proveedor respondió HTTP {status}")
                        }
                        other => other.to_string(),
                    };
                    // Solo se pasa al siguiente modelo si aún no se emitió texto (seguro de repetir).
                    if !auto_ai::can_fallback(text.is_empty(), true) {
                        used = Some((prov.clone(), model.clone()));
                        break 'targets;
                    }
                }
            }
        }
        if !text.is_empty() {
            let (p, m) = used.clone().unwrap_or_default();
            let _ = st
                .db
                .lock()
                .unwrap()
                .add_message(&cid, "assistant", &text, Some(&p), Some(&m));
        }
        match (&used, token.is_cancelled()) {
            (Some(_), true) => {
                let _ = tx.send(ev("done", json!({"cancelled": true})));
            }
            (Some(_), false) => {
                let _ = tx.send(ev("done", json!({"cancelled": false})));
            }
            _ => {
                let _ = tx.send(ev(
                    "error",
                    json!({"message": format!("No se pudo completar la respuesta: {last_err}")}),
                ));
            }
        }
        st.chats.lock().unwrap().remove(&cid);
    });
    let stream =
        futures_util::stream::unfold(
            rx,
            |mut rx| async move { rx.recv().await.map(|e| (Ok(e), rx)) },
        );
    Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}

async fn cancel_chat(State(st): State<St>, Path(id): Path<String>) -> ApiResult {
    if let Some(t) = st.chats.lock().unwrap().get(&id) {
        t.cancel();
    }
    Ok(Json(json!({"ok":true})))
}

#[derive(Deserialize)]
struct SearchQuery {
    q: Option<String>,
}
async fn conversations(State(st): State<St>, Query(q): Query<SearchQuery>) -> ApiResult {
    Ok(Json(json!(st.db.lock().unwrap().list_conversations(
        q.q.as_deref().filter(|s| !s.is_empty())
    )?)))
}
async fn conversation(State(st): State<St>, Path(id): Path<String>) -> ApiResult {
    let db = st.db.lock().unwrap();
    Ok(Json(
        json!({"conversation": db.get_conversation(&id)?, "messages": db.list_messages(&id)?}),
    ))
}
async fn rename_conv(
    State(st): State<St>,
    Path(id): Path<String>,
    Json(b): Json<Value>,
) -> ApiResult {
    st.db
        .lock()
        .unwrap()
        .rename_conversation(&id, b["title"].as_str().ok_or_else(|| bad("falta title"))?)?;
    Ok(Json(json!({"ok":true})))
}
async fn del_conv(State(st): State<St>, Path(id): Path<String>) -> ApiResult {
    st.db.lock().unwrap().delete_conversation(&id)?;
    Ok(Json(json!({"ok":true})))
}

// ---------- Multi AI y AI Team ----------

#[derive(Deserialize)]
struct Target {
    provider: String,
    model: String,
}
#[derive(Deserialize)]
struct MultiBody {
    targets: Vec<Target>,
    message: String,
}
/// Envía el mismo mensaje a varios modelos en paralelo y devuelve cada respuesta con su latencia.
async fn multi(State(st): State<St>, Json(b): Json<MultiBody>) -> ApiResult {
    if b.targets.is_empty() || b.targets.len() > 6 {
        return Err(bad("elige entre 1 y 6 modelos"));
    }
    let msgs = Arc::new(vec![ChatMessage {
        role: "user".into(),
        content: b.message,
    }]);
    let mut set = tokio::task::JoinSet::new();
    for (i, t) in b.targets.into_iter().enumerate() {
        let (st, msgs) = (st.clone(), msgs.clone());
        set.spawn(async move {
            let r = complete(&st, &t.provider, &t.model, &msgs).await;
            let v = match r {
                Ok((text, ms)) => json!({"provider":t.provider,"model":t.model,"text":text,"latency_ms":ms}),
                Err(e) => json!({"provider":t.provider,"model":t.model,"error":ApiError(e).into_response().status().as_u16()}),
            };
            (i, v)
        });
    }
    let mut results = vec![];
    while let Some(Ok(x)) = set.join_next().await {
        results.push(x);
    }
    results.sort_by_key(|x| x.0);
    Ok(Json(json!(results
        .into_iter()
        .map(|x| x.1)
        .collect::<Vec<_>>())))
}

#[derive(Deserialize)]
struct Agent {
    name: String,
    role: String,
    provider: String,
    model: String,
}
#[derive(Deserialize)]
struct TeamBody {
    task: String,
    agents: Vec<Agent>,
}
/// Equipo secuencial: cada agente ve la tarea y el trabajo de los anteriores.
async fn team(State(st): State<St>, Json(b): Json<TeamBody>) -> ApiResult {
    if b.agents.is_empty() || b.agents.len() > 6 {
        return Err(bad("el equipo necesita entre 1 y 6 agentes"));
    }
    let mut steps: Vec<Value> = vec![];
    let mut prior = String::new();
    for a in &b.agents {
        let mut prompt = format!(
            "Eres {} en un equipo de IA. Tu rol: {}.\n\nTarea del usuario:\n{}",
            a.name, a.role, b.task
        );
        if !prior.is_empty() {
            prompt.push_str(&format!("\n\nTrabajo de los compañeros hasta ahora:\n{prior}\n\nAporta tu parte sin repetir lo ya hecho."));
        }
        let msgs = [ChatMessage {
            role: "user".into(),
            content: prompt,
        }];
        match complete(&st, &a.provider, &a.model, &msgs).await {
            Ok((text, ms)) => {
                prior.push_str(&format!("\n--- {} ({}) ---\n{}\n", a.name, a.role, text));
                steps.push(json!({"agent":a.name,"role":a.role,"text":text,"latency_ms":ms}));
            }
            Err(e) => {
                steps.push(json!({"agent":a.name,"role":a.role,"error":ApiError(e).into_response().status().as_u16()}));
                break;
            }
        }
    }
    Ok(Json(json!(steps)))
}

/// Orígenes que pueden llamar a la API desde un navegador/WebView: la propia app Tauri
/// (Android/Windows usan `http://tauri.localhost`; el resto `tauri://localhost`) y el servidor de
/// desarrollo de Next.js. Se pueden añadir más con `HIMIKO_ALLOWED_ORIGINS` (separados por comas).
/// Ya no se acepta cualquier origen: antes `permissive()` dejaba que cualquier web o app llamara a la API.
fn allowed_origins() -> Vec<axum::http::HeaderValue> {
    let mut v: Vec<String> = [
        "http://tauri.localhost",
        "https://tauri.localhost",
        "tauri://localhost",
        "http://localhost:3000",
        "http://127.0.0.1:3000",
    ]
    .map(String::from)
    .to_vec();
    if let Ok(extra) = std::env::var("HIMIKO_ALLOWED_ORIGINS") {
        v.extend(
            extra
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
        );
    }
    v.iter().filter_map(|o| o.parse().ok()).collect()
}

fn ct_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Exige la cabecera `x-himiko-token` en toda la API salvo `/api/health` y las preflight CORS.
async fn require_token(
    token: Arc<String>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let public = req.method() == axum::http::Method::OPTIONS || req.uri().path() == "/api/health";
    let ok = public
        || req
            .headers()
            .get("x-himiko-token")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| ct_eq(v, &token));
    if ok {
        next.run(req).await
    } else {
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "token de API ausente o inválido" })),
        )
            .into_response()
    }
}

fn build_router(state: St, token: Option<String>) -> Router {
    let cors = tower_http::cors::CorsLayer::new()
        .allow_origin(allowed_origins())
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PUT,
            axum::http::Method::PATCH,
            axum::http::Method::DELETE,
            axum::http::Method::OPTIONS,
        ])
        .allow_headers([
            axum::http::header::CONTENT_TYPE,
            axum::http::HeaderName::from_static("x-himiko-token"),
        ]);
    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/stats", get(stats))
        .route("/api/providers", get(providers))
        .route("/api/providers/custom", post(add_custom))
        .route("/api/providers/custom/:id", delete(del_custom))
        .route("/api/keys", get(list_keys).post(add_key))
        .route("/api/keys/:id", delete(del_key))
        .route("/api/keys/:id/check", post(check_key))
        .route("/api/models", get(list_models))
        .route("/api/models/scan", post(scan_models))
        .route("/api/models/favorite", post(toggle_fav))
        .route("/api/models/check", post(check_model))
        .route("/api/auto/rank", post(auto_rank))
        .route("/api/chat", post(chat))
        .route("/api/chat/:id/cancel", post(cancel_chat))
        .route("/api/conversations", get(conversations))
        .route(
            "/api/conversations/:id",
            get(conversation).patch(rename_conv).delete(del_conv),
        )
        .route("/api/multi", post(multi))
        .route("/api/team", post(team))
        .merge(projects::routes())
        .merge(remote::routes())
        .with_state(state);
    // La autenticación va dentro de CORS: así hasta las respuestas 401 llevan cabeceras CORS.
    let app = match token {
        Some(t) => {
            let t = Arc::new(t);
            app.layer(axum::middleware::from_fn(
                move |req: axum::extract::Request, next: axum::middleware::Next| {
                    require_token(t.clone(), req, next)
                },
            ))
        }
        None => app,
    };
    app.layer(cors)
}

/// Router sin token (pruebas, escritorio y desarrollo local). El CORS sigue restringido.
pub fn router(state: St) -> Router {
    build_router(state, None)
}

/// Router protegido: toda la API exige `x-himiko-token`. Es el que usa la app Android/Tauri,
/// porque en Android cualquier otra app del teléfono puede llegar a `127.0.0.1`.
pub fn secured_router(state: St, token: String) -> Router {
    build_router(state, Some(token))
}
