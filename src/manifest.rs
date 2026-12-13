//! Tests of the static `manifest.json` (embedded by `peck-plugin pack`):
//! the declared surface matches what the code serves, and every host
//! function the code calls is covered by a requested capability.

use serde_json::Value;

use crate::host::HostFn;

const MANIFEST: &str = include_str!("../manifest.json");

fn manifest() -> Value {
    serde_json::from_str(MANIFEST).expect("manifest.json is JSON")
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

/// Capability that grants each host function (the plan's "Capability →
/// imports" table; `scope` is always allowed).
fn capability_of(f: HostFn) -> Option<&'static str> {
    use HostFn::*;
    match f {
        StorePut | StoreGet | StoreList | StoreDelete | StorePutIfAbsent => Some("store"),
        ReadSessionEvents | ListSessions => Some("sessions-read"),
        CreateSession => Some("sessions-write"),
        InterruptSession | TerminateAgent | ClearSession | SetSessionModel | SendMessage => {
            Some("sessions-control")
        }
        OrchestrateSend
        | OrchestrateCreateSession
        | OrchestrateSetPrompt
        | OrchestrateSessionState
        | OrchestrateTerminate => Some("sessions-orchestrate"),
        AskUser | GetAnswer => Some("questions"),
        ListFolders => Some("projects"),
        ListModels => Some("models"),
        CallerScope => None,
    }
}

#[test]
fn identity_and_pool() {
    let m = manifest();
    assert_eq!(m["id"], "session-control");
    assert_eq!(m["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(m["concurrency"], 4);
}

#[test]
fn hooks_are_the_ones_dispatched() {
    let hooks = strings(&manifest()["hooks"]);
    assert_eq!(
        hooks,
        [
            "mcp.tool.invoke",
            "timer.tick",
            "session.agent.ended",
            "session.message.before",
            "http.request.before",
            "http.request.authed",
        ]
    );
}

#[test]
fn every_host_function_is_in_the_contract_and_requested() {
    let caps = strings(&manifest()["capabilities"]);
    let sdk: Vec<&str> = peckboard_plugin_sdk::host::HOST_FUNCTIONS
        .iter()
        .map(|(n, _, _)| *n)
        .collect();
    for f in HostFn::ALL {
        assert!(
            sdk.contains(&f.name()),
            "{} is not a contract import",
            f.name()
        );
        let (_, iface, _) = peckboard_plugin_sdk::host::HOST_FUNCTIONS
            .iter()
            .find(|(n, _, _)| *n == f.name())
            .unwrap();
        if let Some(cap) = capability_of(*f) {
            assert_eq!(*iface, cap, "{} lives in interface {iface}", f.name());
            assert!(caps.iter().any(|c| c == cap), "{cap} not requested");
        }
    }
    // Nothing requested beyond what the code uses (+ user-authority for
    // the authed page routes).
    for cap in &caps {
        let used = HostFn::ALL.iter().any(|f| capability_of(*f) == Some(cap));
        assert!(
            used || cap == "user-authority",
            "{cap} requested but unused"
        );
    }
}

#[test]
fn twenty_tools_with_schemas() {
    let m = manifest();
    let tools = m["mcp_tools"].as_array().unwrap();
    assert_eq!(tools.len(), 20);
    for t in tools {
        assert!(!t["description"].as_str().unwrap().is_empty(), "{t}");
        assert_eq!(t["input_schema"]["type"], "object", "{t}");
    }
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    for t in [
        "interrupt_session",
        "terminate_agent",
        "clear_session",
        "set_session_model",
        "send_message",
        "send_image",
        "read_session",
        "find_session",
        "create_session",
        "assign_hat",
        "watch_session",
        "unwatch_session",
        "list_managed_sessions",
        "update_goal_status",
        "orchestrator_report",
        "orchestrator_list",
        "orchestrator_get",
        "orchestrator_create",
        "orchestrator_update",
        "orchestrator_delete",
    ] {
        assert!(names.contains(&t), "missing tool {t}");
    }
    // Every declared tool is dispatched (an unknown one would be a cancel
    // naming it).
    for name in names {
        let out = crate::dispatch_hook(
            "mcp.tool.invoke",
            serde_json::json!({ "tool": name, "arguments": {} }),
        );
        assert!(
            !out.contains("does not provide tool"),
            "{name} is declared but not dispatched"
        );
    }
}

#[test]
fn routes_and_sidebar_item() {
    let m = manifest();
    let public = m["routes"]["public"].as_array().unwrap();
    assert_eq!(public.len(), 1);
    assert_eq!(public[0]["path"], crate::page::PAGE_PATH);
    let authed = m["routes"]["authed"].as_array().unwrap();
    assert_eq!(authed.len(), 9);
    for r in authed {
        assert!(
            r["path"]
                .as_str()
                .unwrap()
                .starts_with("/api/plugin-ui/session-control/"),
            "{r}"
        );
    }
    let items = m["ui"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["kind"], "sidebar");
    assert_eq!(items[0]["path"], crate::page::PAGE_PATH);
    assert!(items[0]["icon"].as_str().unwrap().starts_with("<svg"));
}
