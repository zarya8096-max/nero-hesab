use nero_core::db::default_db_path;
use nero_core::LedgerEngine;

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "nero_server=info,info".into()),
        )
        .init();

    let db_path = default_db_path();
    let engine = LedgerEngine::open(&db_path).expect("Failed to open Nero Hesab SQLite database");
    let port = engine.get_settings().map(|s| s.api_port).unwrap_or(4780);

    // Spawn embedded Axum REST API + OpenAPI + SSE + Streamable HTTP MCP server
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("Failed to start Tokio runtime");
        rt.block_on(async move {
            if let Err(err) = nero_server::start_server(engine, "127.0.0.1", port, None).await {
                tracing::error!("Embedded Nero Hesab server error: {}", err);
            }
        });
    });

    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running Nero Hesab desktop application");
}
