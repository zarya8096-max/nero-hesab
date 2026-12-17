use nero_core::db::default_db_path;
use nero_core::models::{ActorContext, AgentPolicy};
use nero_core::tools::{
    execute_tool, get_prompt_messages, list_prompts, list_resources, list_tools, read_resource,
};
use nero_core::LedgerEngine;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

/// Standalone stdio MCP Server (`nero-hesab-mcp`)
/// Connects Claude Desktop, Cursor, Antigravity, Hermes, or any MCP client directly to Nero Hesab's SQLite ledger (WAL mode).
///
/// Environment variables:
/// - `NERO_HESAB_DB`: Optional custom path to SQLite DB
/// - `NERO_API_KEY`: Optional agent API key created in Nero Hesab Agent Hub (enforces fine-grained policy!)
/// - `NERO_AGENT_NAME`: Optional display name for local stdio client (defaults to "MCP Stdio Agent")
/// - `NERO_AGENT_POLICY`: Optional fallback policy when no API key set (`propose_only` default, `read_only`, `auto_under_limit`, `full_access`)
fn main() {
    let db_path = std::env::var("NERO_HESAB_DB")
        .map(PathBuf::from)
        .unwrap_or_else(|_| default_db_path());

    let engine = match LedgerEngine::open(&db_path) {
        Ok(e) => e,
        Err(err) => {
            eprintln!("Failed to open Nero Hesab DB at {:?}: {}", db_path, err);
            std::process::exit(1);
        }
    };

    let actor = resolve_actor(&engine);

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line_res in stdin.lock().lines() {
        let line = match line_res {
            Ok(l) => l,
            Err(_) => break,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err_resp = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("Parse error: {}", e) }
                });
                let _ = writeln!(out, "{}", err_resp);
                let _ = out.flush();
                continue;
            }
        };

        if let Some(resp) = handle_mcp_request(&engine, &actor, &req) {
            let _ = writeln!(out, "{}", resp);
            let _ = out.flush();
        }
    }
}

fn resolve_actor(engine: &LedgerEngine) -> ActorContext {
    if let Ok(key) = std::env::var("NERO_API_KEY") {
        if !key.trim().is_empty() {
            if let Ok(Some(ctx)) = engine.authenticate_agent_key(&key, "mcp_agent") {
                return ctx;
            }
        }
    }
    let name = std::env::var("NERO_AGENT_NAME").unwrap_or_else(|_| "MCP Local Agent".into());
    let policy_str = std::env::var("NERO_AGENT_POLICY").unwrap_or_else(|_| {
        engine
            .get_settings()
            .map(|s| s.default_agent_policy.as_str().to_string())
            .unwrap_or_else(|_| "propose_only".into())
    });
    let auto_limit = engine
        .get_settings()
        .map(|s| s.default_agent_auto_limit_irt)
        .unwrap_or(2_000_000.0);

    ActorContext {
        is_human: false,
        actor_name: name,
        source: "mcp_agent".into(),
        agent_key_id: None,
        policy: AgentPolicy::from_str_safe(&policy_str),
        auto_limit_irt: auto_limit,
    }
}

pub fn handle_mcp_request(engine: &LedgerEngine, actor: &ActorContext, req: &Value) -> Option<Value> {
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let id = req.get("id").cloned();

    // JSON-RPC notifications have no id
    if method.starts_with("notifications/") && id.is_none() {
        return None;
    }

    let id_val = id.unwrap_or(Value::Null);
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {
                "tools": { "listChanged": false },
                "resources": { "subscribe": false, "listChanged": false },
                "prompts": { "listChanged": false }
            },
            "serverInfo": {
                "name": "nero-hesab",
                "version": env!("CARGO_PKG_VERSION")
            }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => {
            let tools: Vec<Value> = list_tools()
                .into_iter()
                .map(|t| {
                    json!({
                        "name": t.name,
                        "description": t.description,
                        "inputSchema": t.input_schema
                    })
                })
                .collect();
            Ok(json!({ "tools": tools }))
        }
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match execute_tool(engine, actor, name, args) {
                Ok(val) => Ok(json!({
                    "content": [{
                        "type": "text",
                        "text": serde_json::to_string_pretty(&val).unwrap_or_else(|_| val.to_string())
                    }],
                    "isError": false
                })),
                Err(err) => Ok(json!({
                    "content": [{
                        "type": "text",
                        "text": format!("Error: {}", err)
                    }],
                    "isError": true
                })),
            }
        }
        "resources/list" => {
            let resources: Vec<Value> = list_resources()
                .into_iter()
                .map(|r| {
                    json!({
                        "uri": r.uri,
                        "name": r.name,
                        "description": r.description,
                        "mimeType": r.mime_type
                    })
                })
                .collect();
            Ok(json!({ "resources": resources }))
        }
        "resources/read" => {
            let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
            match read_resource(engine, uri) {
                Ok(val) => Ok(json!({
                    "contents": [{
                        "uri": uri,
                        "mimeType": "application/json",
                        "text": serde_json::to_string_pretty(&val).unwrap_or_else(|_| val.to_string())
                    }]
                })),
                Err(e) => Err((-32602, e.to_string())),
            }
        }
        "prompts/list" => {
            let prompts: Vec<Value> = list_prompts()
                .into_iter()
                .map(|p| json!({ "name": p.name, "description": p.description }))
                .collect();
            Ok(json!({ "prompts": prompts }))
        }
        "prompts/get" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            get_prompt_messages(name).map_err(|e| (-32602, e.to_string()))
        }
        other => Err((-32601, format!("Method not found: {}", other))),
    };

    Some(match result {
        Ok(res) => json!({ "jsonrpc": "2.0", "id": id_val, "result": res }),
        Err((code, msg)) => json!({ "jsonrpc": "2.0", "id": id_val, "error": { "code": code, "message": msg } }),
    })
}
