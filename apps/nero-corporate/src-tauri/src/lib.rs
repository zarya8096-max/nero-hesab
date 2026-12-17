use nero_core::{AppEdition, LedgerEngine};
use std::time::Duration;

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "nero_server=info,info".into()),
        )
        .init();

    let edition = AppEdition::Corporate;
    let db_path = edition.default_db_path();
    let engine = LedgerEngine::open_for_edition(&db_path, edition)
        .expect("Failed to open Nero Corporate SQLite database");
    let port = engine
        .get_settings()
        .ok()
        .map(|s| s.api_port)
        .filter(|&p| p >= 1024)
        .unwrap_or_else(|| edition.default_port());

    // Bind strictly-local loopback server BEFORE opening the desktop WebView so startup has zero race condition!
    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("Failed to start Tokio runtime");
        rt.block_on(async move {
            if let Err(err) =
                nero_server::start_server_with_ready(engine, "127.0.0.1", port, None, Some(ready_tx)).await
            {
                tracing::error!("Embedded Nero Corporate local server error: {}", err);
            }
        });
    });

    match ready_rx.recv_timeout(Duration::from_secs(3)) {
        Ok(Ok(bound_port)) => tracing::info!("Nero Corporate local API ready on 127.0.0.1:{}", bound_port),
        Ok(Err(e)) => tracing::warn!("Nero Corporate port {} unavailable (another instance may already be running): {}", port, e),
        Err(_) => tracing::warn!("Timed out waiting for Nero Corporate local API bind signal"),
    }

    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running Nero Corporate desktop application");
}
