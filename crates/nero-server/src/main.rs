use nero_core::AppEdition;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let edition = AppEdition::from_env_or(AppEdition::Freelance);
    nero_server::run_standalone_edition_server(edition).await
}
