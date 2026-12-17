use nero_core::AppEdition;

/// Standalone strictly-local stdio MCP Server for Nero Business (نِرو بیزینس — فروشگاه و کسب‌وکار).
fn main() {
    nero_mcp::run_local_mcp_stdio(AppEdition::Business);
}
