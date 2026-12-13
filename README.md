# Peckboard Session-Control Plugin

A Peckboard plugin (WebAssembly component, Rust SDK) with two surfaces:

1. **Session control** — let one session take control of another: interrupt
   it, terminate its agent, clear it, send it messages or images. Served to
   agents as MCP tools via the `mcp.tool.invoke` hook.
2. **Orchestrators** (0.4.0) — goal-driven configs that autonomously drive
   requirements to completion through a dedicated "brain" session, managed
   from a global **Orchestrators** sidebar page.

## Orchestrators

An orchestrator holds a **goal** (the requirements), a trigger prompt
template, and triggers: an every-N-minutes schedule, watched sessions (fire
when one goes idle via `session.agent.ended`), and an autonomy **watchdog**
that re-engages the brain while the goal is not done. Fires deliver the
rendered prompt to the brain session (created lazily in the configured
folder with a standing system prompt carrying the goal, its powers, and the
enforced standards — development, testing, UX / ui-gauge, plus custom
rules).

Brain-facing tools: `create_session` (capped, auto-watched, optional hat),
`assign_hat` (a named scope of responsibility written into a session's
system prompt), `watch_session` / `unwatch_session`,
`list_managed_sessions`, `update_goal_status` (state, percent, note, and a
required `eta_minutes` estimate for the whole goal; `done` stops the
watchdog), and `orchestrator_report` (activity feed entry).

Guards: hourly fire cap (skips fires until the window frees up),
per-orchestrator cooldown, busy-coalescing of triggers, consecutive-failure
backoff (timed retry), and a global Pause-all kill switch. The engine never
pauses or disables an orchestrator on its own. The page shows per-orchestrator action
and a global Pause-all kill switch. The page shows per-orchestrator action
counts, fires, pending triggers, goal progress + ETA with drift, the
activity feed, managed sessions with hats, a dry-run prompt preview, and
Run now.

Engine timing rides the core `timer.tick` hook (~30s); "now" is always
host-supplied (the stored engine clock).

## Tools

| Tool                | What it does                                                                                                |
| ------------------- | ----------------------------------------------------------------------------------------------------------- |
| `interrupt_session` | Stop the target's in-flight turn (cancel the current run); history kept.                                    |
| `terminate_agent`   | Kill the target's long-lived agent process; next message starts fresh.                                      |
| `clear_session`     | Wipe the target's events, todos, and attachments and reset its conversation. **Destructive.**               |
| `send_message`      | Deliver a text message to the target and resume it.                                                         |
| `send_image`        | Deliver a base64 image (with optional caption) to the target as an attachment.                              |
| `find_session`      | List sessions across every folder/project (no boundary) to resolve a target id; optional substring `query`. |

| `orchestrator_list` | Read-only summary of every orchestrator (state, goal status, model, brain session, counts). |
| `orchestrator_get` | Read-only full record of one orchestrator. |
| `orchestrator_create` | Create an orchestrator (the page's New-form fields and defaults; `folder_id` defaults to the caller's). **Asks the user.** |
| `orchestrator_update` | Partial update. Widening changes (goal, prompt, model, folder, watch lists, enable, resume, raising a cap) and any edit by another orchestrator's brain **ask the user**; narrowing ones apply immediately. |
| `orchestrator_delete` | Delete an orchestrator, as the page's Delete does: also stops its brain session's agent (session + transcript kept; result reports `brain_stopped` / `brain_stop_error`, a failed stop never blocks the delete). **Destructive; asks the user.** |
Every mutating action takes a `session_id`. Discover ids with this plugin's own
`find_session` tool, or the core `list_sessions` / `search_sessions` MCP tools.

The `orchestrator_*` tools share the page's create/update/delete code. Their
approval prompt offers _Approve once_ / _Deny_ only — no standing grant — and
returns `status: awaiting_approval` until answered; re-call with the SAME
arguments to apply (changed arguments ask afresh).

## Boundary

| Target                    | Behavior                                                                            |
| ------------------------- | ----------------------------------------------------------------------------------- |
| Same folder as the caller | Act immediately                                                                     |
| Other folder              | Ask the user: **Approve once** / **Approve always** / **Deny**                      |
| After Always              | This controlling session may act on any foreign-folder session without asking again |

A cross-folder call returns `status: awaiting_approval` while the prompt is
open. After **Deny** the next call returns `status: denied` once; the call
after that asks afresh. A pending ask whose prompt is gone (session cleared)
asks again instead of waiting forever.
| `find_session` | Always folder-blind (discovery only; no prompt) |

Peckboard core enforces the same Always/Once grants on the host functions, so
skipping the ask path cannot bypass the gate. Always grants are stored in this
plugin's document store (`cross_folder_always`); there is no Settings revoke UI
yet — clear plugin data or remove the grant keys to reset.

Upgrading to 0.3.0 adds the `ask_user` and `data_store` permissions, so
Upgrading to 0.4.0 adds hooks (`timer.tick`, `session.agent.ended`,
`session.message.before`, `http.request.before`, `http.request.authed`) and
permissions, so Peckboard will re-prompt for plugin approval.

Upgrading to 1.0.0 (component runtime) replaces the old permissions with
the capabilities below; Peckboard asks for consent again.

## Capabilities

Declared in `manifest.json` (embedded in the component by `peck-plugin pack`):

| Capability             | Why                                                                                                                                                           |
| ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `store`                | Orchestrator records, activity feeds, grants, the engine lease (`store_put_if_absent`).                                                                       |
| `sessions-read`        | `find_session` / target lookup (`list_all_sessions`), `read_session` (`read_session_events`); payloads of `session.agent.ended` and `session.message.before`. |
| `sessions-control`     | `interrupt_session`, `terminate_agent`, `clear_session`, `set_session_model`, `send_message`, `send_image`.                                                   |
| `sessions-orchestrate` | Unattended fire path: send / create / set prompt / session state / terminate from lifecycle hooks (folder-blind).                                             |
| `sessions-write`       | The caller-scoped `create_session` tool.                                                                                                                      |
| `questions`            | Approval prompts (`ask_user` / `get_answer`).                                                                                                                 |
| `models`               | The model picker on the page.                                                                                                                                 |
| `projects`             | The folder picker on the page.                                                                                                                                |
| `user-authority`       | The authed Orchestrators page routes.                                                                                                                         |

Declarations: 20 MCP tools, the Orchestrators sidebar item, one public route
(`GET /plugin-api/v1/orchestrators`) and nine authed routes under
`/api/plugin-ui/session-control/`, hooks `mcp.tool.invoke`, `timer.tick`,
`session.agent.ended`, `session.message.before`, `http.request.before`,
`http.request.authed`; `concurrency` 4 (shared state is in the store, every
orchestrator write holds the engine lease).

## Build

```bash
PECK_PLUGIN=/path/to/peck-plugin ./build.sh
# → dist/session-control.wasm (packed and checked)
cargo test   # native unit tests; host calls go to the SDK mock
```

The plugin is embedded in Peckboard; it can also be installed from the
Plugins screen.
