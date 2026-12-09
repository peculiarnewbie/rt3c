//! Frames recorded from upstream's server (`tests/fixtures/capture.mjs`) decode cleanly into
//! our hand-written lenient wire types, and outbound payloads serialize to the exact JSON the
//! server accepts.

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

fn decode<T: DeserializeOwned>(what: &str, value: &Value) -> T {
    serde_json::from_value(value.clone())
        .unwrap_or_else(|e| panic!("{what} does not decode as {}: {e}", std::any::type_name::<T>()))
}

fn round_trip<T: Serialize + DeserializeOwned>(what: &str, value: &Value) -> T {
    let decoded: T = decode(what, value);
    let encoded = serde_json::to_value(&decoded).unwrap();
    assert_eq!(value, &encoded, "{what} changed in round trip");
    decoded
}

/// Decodes every frame of a fixture: chunks and successes as `R::Success`, failures as `R::Error`.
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
                    successes.push(decode::<R::Success>(&format!("{at}.values[{j}]"), v));
                }
            }
            FromServer::Exit {
                exit: Exit::Success { value },
                ..
            } => {
                if !R::STREAM {
                    successes.push(decode::<R::Success>(&format!("{at}.value"), value));
                }
            }
            FromServer::Exit {
                exit: Exit::Failure { cause },
                ..
            } => {
                for c in cause {
                    if let Cause::Fail { error } = c {
                        decode::<R::Error>(&format!("{at}.error"), error);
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
    let [config] = check::<rpc::ServerGetConfig>("server.getConfig")
        .try_into()
        .unwrap();
    assert_eq!(config.environment.orchestration_protocol_version, Some(2));
    assert!(!config.providers.is_empty());
    assert!(config.providers.iter().any(|p| !p.models.is_empty()));
}

#[test]
fn server_get_settings() {
    assert_eq!(
        check::<rpc::ServerGetSettings>("server.getSettings").len(),
        1
    );
}

#[test]
fn server_probe() {
    assert_eq!(check::<rpc::ServerProbe>("server.probe").len(), 1);
}

#[test]
fn projects_ensure_scratch() {
    let [scratch] = check::<rpc::ProjectsEnsureScratch>("projects.ensureScratch")
        .try_into()
        .unwrap();
    assert!(!scratch.project_id.is_empty());
}

#[test]
fn orchestration_dispatch_command() {
    let [receipt] = check::<rpc::OrchestrationDispatchCommand>("orchestration.dispatchCommand")
        .try_into()
        .unwrap();
    assert!(receipt.sequence > 0);
}

#[test]
fn orchestration_subscribe_shell() {
    let items = check::<rpc::OrchestrationSubscribeShell>("orchestration.subscribeShell");
    assert!(!items.is_empty());
    assert!(items.iter().any(|item| matches!(
        item,
        t3_wire::types::OrchestrationV2ShellStreamItem::Snapshot(s) if !s.snapshot.threads.is_empty()
    )));
}

#[test]
fn orchestration_subscribe_thread() {
    use t3_wire::types::OrchestrationV2ThreadStreamItem as Item;
    let items = check::<rpc::OrchestrationSubscribeThread>("orchestration.subscribeThread");
    let Some(Item::Snapshot(snapshot)) = items.first() else {
        panic!("a thread subscription starts with a snapshot: {items:?}")
    };
    assert_eq!(snapshot.projection["thread"]["title"], "Fixture thread");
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
    let [
        FromServer::Exit {
            exit: Exit::Failure { cause },
            ..
        },
    ] = frames.as_slice()
    else {
        panic!("{frames:?}")
    };
    assert!(matches!(cause.as_slice(), [Cause::Die { .. }]));
}

/// The payloads `capture.mjs` sent, which the server accepted.
#[test]
fn sent_payloads() {
    round_trip::<<rpc::ServerGetConfig as Rpc>::Payload>(
        "server.getConfig payload",
        &serde_json::json!({}),
    );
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
