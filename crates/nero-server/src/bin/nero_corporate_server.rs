use nero_core::AppEdition;

/// Standalone strictly-local server for Nero Corporate (نِرو شرکتی) — default 127.0.0.1:4783.
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    nero_server::run_standalone_edition_server(AppEdition::Corporate).await
}
