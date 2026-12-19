use std::path::PathBuf;

#[tokio::main]
async fn main() {
    let dir = PathBuf::from(std::env::var("HIMIKO_DATA").unwrap_or_else(|_| "./data".into()));
    let addr = std::env::var("HIMIKO_ADDR").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let state = himiko_server::AppState::open(&dir).expect("no se pudo abrir el almacenamiento");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("puerto ocupado");
    eprintln!(
        "HIMIKO core escuchando en http://{addr} (datos en {})",
        dir.display()
    );
    // Con HIMIKO_API_TOKEN la API exige la cabecera `x-himiko-token`.
    let app = match std::env::var("HIMIKO_API_TOKEN") {
        Ok(t) if !t.is_empty() => himiko_server::secured_router(state, t),
        _ => himiko_server::router(state),
    };
    axum::serve(listener, app).await.unwrap();
}
