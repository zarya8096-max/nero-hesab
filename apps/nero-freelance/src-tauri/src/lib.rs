use nero_core::{AppEdition, LedgerEngine};

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "nero_server=info,info".into()),
        )
        .init();

    let edition = AppEdition::Freelance;
    let db_path = edition.default_db_path();
    let engine = LedgerEngine::open_for_edition(&db_path, edition)
        .expect("Failed to open Nero Freelance SQLite database");
    let port = engine
        .get_settings()
        .map(|s| s.api_port)
        .unwrap_or_else(|_| edition.default_port());

    // Spawn strictly-local embedded Axum REST API + SSE + Local MCP server (127.0.0.1:4780)
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("Failed to start Tokio runtime");
        rt.block_on(async move {
            if let Err(err) = nero_server::start_server(engine, "127.0.0.1", port, None).await {
                tracing::error!("Embedded Nero Freelance local server error: {}", err);
            }
        });
    });

    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running Nero Freelance desktop application");
}
