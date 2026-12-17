use nero_core::db::default_db_path;
use nero_core::LedgerEngine;
use std::path::PathBuf;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "nero_server=info,nero_ai=info,info".into()),
        )
        .init();

    let host = std::env::var("NERO_HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port: u16 = std::env::var("NERO_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(4780);
    let db_path = std::env::var("NERO_HESAB_DB")
        .map(PathBuf::from)
        .unwrap_or_else(|_| default_db_path());

    let ui_dir = std::env::var("NERO_UI_DIR")
        .map(PathBuf::from)
        .ok()
        .or_else(|| {
            let local_dist = PathBuf::from("ui/dist");
            if local_dist.exists() {
                Some(local_dist)
            } else {
                None
            }
        });

    let engine = LedgerEngine::open(&db_path)?;
    tracing::info!("Opened Nero Hesab database at {:?}", db_path);

    nero_server::start_server(engine, &host, port, ui_dir).await
}
