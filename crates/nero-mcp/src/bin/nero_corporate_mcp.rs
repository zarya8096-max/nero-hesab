use nero_core::AppEdition;

/// Standalone strictly-local stdio MCP Server for Nero Corporate (نِرو شرکتی — حسابداری جامع شرکتی).
fn main() {
    nero_mcp::run_local_mcp_stdio(AppEdition::Corporate);
}
