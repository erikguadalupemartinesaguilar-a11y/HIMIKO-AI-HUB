use crate::{bad, complete, ApiResult, St};
use ai_providers::ChatMessage;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use coding_agent::{Approval, ChangeSet, FileChange};
use file_manager::Sandbox;
use git_engine::Repo;
use himiko_core::HimikoError;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

pub(crate) fn sandbox(st: &St, id: &str) -> himiko_core::Result<(Sandbox, std::path::PathBuf)> {
    let p = st.db.lock().unwrap().get_project(id)?;
    let path = std::path::PathBuf::from(p.path);
    Ok((Sandbox::new(&path)?, path))
}

#[derive(Deserialize)]
struct NewProject {
    name: String,
    description: Option<String>,
    language: Option<String>,
}
async fn create(State(st): State<St>, Json(b): Json<NewProject>) -> ApiResult {
    let name = b.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(bad("nombre de proyecto inválido"));
    }
    let dir = st
        .data_dir
        .join("projects")
        .join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir_all(&dir).map_err(|e| HimikoError::Security(e.to_string()))?;
    let sb = Sandbox::new(&dir)?;
    sb.write("README.md", &format!("# {name}\n"))?;
    let p = st.db.lock().unwrap().create_project(
        name,
        b.description.as_deref().unwrap_or(""),
        b.language.as_deref().unwrap_or("rust"),
        &dir.to_string_lossy(),
    )?;
    Ok(Json(json!(p)))
}
async fn list(State(st): State<St>) -> ApiResult {
    Ok(Json(json!(st.db.lock().unwrap().list_projects()?)))
}
async fn remove(State(st): State<St>, Path(id): Path<String>) -> ApiResult {
    let p = st.db.lock().unwrap().get_project(&id)?;
    st.db.lock().unwrap().delete_project(&id)?;
    // Solo se borra el directorio si está dentro del almacén propio de la app.
    let root = st.data_dir.join("projects");
    if let (Ok(c), Ok(r)) = (std::fs::canonicalize(&p.path), std::fs::canonicalize(&root)) {
        if c.starts_with(&r) && c != r {
            let _ = std::fs::remove_dir_all(c);
        }
    }
    Ok(Json(json!({"ok":true})))
}

async fn tree(State(st): State<St>, Path(id): Path<String>) -> ApiResult {
    let (sb, _) = sandbox(&st, &id)?;
    Ok(Json(json!(sb
        .tree()?
        .into_iter()
        .map(|e| json!({"path":e.path,"is_dir":e.is_dir}))
        .collect::<Vec<_>>())))
}

#[derive(Deserialize)]
struct PathQ {
    path: String,
}
async fn read_file(
    State(st): State<St>,
    Path(id): Path<String>,
    Query(q): Query<PathQ>,
) -> ApiResult {
    let (sb, _) = sandbox(&st, &id)?;
    Ok(Json(json!({"path":q.path,"content":sb.read(&q.path)?})))
}
#[derive(Deserialize)]
struct WriteBody {
    content: String,
}
async fn write_file(
    State(st): State<St>,
    Path(id): Path<String>,
    Query(q): Query<PathQ>,
    Json(b): Json<WriteBody>,
) -> ApiResult {
    let (sb, _) = sandbox(&st, &id)?;
    sb.write(&q.path, &b.content)?;
    Ok(Json(json!({"ok":true})))
}
async fn delete_file(
    State(st): State<St>,
    Path(id): Path<String>,
    Query(q): Query<PathQ>,
) -> ApiResult {
    let (sb, _) = sandbox(&st, &id)?;
    sb.delete(&q.path)?;
    Ok(Json(json!({"ok":true})))
}
#[derive(Deserialize)]
struct Rename {
    from: String,
    to: String,
}
async fn rename(State(st): State<St>, Path(id): Path<String>, Json(b): Json<Rename>) -> ApiResult {
    sandbox(&st, &id)?.0.rename(&b.from, &b.to)?;
    Ok(Json(json!({"ok":true})))
}
async fn mkdir(State(st): State<St>, Path(id): Path<String>, Json(b): Json<PathQ>) -> ApiResult {
    sandbox(&st, &id)?.0.create_dir(&b.path)?;
    Ok(Json(json!({"ok":true})))
}

#[derive(Deserialize)]
struct SearchQ {
    q: String,
    content: Option<bool>,
}
async fn search(
    State(st): State<St>,
    Path(id): Path<String>,
    Query(q): Query<SearchQ>,
) -> ApiResult {
    let (sb, _) = sandbox(&st, &id)?;
    if q.content.unwrap_or(false) {
        let r = sb.search_content(&q.q)?;
        Ok(Json(json!(r
            .into_iter()
            .map(|(p, l, t)| json!({"path":p,"line":l,"text":t}))
            .collect::<Vec<_>>())))
    } else {
        Ok(Json(json!(sb
            .search_name(&q.q)?
            .into_iter()
            .map(|p| json!({"path":p}))
            .collect::<Vec<_>>())))
    }
}

async fn export(State(st): State<St>, Path(id): Path<String>) -> ApiResult<impl IntoResponse> {
    let (sb, _) = sandbox(&st, &id)?;
    Ok((
        [(header::CONTENT_TYPE, "application/zip")],
        project_manager::export_zip(&sb)?,
    ))
}
async fn import(State(st): State<St>, Path(id): Path<String>, body: Bytes) -> ApiResult {
    let (sb, _) = sandbox(&st, &id)?;
    Ok(Json(
        json!({"files": project_manager::import_zip(&sb, &body)?}),
    ))
}

// ---------- Coding Agent ----------

#[derive(Deserialize)]
struct Change {
    path: String,
    content: Option<String>,
}
fn to_set(c: Vec<Change>) -> ChangeSet {
    ChangeSet {
        changes: c
            .into_iter()
            .map(|c| FileChange {
                path: c.path,
                new_content: c.content,
            })
            .collect(),
    }
}

#[derive(Deserialize)]
struct ProposeBody {
    provider: String,
    model: String,
    instruction: String,
    /// Archivos que el usuario autoriza a enviar al proveedor.
    share_files: Vec<String>,
    consent: bool,
}
async fn propose(
    State(st): State<St>,
    Path(id): Path<String>,
    Json(b): Json<ProposeBody>,
) -> ApiResult {
    if !b.consent {
        return Err(HimikoError::Security(
            "Debes autorizar el envío de los archivos al proveedor de IA".into(),
        )
        .into());
    }
    let (sb, _) = sandbox(&st, &id)?;
    let mut ctx = String::new();
    for f in &b.share_files {
        ctx.push_str(&format!(
            "=== {f} ===\n{}\n",
            sb.read(f).unwrap_or_default()
        ));
    }
    let prompt = format!(
        "Eres un agente de programación. Instrucción:\n{}\n\nArchivos:\n{ctx}\n\
         Responde SOLO con JSON: {{\"summary\":\"...\",\"changes\":[{{\"path\":\"ruta/relativa\",\"content\":\"contenido COMPLETO nuevo del archivo\"}}]}}. \
         Usa \"content\": null solo para eliminar. Sin texto fuera del JSON.",
        b.instruction
    );
    let (text, _) = complete(
        &st,
        &b.provider,
        &b.model,
        &[ChatMessage {
            role: "user".into(),
            content: prompt,
        }],
    )
    .await?;
    let (s, e) = (text.find('{'), text.rfind('}'));
    let json_text = match (s, e) {
        (Some(s), Some(e)) if e > s => &text[s..=e],
        _ => return Err(bad("el modelo no devolvió un JSON de cambios")),
    };
    let v: Value = serde_json::from_str(json_text).map_err(|_| bad("JSON de cambios inválido"))?;
    let changes: Vec<Change> = serde_json::from_value(v["changes"].clone())
        .map_err(|_| bad("lista de cambios inválida"))?;
    let cs = to_set(changes);
    for c in &cs.changes {
        sb.resolve(&c.path)?;
    }
    let diff = coding_agent::preview_diff(&sb, &cs)?;
    Ok(Json(json!({
        "summary": v["summary"],
        "diff": diff,
        "changes": cs.changes.iter().map(|c| json!({"path":c.path,"content":c.new_content})).collect::<Vec<_>>()
    })))
}

#[derive(Deserialize)]
struct ApplyBody {
    changes: Vec<Change>,
    approved: bool,
    allow_delete: Option<bool>,
}
async fn apply(
    State(st): State<St>,
    Path(id): Path<String>,
    Json(b): Json<ApplyBody>,
) -> ApiResult {
    let (sb, _) = sandbox(&st, &id)?;
    let restore_id = format!("r{}", uuid::Uuid::new_v4().simple());
    let cs = to_set(b.changes);
    coding_agent::apply(
        &sb,
        &cs,
        &Approval {
            approved: b.approved,
            allow_delete: b.allow_delete.unwrap_or(false),
        },
        &restore_id,
    )?;
    Ok(Json(json!({"restore_id":restore_id})))
}
#[derive(Deserialize)]
struct UndoBody {
    changes: Vec<Change>,
    restore_id: String,
}
async fn undo(State(st): State<St>, Path(id): Path<String>, Json(b): Json<UndoBody>) -> ApiResult {
    let (sb, _) = sandbox(&st, &id)?;
    coding_agent::undo(&sb, &to_set(b.changes), &b.restore_id)?;
    Ok(Json(json!({"ok":true})))
}

// ---------- Git local ----------

async fn git_info(State(st): State<St>, Path(id): Path<String>) -> ApiResult {
    let (_, path) = sandbox(&st, &id)?;
    let Ok(r) = Repo::open(&path) else {
        return Ok(Json(json!({"initialized":false})));
    };
    Ok(Json(json!({
        "initialized": true,
        "status": r.status()?.into_iter().map(|(p, s)| json!({"path":p,"state":s})).collect::<Vec<_>>(),
        "log": r.log(30).unwrap_or_default().into_iter().map(|(i, m)| json!({"id":i,"message":m})).collect::<Vec<_>>(),
        "branches": r.branches().unwrap_or_default(),
        "diff": r.diff_workdir().unwrap_or_default(),
    })))
}
async fn git_init(State(st): State<St>, Path(id): Path<String>) -> ApiResult {
    Repo::init(&sandbox(&st, &id)?.1)?;
    Ok(Json(json!({"ok":true})))
}
#[derive(Deserialize)]
struct CommitBody {
    message: String,
    author: Option<String>,
    email: Option<String>,
}
async fn git_commit(
    State(st): State<St>,
    Path(id): Path<String>,
    Json(b): Json<CommitBody>,
) -> ApiResult {
    if b.message.trim().is_empty() {
        return Err(bad("el mensaje del commit está vacío"));
    }
    let r = Repo::open(&sandbox(&st, &id)?.1)?;
    r.add_all()?;
    let oid = r.commit(
        &b.message,
        b.author.as_deref().unwrap_or("HIMIKO"),
        b.email.as_deref().unwrap_or("himiko@localhost"),
    )?;
    Ok(Json(json!({"id":oid})))
}
#[derive(Deserialize)]
struct BranchBody {
    name: String,
}
async fn git_branch(
    State(st): State<St>,
    Path(id): Path<String>,
    Json(b): Json<BranchBody>,
) -> ApiResult {
    Repo::open(&sandbox(&st, &id)?.1)?.create_branch(&b.name)?;
    Ok(Json(json!({"ok":true})))
}
async fn git_checkout(
    State(st): State<St>,
    Path(id): Path<String>,
    Json(b): Json<BranchBody>,
) -> ApiResult {
    Repo::open(&sandbox(&st, &id)?.1)?.checkout(&b.name)?;
    Ok(Json(json!({"ok":true})))
}

// ---------- Terminal controlada y APK ----------

#[derive(Deserialize)]
struct TermBody {
    command: String,
}
async fn term(State(st): State<St>, Path(id): Path<String>, Json(b): Json<TermBody>) -> ApiResult {
    let (_, path) = sandbox(&st, &id)?;
    let out = tokio::task::spawn_blocking(move || {
        terminal::run(
            &path,
            &b.command,
            Duration::from_secs(120),
            &AtomicBool::new(false),
        )
    })
    .await
    .map_err(|e| HimikoError::Invalid(e.to_string()))??;
    Ok(Json(
        json!({"stdout":out.stdout,"stderr":out.stderr,"exit_code":out.exit_code,"timed_out":out.timed_out,"cancelled":out.cancelled,"truncated":out.truncated}),
    ))
}
async fn term_info() -> Json<Value> {
    Json(
        json!({"allowed": terminal::ALLOWED, "tools": terminal::detect_capabilities().into_iter().map(|(n, ok)| json!({"name":n,"available":ok})).collect::<Vec<_>>()}),
    )
}

async fn apk_detect(State(st): State<St>, Path(id): Path<String>) -> ApiResult {
    let (sb, _) = sandbox(&st, &id)?;
    Ok(Json(match apk_builder::detect(&sb) {
        Some(p) => {
            json!({"android":true,"gradle_wrapper":p.has_gradle_wrapper,"kotlin_dsl":p.kotlin_dsl,"modules":p.modules})
        }
        None => json!({"android":false}),
    }))
}
#[derive(Deserialize)]
struct WfBody {
    release: bool,
    run_tests: bool,
    rust_android: bool,
}
async fn apk_workflow(
    State(st): State<St>,
    Path(id): Path<String>,
    Json(b): Json<WfBody>,
) -> ApiResult {
    let (sb, _) = sandbox(&st, &id)?;
    let yml = apk_builder::generate_workflow(&apk_builder::WorkflowOptions {
        release: b.release,
        run_tests: b.run_tests,
        rust_android: b.rust_android,
        ..Default::default()
    });
    let rel = if b.release {
        ".github/workflows/android-release.yml"
    } else {
        ".github/workflows/android-debug.yml"
    };
    sb.write(rel, &yml)?;
    Ok(Json(json!({"path":rel,"yaml":yml})))
}

pub fn routes() -> Router<St> {
    Router::new()
        .route("/api/projects", get(list).post(create))
        .route("/api/projects/:id", axum::routing::delete(remove))
        .route("/api/projects/:id/tree", get(tree))
        .route(
            "/api/projects/:id/file",
            get(read_file).put(write_file).delete(delete_file),
        )
        .route("/api/projects/:id/rename", post(rename))
        .route("/api/projects/:id/mkdir", post(mkdir))
        .route("/api/projects/:id/search", get(search))
        .route("/api/projects/:id/export", get(export))
        .route(
            "/api/projects/:id/import",
            post(import).layer(axum::extract::DefaultBodyLimit::max(64 * 1024 * 1024)),
        )
        .route("/api/projects/:id/agent/propose", post(propose))
        .route("/api/projects/:id/agent/apply", post(apply))
        .route("/api/projects/:id/agent/undo", post(undo))
        .route("/api/projects/:id/git", get(git_info))
        .route("/api/projects/:id/git/init", post(git_init))
        .route("/api/projects/:id/git/commit", post(git_commit))
        .route("/api/projects/:id/git/branch", post(git_branch))
        .route("/api/projects/:id/git/checkout", post(git_checkout))
        .route("/api/projects/:id/terminal", post(term))
        .route("/api/terminal/info", get(term_info))
        .route("/api/projects/:id/apk", get(apk_detect))
        .route("/api/projects/:id/apk/workflow", post(apk_workflow))
}
