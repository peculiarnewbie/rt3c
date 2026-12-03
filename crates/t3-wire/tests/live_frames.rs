//! Frames recorded from upstream's server (`tests/fixtures/capture.mjs`) decode into the generated
//! types and encode back to the same JSON.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use t3_wire::rpc::{self, Rpc};
use t3_wire::{Cause, Exit, FromServer};

fn frames(name: &str) -> (String, Vec<FromServer>) {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let file: Value = serde_json::from_str(&text).unwrap();
    let tag = file["tag"].as_str().unwrap().to_owned();
    let frames = serde_json::from_value(file["frames"].clone()).unwrap();
    (tag, frames)
}

/// Decodes `value` as `T`, encodes it again and checks nothing was lost or changed.
fn round_trip<T: Serialize + DeserializeOwned>(what: &str, value: &Value) -> T {
    let decoded: T = serde_json::from_value(value.clone())
        .unwrap_or_else(|e| panic!("{what} does not decode as {}: {e}", std::any::type_name::<T>()));
    let encoded = serde_json::to_value(&decoded).unwrap();
    let mut diffs = Vec::new();
    diff(what, value, &encoded, &mut diffs);
    assert!(diffs.is_empty(), "{what} changed in a round trip:\n{}", diffs.join("\n"));
    decoded
}

/// Differences between what the server sent and what we encode. Numbers compare by value
/// (`8` and `8.0` are the same number to the server).
fn diff(at: &str, want: &Value, got: &Value, out: &mut Vec<String>) {
    match (want, got) {
        (Value::Object(w), Value::Object(g)) => {
            for (k, wv) in w {
                match g.get(k) {
                    Some(gv) => diff(&format!("{at}.{k}"), wv, gv, out),
                    None => out.push(format!("{at}.{k}: dropped {wv}")),
                }
            }
            for k in g.keys().filter(|k| !w.contains_key(*k)) {
                out.push(format!("{at}.{k}: added {}", g[k]));
            }
        }
        (Value::Array(w), Value::Array(g)) if w.len() == g.len() => {
            for (i, (wv, gv)) in w.iter().zip(g).enumerate() {
                diff(&format!("{at}[{i}]"), wv, gv, out);
            }
        }
        (Value::Number(w), Value::Number(g)) if w.as_f64() == g.as_f64() => {}
        _ if want == got => {}
        _ => out.push(format!("{at}: sent {want}, re-encoded {got}")),
    }
}

/// Every frame of a fixture: chunks and successes as `R::Success`, failures as `R::Error`.
/// Returns the successes, in order.
fn check<R: Rpc>(name: &str) -> Vec<R::Success> {
    let (tag, frames) = frames(name);
    assert_eq!(tag, R::TAG, "{name} was recorded for another rpc");
    let mut successes = Vec::new();
    for (i, frame) in frames.iter().enumerate() {
        let at = format!("{name}#{i}");
        match frame {
            FromServer::Chunk { values, .. } => {
                assert!(R::STREAM, "{at}: a chunk for a unary rpc");
                for (j, v) in values.iter().enumerate() {
                    successes.push(round_trip::<R::Success>(&format!("{at}.values[{j}]"), v));
                }
            }
            FromServer::Exit { exit: Exit::Success { value }, .. } => {
                if !R::STREAM {
                    successes.push(round_trip::<R::Success>(&format!("{at}.value"), value));
                }
            }
            FromServer::Exit { exit: Exit::Failure { cause }, .. } => {
                for c in cause {
                    if let Cause::Fail { error } = c {
                        round_trip::<R::Error>(&format!("{at}.error"), error);
                    }
                }
            }
            other => panic!("{at}: unexpected {other:?}"),
        }
    }
    successes
}

#[test]
fn server_get_config() {
    let [config] = check::<rpc::ServerGetConfig>("server.getConfig").try_into().unwrap();
    assert_eq!(config.environment.orchestration_protocol_version, Some(2));
    assert!(!config.providers.is_empty());
}

#[test]
fn server_get_settings() {
    assert_eq!(check::<rpc::ServerGetSettings>("server.getSettings").len(), 1);
}

#[test]
fn server_probe() {
    assert_eq!(check::<rpc::ServerProbe>("server.probe").len(), 1);
}

#[test]
fn projects_ensure_scratch() {
    let [scratch] = check::<rpc::ProjectsEnsureScratch>("projects.ensureScratch").try_into().unwrap();
    assert!(!scratch.project_id.is_empty());
}

#[test]
fn orchestration_dispatch_command() {
    let [receipt] = check::<rpc::OrchestrationDispatchCommand>("orchestration.dispatchCommand").try_into().unwrap();
    assert!(receipt.sequence > 0);
}

#[test]
fn orchestration_subscribe_shell() {
    assert!(!check::<rpc::OrchestrationSubscribeShell>("orchestration.subscribeShell").is_empty());
}

#[test]
fn orchestration_subscribe_thread() {
    use t3_wire::types::OrchestrationV2ThreadStreamItem as Item;
    let items = check::<rpc::OrchestrationSubscribeThread>("orchestration.subscribeThread");
    let Some(Item::Snapshot(snapshot)) = items.first() else {
        panic!("a thread subscription starts with a snapshot: {items:?}")
    };
    assert_eq!(snapshot.projection.thread.title, "Fixture thread");
}

#[test]
fn subscribe_server_lifecycle() {
    assert!(!check::<rpc::SubscribeServerLifecycle>("subscribeServerLifecycle").is_empty());
}

#[test]
fn typed_failure() {
    check::<rpc::OrchestrationGetThreadProjection>("failure.getThreadProjection");
}

#[test]
fn rejected_payload_is_a_defect() {
    let (_, frames) = frames("failure.badPayload");
    let [FromServer::Exit { exit: Exit::Failure { cause }, .. }] = frames.as_slice() else {
        panic!("{frames:?}")
    };
    assert!(matches!(cause.as_slice(), [Cause::Die { .. }]));
}

/// The payloads `capture.mjs` sent, which the server accepted.
#[test]
fn sent_payloads() {
    round_trip::<<rpc::ServerGetConfig as Rpc>::Payload>("server.getConfig payload", &serde_json::json!({}));
    round_trip::<<rpc::OrchestrationSubscribeThread as Rpc>::Payload>(
        "orchestration.subscribeThread payload",
        &serde_json::json!({ "threadId": "00000000-0000-4000-8000-000000000006" }),
    );
    round_trip::<<rpc::OrchestrationDispatchCommand as Rpc>::Payload>(
        "thread.create",
        &serde_json::json!({
            "type": "thread.create",
            "createdBy": "user",
            "creationSource": "web",
            "commandId": "00000000-0000-4000-8000-000000000007",
            "threadId": "00000000-0000-4000-8000-000000000006",
            "projectId": "00000000-0000-4000-8000-000000000003",
            "title": "Fixture thread",
            "modelSelection": { "instanceId": "codex", "model": "gpt-5-codex" },
            "runtimeMode": "full-access",
            "interactionMode": "default",
            "branch": null,
            "worktreePath": null,
        }),
    );
}
