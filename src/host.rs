//! Host layer: the Peckboard host functions this plugin calls, through the
//! component SDK (`peckboard_plugin_sdk::host`).
//!
//! Every host function is JSON in / JSON out; the SDK turns a capability
//! denial (`"denied: …"`), a failed operation or an `{"error": …}` reply into
//! `Err(String)`, so tool code can use `?`.
//!
//! On `wasm32` each [`HostFn`] is a component import of the interface its
//! capability names (`manifest.json` `capabilities`). On a native target
//! (`cargo test`) the SDK routes the same calls to the handler installed
//! with `peckboard_plugin_sdk::host::mock::set`; tests install [`fake`].

use peckboard_plugin_sdk::host;

/// Which host function a [`call_host`] targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostFn {
    InterruptSession,
    TerminateAgent,
    ClearSession,
    /// Switch an existing session's model from its next turn.
    SetSessionModel,
    SendMessage,
    /// Read another session's event tail (cross-folder gated like the
    /// mutating actions).
    ReadSessionEvents,
    ListSessions,
    CallerScope,
    AskUser,
    GetAnswer,
    StorePut,
    StoreGet,
    StoreList,
    StoreDelete,
    /// Atomic put-if-absent: the cross-instance lease behind
    /// `state::try_with_engine_lock`.
    StorePutIfAbsent,
    // Orchestrator surface: unattended control + pickers.
    OrchestrateSend,
    OrchestrateCreateSession,
    OrchestrateSetPrompt,
    OrchestrateSessionState,
    /// Stop a session's agent, transcript kept; the orchestrator delete
    /// stops its brain through this.
    OrchestrateTerminate,
    CreateSession,
    ListFolders,
    ListModels,
}

/// Test-side view of the table: the fake host receives calls by these names.
#[cfg(test)]
impl HostFn {
    /// The SDK / contract name (today's `peckboard_*` host function without
    /// the prefix).
    pub fn name(self) -> &'static str {
        match self {
            HostFn::InterruptSession => "interrupt_session",
            HostFn::TerminateAgent => "terminate_agent",
            HostFn::ClearSession => "clear_session",
            HostFn::SetSessionModel => "set_session_model",
            HostFn::SendMessage => "send_message",
            HostFn::ReadSessionEvents => "read_session_events",
            HostFn::ListSessions => "list_all_sessions",
            HostFn::CallerScope => "caller_scope",
            HostFn::AskUser => "ask_user",
            HostFn::GetAnswer => "get_answer",
            HostFn::StorePut => "store_put",
            HostFn::StoreGet => "store_get",
            HostFn::StoreList => "store_list",
            HostFn::StoreDelete => "store_delete",
            HostFn::StorePutIfAbsent => "store_put_if_absent",
            HostFn::OrchestrateSend => "orchestrate_send",
            HostFn::OrchestrateCreateSession => "orchestrate_create_session",
            HostFn::OrchestrateSetPrompt => "orchestrate_set_prompt",
            HostFn::OrchestrateSessionState => "orchestrate_session_state",
            HostFn::OrchestrateTerminate => "orchestrate_terminate",
            HostFn::CreateSession => "create_session",
            HostFn::ListFolders => "list_folders",
            HostFn::ListModels => "list_models",
        }
    }

    /// Every variant (tests: name table vs. the SDK contract).
    #[cfg(test)]
    pub const ALL: &'static [HostFn] = &[
        HostFn::InterruptSession,
        HostFn::TerminateAgent,
        HostFn::ClearSession,
        HostFn::SetSessionModel,
        HostFn::SendMessage,
        HostFn::ReadSessionEvents,
        HostFn::ListSessions,
        HostFn::CallerScope,
        HostFn::AskUser,
        HostFn::GetAnswer,
        HostFn::StorePut,
        HostFn::StoreGet,
        HostFn::StoreList,
        HostFn::StoreDelete,
        HostFn::StorePutIfAbsent,
        HostFn::OrchestrateSend,
        HostFn::OrchestrateCreateSession,
        HostFn::OrchestrateSetPrompt,
        HostFn::OrchestrateSessionState,
        HostFn::OrchestrateTerminate,
        HostFn::CreateSession,
        HostFn::ListFolders,
        HostFn::ListModels,
    ];
}

/// Invoke a host function with a JSON value and return its parsed JSON
/// reply; a denial, a failure or an `{"error": …}` reply is `Err(String)`.
pub fn call_host(which: HostFn, input: &serde_json::Value) -> Result<serde_json::Value, String> {
    #[cfg(test)]
    fake::ensure_installed();
    match which {
        HostFn::InterruptSession => host::interrupt_session(input),
        HostFn::TerminateAgent => host::terminate_agent(input),
        HostFn::ClearSession => host::clear_session(input),
        HostFn::SetSessionModel => host::set_session_model(input),
        HostFn::ReadSessionEvents => host::read_session_events(input),
        HostFn::SendMessage => host::send_message(input),
        HostFn::ListSessions => host::list_all_sessions(input),
        HostFn::CallerScope => host::caller_scope(input),
        HostFn::AskUser => host::ask_user(input),
        HostFn::GetAnswer => host::get_answer(input),
        HostFn::StorePut => host::store_put(input),
        HostFn::StoreGet => host::store_get(input),
        HostFn::StoreList => host::store_list(input),
        HostFn::StoreDelete => host::store_delete(input),
        HostFn::StorePutIfAbsent => host::store_put_if_absent(input),
        HostFn::OrchestrateSend => host::orchestrate_send(input),
        HostFn::OrchestrateCreateSession => host::orchestrate_create_session(input),
        HostFn::OrchestrateSetPrompt => host::orchestrate_set_prompt(input),
        HostFn::OrchestrateSessionState => host::orchestrate_session_state(input),
        HostFn::OrchestrateTerminate => host::orchestrate_terminate(input),
        HostFn::CreateSession => host::create_session(input),
        HostFn::ListFolders => host::list_folders(input),
        HostFn::ListModels => host::list_models(input),
    }
}

/// Random 32 bits from the host (`wasi:random/random` on `wasm32-wasip2`),
/// different in every instance of the pool. Used to keep identifiers made
/// by concurrent instances apart. Falls back to 0 if no entropy is
/// available (never on a supported host).
pub fn random_u32() -> u32 {
    let mut b = [0u8; 4];
    let _ = getrandom::fill(&mut b);
    u32::from_le_bytes(b)
}

/// In-memory stand-in for the host, per test thread, installed as the SDK's
/// native mock handler ([`fake::ensure_installed`], called by [`call_host`]):
/// calls arrive by their SDK name, as they would cross the component
/// boundary. Holds the document store, the caller scope, and `ask_user` /
/// `get_answer` (questions are recorded; a test answers one with
/// [`fake::answer`]). `orchestrate_terminate` calls are recorded
/// ([`fake::terminated`]) and can be made to fail ([`fake::fail_terminate`]);
/// any function can be denied as a narrower grant would
/// ([`fake::deny`]). Every other host call is an `{ok: true}` no-op.
#[cfg(test)]
pub mod fake {
    use std::cell::{Cell, RefCell};
    use std::collections::{BTreeMap, BTreeSet};

    use serde_json::{Value, json};

    use super::HostFn;

    thread_local! {
        static INSTALLED: Cell<bool> = const { Cell::new(false) };
        static STORE: RefCell<BTreeMap<(String, String), Value>> =
            const { RefCell::new(BTreeMap::new()) };
        static SCOPE: RefCell<Value> = RefCell::new(json!({}));
        /// token → (question, answer once answered).
        static QUESTIONS: RefCell<BTreeMap<String, (String, Option<String>)>> =
            const { RefCell::new(BTreeMap::new()) };
        /// Session ids `orchestrate_terminate` was called on.
        static TERMINATED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        static FAIL_TERMINATE: RefCell<bool> = const { RefCell::new(false) };
        static SESSIONS: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
        /// SDK names of host functions answered with a denial.
        static DENIED: RefCell<BTreeSet<String>> = const { RefCell::new(BTreeSet::new()) };
        /// Every call as (SDK name, input), in order.
        static CALLS: RefCell<Vec<(String, Value)>> = const { RefCell::new(Vec::new()) };
    }

    /// Install the fake as this thread's SDK mock handler (once per thread).
    pub fn ensure_installed() {
        if INSTALLED.with(|i| i.replace(true)) {
            return;
        }
        peckboard_plugin_sdk::host::mock::set(|name, input| {
            let input: Value = if input.is_empty() {
                Value::Null
            } else {
                serde_json::from_str(input).map_err(|e| format!("bad input JSON: {e}"))?
            };
            CALLS.with(|c| c.borrow_mut().push((name.to_string(), input.clone())));
            if DENIED.with(|d| d.borrow().contains(name)) {
                return Err(format!("denied: host function '{name}' is not granted"));
            }
            let which = HostFn::ALL
                .iter()
                .copied()
                .find(|h| h.name() == name)
                .ok_or_else(|| format!("fake host: unexpected host function '{name}'"))?;
            call(which, &input).map(|v| v.to_string())
        });
    }

    /// Answer calls to the host function `name` (SDK name) with a denial.
    pub fn deny(name: &str) {
        DENIED.with(|d| d.borrow_mut().insert(name.to_string()));
    }

    /// SDK names of every host call made on this thread so far.
    pub fn call_names() -> Vec<String> {
        CALLS.with(|c| c.borrow().iter().map(|(n, _)| n.clone()).collect())
    }

    pub fn set_caller(session_id: &str, folder_id: &str) {
        SCOPE.with(|s| {
            *s.borrow_mut() = json!({ "session_id": session_id, "folder_id": folder_id })
        });
    }

    pub fn terminated() -> Vec<String> {
        TERMINATED.with(|t| t.borrow().clone())
    }

    /// Make `session_id` visible to `ListSessions` (the lookup the
    /// cross-folder gate does on its target).
    pub fn add_session(session_id: &str, name: &str, folder_id: &str) {
        SESSIONS.with(|s| {
            s.borrow_mut()
                .push(json!({ "session_id": session_id, "name": name, "folder_id": folder_id }))
        });
    }

    /// Drop a question as if it never reached the session (cleared / lost).
    pub fn forget_question(token: &str) {
        QUESTIONS.with(|q| q.borrow_mut().remove(token));
    }

    pub fn fail_terminate(fail: bool) {
        FAIL_TERMINATE.with(|f| *f.borrow_mut() = fail);
    }

    /// The (token, question) pairs asked so far that have no answer yet.
    pub fn open_questions() -> Vec<(String, String)> {
        QUESTIONS.with(|q| {
            q.borrow()
                .iter()
                .filter(|(_, (_, a))| a.is_none())
                .map(|(t, (qs, _))| (t.clone(), qs.clone()))
                .collect()
        })
    }

    pub fn answer(token: &str, answer: &str) {
        QUESTIONS.with(|q| {
            if let Some(entry) = q.borrow_mut().get_mut(token) {
                entry.1 = Some(answer.to_string());
            }
        });
    }

    fn key(input: &Value) -> (String, String) {
        let s = |k: &str| {
            input
                .get(k)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        };
        (s("collection"), s("key"))
    }

    pub fn call(which: HostFn, input: &Value) -> Result<Value, String> {
        Ok(match which {
            HostFn::StorePut => {
                STORE.with(|s| s.borrow_mut().insert(key(input), input["data"].clone()));
                json!({ "ok": true })
            }
            HostFn::StorePutIfAbsent => {
                let acquired = STORE.with(|s| match s.borrow_mut().entry(key(input)) {
                    std::collections::btree_map::Entry::Vacant(e) => {
                        e.insert(input["data"].clone());
                        true
                    }
                    std::collections::btree_map::Entry::Occupied(_) => false,
                });
                json!({ "acquired": acquired })
            }
            HostFn::StoreGet => {
                let v = STORE.with(|s| s.borrow().get(&key(input)).cloned());
                json!({ "value": v })
            }
            HostFn::StoreDelete => {
                STORE.with(|s| s.borrow_mut().remove(&key(input)));
                json!({ "ok": true })
            }
            HostFn::StoreList => {
                let coll = key(input).0;
                let items: Vec<Value> = STORE.with(|s| {
                    s.borrow()
                        .iter()
                        .filter(|((c, _), _)| *c == coll)
                        .map(|((_, k), v)| json!({ "key": k, "value": v }))
                        .collect()
                });
                json!({ "items": items })
            }
            HostFn::CallerScope => SCOPE.with(|s| s.borrow().clone()),
            HostFn::AskUser => {
                let token = input["token"].as_str().unwrap_or("").to_string();
                let question = input["question"].as_str().unwrap_or("").to_string();
                QUESTIONS.with(|q| q.borrow_mut().insert(token, (question, None)));
                json!({ "ok": true })
            }
            HostFn::GetAnswer => {
                let token = input["token"].as_str().unwrap_or("");
                match QUESTIONS.with(|q| q.borrow().get(token).cloned()) {
                    None => json!({ "status": "unknown" }),
                    Some((_, None)) => json!({ "status": "pending" }),
                    Some((_, Some(a))) => {
                        json!({ "status": "answered", "answer": a, "rejected": false })
                    }
                }
            }
            HostFn::ListSessions => {
                let sessions = SESSIONS.with(|s| s.borrow().clone());
                json!({ "sessions": sessions })
            }
            HostFn::OrchestrateTerminate => {
                if FAIL_TERMINATE.with(|f| *f.borrow()) {
                    return Err("live control unavailable".into());
                }
                let sid = input["session_id"].as_str().unwrap_or("").to_string();
                TERMINATED.with(|t| t.borrow_mut().push(sid));
                json!({ "ok": true })
            }
            _ => json!({ "ok": true }),
        })
    }
}
