use nero_core::AppEdition;

/// Standalone strictly-local stdio MCP Server for Nero Personal (نِرو شخصی).
fn main() {
    nero_mcp::run_local_mcp_stdio(AppEdition::Personal);
}
