//! Peckboard session-control plugin (WebAssembly component, Rust SDK).
//!
//! Two surfaces:
//!
//! **Session control** (MCP tools via `mcp.tool.invoke`):
//! - **interrupt_session** / **terminate_agent** / **clear_session** /
//!   **set_session_model** / **send_message** / **send_image** — mutating actions.
//! - **find_session** — folder-blind discovery (no approval prompt).
//!
//! Same-folder targets run immediately. Cross-folder mutating actions ask the
//! user (*Approve once* / *Approve always* / *Deny*); Always is remembered for
//! that controlling session. The Peckboard host enforces the same grants so a
//! bypass cannot skip the gate.
//!
//! **Orchestrators** (0.4.0): goal-driven configs that autonomously drive
//! requirements to completion through a dedicated "brain" session. The engine
//! (`engine.rs`) fires on `timer.tick` schedules/watchdogs and on watched
//! sessions going idle (`session.agent.ended`); brains get extra tools
//! (`orch_tools.rs`: create_session, assign_hat, watch/unwatch,
//! list_managed_sessions, update_goal_status + ETA, orchestrator_report); the
//! management page (`page.rs`) is served from the global sidebar.
//!
//! **Orchestrator management** (0.5.0, `orch_admin.rs`): orchestrator_list /
//! _get / _create / _update / _delete for any session, sharing the page's
//! create/update/delete code. Create, delete, and widening updates ask the
//! user (*Approve once* / *Deny*).
//!
//! ## Plugin Interface
//!
//! A component of the world `peckboard:plugin@1.0.0`, built for
//! `wasm32-wasip2` and packed with `manifest.json` (hooks, MCP tools,
//! routes, sidebar item, capabilities) by `peck-plugin pack`:
//! - `setup` / `shutdown` — no-ops here.
//! - `handle(hook, payload)` — one hook delivery; returns a verdict.
//!
//! ## State
//!
//! The host runs up to `concurrency` (4) instances of this component at
//! once, each with its own memory. All shared state lives in the plugin's
//! store; every orchestrator read→modify→write holds the store lease of
//! `state::try_with_engine_lock`. Instance memory holds nothing but
//! per-call values (see `design/plugin-runtime/port-notes/session-control.md`).

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code, unused_imports))]

mod authorize;
mod control;
mod engine;
mod host;
#[cfg(test)]
mod manifest;
mod orch_admin;
mod orch_tools;
mod page;
mod state;
use peckboard_plugin_sdk::Verdict;

#[cfg(target_arch = "wasm32")]
mod entry {
    use peckboard_plugin_sdk::{Plugin, export_plugin};

    struct SessionControl;

    impl Plugin for SessionControl {
        fn handle(hook: String, payload: String) -> Result<String, String> {
            Ok(super::dispatch_hook(&hook, super::parse_payload(&payload)?))
        }
    }

    export_plugin!(SessionControl);
}

/// The hook payload as JSON; an empty payload is `null`.
fn parse_payload(payload: &str) -> Result<serde_json::Value, String> {
    if payload.trim().is_empty() {
        return Ok(serde_json::Value::Null);
    }
    serde_json::from_str(payload).map_err(|e| format!("invalid hook payload: {e}"))
}

/// Route one hook dispatch. Engine hooks are notifications — their errors
/// become an allow-with-error payload (verdicts on notifications are ignored
/// anyway) so a hiccup never cancels anything host-side.
fn dispatch_hook(hook: &str, payload: serde_json::Value) -> String {
    match hook {
        "mcp.tool.invoke" => handle_invoke(payload),
        "timer.tick" => notification(engine::on_timer_tick(payload)),
        "session.agent.ended" => notification(engine::on_agent_ended(payload)),
        "session.message.before" => {
            // Observed only (busy tracking) — never rewrite the message.
            let _ = engine::on_message_before(payload);
            skip()
        }
        "http.request.before" => match page::serve_public(payload) {
            Ok(resp) => allow(resp),
            Err(e) => cancel(&e),
        },
        "http.request.authed" => match page::serve_authed(payload) {
            Ok(resp) => allow(resp),
            Err(e) => cancel(&e),
        },
        _ => skip(),
    }
}

fn notification(result: Result<serde_json::Value, String>) -> String {
    match result {
        Ok(v) => allow(v),
        Err(e) => allow(serde_json::json!({ "ok": false, "error": e })),
    }
}

/// Dispatch an `mcp.tool.invoke` to the right tool. A tool's `Err` becomes a
/// `Verdict::Cancel` (surfaced to the worker as an MCP tool error); an unknown
/// tool is also a Cancel. Success is a `Verdict::Allow` carrying the value.
fn handle_invoke(payload: serde_json::Value) -> String {
    let tool = payload
        .get("tool")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let args = payload
        .get("arguments")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let target = args
        .get("session_id")
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let result: Result<serde_json::Value, String> = match tool.as_str() {
        "interrupt_session" => control::interrupt_session_tool(args),
        "terminate_agent" => control::terminate_agent_tool(args),
        "clear_session" => control::clear_session_tool(args),
        "set_session_model" => control::set_session_model_tool(args),
        "send_message" => control::send_message_tool(args),
        "send_image" => control::send_image_tool(args),
        "read_session" => control::read_session_tool(args),
        "find_session" => control::find_session_tool(args),
        "create_session" => orch_tools::create_session_tool(args),
        "assign_hat" => orch_tools::assign_hat_tool(args),
        "watch_session" => orch_tools::watch_session_tool(args, true),
        "unwatch_session" => orch_tools::watch_session_tool(args, false),
        "list_managed_sessions" => orch_tools::list_managed_sessions_tool(args),
        "update_goal_status" => orch_tools::update_goal_status_tool(args),
        "orchestrator_report" => orch_tools::orchestrator_report_tool(args),
        "orchestrator_list" => orch_admin::list_tool(args),
        "orchestrator_get" => orch_admin::get_tool(args),
        "orchestrator_create" => orch_admin::create_tool(args),
        "orchestrator_update" => orch_admin::update_tool(args),
        "orchestrator_delete" => orch_admin::delete_tool(args),
        other => return cancel(&format!("session-control does not provide tool '{other}'")),
    };

    match result {
        Ok(value) => {
            // Count control actions taken by an orchestrator brain toward its
            // action total + activity feed (the orchestrator tools log
            // themselves; approval-gate results — awaiting_approval /
            // denied — don't count as actions).
            let mutating = matches!(
                tool.as_str(),
                "interrupt_session"
                    | "terminate_agent"
                    | "clear_session"
                    | "set_session_model"
                    | "send_message"
                    | "send_image"
            );
            let gated = matches!(
                value.get("status").and_then(|s| s.as_str()),
                Some("awaiting_approval" | "denied")
            );
            if mutating && !gated {
                orch_tools::attribute_action(&tool, target.as_deref());
            }
            allow(value)
        }
        Err(reason) => cancel(&reason),
    }
}

fn allow(value: serde_json::Value) -> String {
    Verdict::allow_with(value).to_json()
}

fn cancel(reason: &str) -> String {
    Verdict::cancel(reason).to_json()
}

fn skip() -> String {
    Verdict::skip().to_json()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::fake;
    use serde_json::{Value, json};

    fn deliver(hook: &str, payload: Value) -> Value {
        let out = dispatch_hook(hook, parse_payload(&payload.to_string()).unwrap());
        serde_json::from_str(&out).unwrap()
    }

    #[test]
    fn payload_parsing() {
        assert_eq!(parse_payload("").unwrap(), Value::Null);
        assert_eq!(parse_payload("{\"a\":1}").unwrap()["a"], 1);
        assert!(
            parse_payload("{")
                .unwrap_err()
                .contains("invalid hook payload")
        );
    }

    #[test]
    fn verdict_wire_shape_is_unchanged() {
        assert_eq!(
            allow(json!({ "x": 1 })),
            r#"{"verdict":"allow","payload":{"x":1}}"#
        );
        assert_eq!(cancel("no"), r#"{"verdict":"cancel","reason":"no"}"#);
        assert_eq!(skip(), r#"{"verdict":"skip"}"#);
    }

    #[test]
    fn unknown_tool_and_hook() {
        let v = deliver(
            "mcp.tool.invoke",
            json!({ "tool": "nope", "arguments": {} }),
        );
        assert_eq!(v["verdict"], "cancel");
        assert!(v["reason"].as_str().unwrap().contains("'nope'"));
        assert_eq!(deliver("card.step.after", json!({}))["verdict"], "skip");
    }

    #[test]
    fn find_session_goes_through_the_sdk_host() {
        fake::add_session("s1", "Alpha", "f1");
        let v = deliver(
            "mcp.tool.invoke",
            json!({ "tool": "find_session", "arguments": { "query": "alpha" } }),
        );
        assert_eq!(v["verdict"], "allow", "{v}");
        assert!(fake::call_names().contains(&"list_all_sessions".to_string()));
    }

    /// A narrower grant (no `sessions-control`) surfaces as a tool error,
    /// never as a trap or an allow.
    #[test]
    fn denied_host_call_becomes_a_tool_error() {
        fake::set_caller("c1", "f1");
        fake::add_session("t1", "Target", "f1");
        fake::deny("interrupt_session");
        let v = deliver(
            "mcp.tool.invoke",
            json!({ "tool": "interrupt_session", "arguments": { "session_id": "t1" } }),
        );
        assert_eq!(v["verdict"], "cancel", "{v}");
        assert!(v["reason"].as_str().unwrap().starts_with("denied:"), "{v}");
    }

    #[test]
    fn notification_hooks_report_errors_in_an_allow() {
        fake::deny("store_get");
        fake::deny("store_list");
        let v = deliver("timer.tick", json!({ "now": "2026-12-13T10:00:00Z" }));
        assert_eq!(v["verdict"], "allow", "{v}");
        assert_eq!(
            deliver("session.message.before", json!({ "session_id": "s" }))["verdict"],
            "skip"
        );
    }

    #[test]
    fn page_routes_are_served() {
        let v = deliver(
            "http.request.before",
            json!({ "method": "GET", "path": page::PAGE_PATH }),
        );
        assert_eq!(v["payload"]["status"], 200, "{v}");
        let v = deliver(
            "http.request.authed",
            json!({ "method": "GET", "path": "/api/plugin-ui/session-control/orchestrators" }),
        );
        assert_eq!(v["payload"]["status"], 200, "{v}");
        let v = deliver(
            "http.request.authed",
            json!({ "method": "GET", "path": "/api/plugin-ui/session-control/pickers" }),
        );
        assert_eq!(v["payload"]["status"], 200, "{v}");
        assert!(fake::call_names().contains(&"list_models".to_string()));
    }
}
