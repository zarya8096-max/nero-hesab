use nero_core::{AppEdition, LedgerEngine};
use std::time::Duration;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "nero_server=info,info".into()),
        )
        .try_init();

    tauri::Builder::default()
        .setup(|app| {
            let edition = AppEdition::Freelance;

            #[cfg(target_os = "android")]
            let db_path = {
                let data_dir = app.path().app_local_data_dir()?;
                std::fs::create_dir_all(&data_dir)?;
                data_dir.join(edition.db_file_name())
            };
            #[cfg(not(target_os = "android"))]
            let db_path = {
                let _ = app;
                edition.default_db_path()
            };

            let engine = LedgerEngine::open_for_edition(&db_path, edition)
                .expect("Failed to open Nero Freelance SQLite database");
            let port = engine
                .get_settings()
                .ok()
                .map(|s| s.api_port)
                .filter(|&p| p >= 1024)
                .unwrap_or_else(|| edition.default_port());

            let (ready_tx, ready_rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().expect("Failed to start Tokio runtime");
                rt.block_on(async move {
                    if let Err(err) =
                        nero_server::start_server_with_ready(engine, "127.0.0.1", port, None, Some(ready_tx)).await
                    {
                        tracing::error!("Embedded Nero Freelance local server error: {}", err);
                    }
                });
            });

            match ready_rx.recv_timeout(Duration::from_secs(3)) {
                Ok(Ok(bound_port)) => tracing::info!("Nero Freelance local API ready on 127.0.0.1:{}", bound_port),
                Ok(Err(e)) => tracing::warn!("Nero Freelance port {} unavailable: {}", port, e),
                Err(_) => tracing::warn!("Timed out waiting for Nero Freelance local API bind signal"),
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Nero Freelance application");
}
