use nero_core::AppEdition;

fn main() {
    let edition = AppEdition::from_env_or(AppEdition::Freelance);
    nero_mcp::run_local_mcp_stdio(edition);
}
