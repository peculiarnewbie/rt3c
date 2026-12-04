//! Thread detail projection: snapshots and live events through the generated wire types.

use serde_json::{Value, json};
use t3_kernel::{
    ApprovalDecision, ApprovalKind, FullAccessOverride, Model, Project, ProjectId, RequestId,
    TimelineItem, ToolAction, ToolSourceKind, TurnPatch, WorkIcon, WorkItemKind, WorkShape,
    WorkStatus, WorkTone, default_approval_options,
};
use t3_wire::types::OrchestrationV2ThreadStreamItem;

use super::apply_thread_item;

const THREAD: &str = "00000000-0000-4000-8000-000000000006";
const PROJECT: &str = "00000000-0000-4000-8000-000000000003";
const ROOT: &str = "/work/app";

fn fixture_snapshot() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../t3-wire/tests/fixtures/orchestration.subscribeThread.json"
    );
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    file["frames"][0]["values"][0].clone()
}

fn decode(value: Value) -> OrchestrationV2ThreadStreamItem {
    serde_json::from_value(value).expect("decodes as a thread stream item")
}

fn ts(second: u32) -> String {
    format!("2026-12-03T18:30:{second:02}.000Z")
}

/// A turn item with every base field; `extra` adds the type's own.
fn item(id: &str, ty: &str, ordinal: u32, run: &str, status: &str, extra: Value) -> Value {
    let mut v = json!({
        "id": id, "threadId": THREAD, "runId": run, "nodeId": null, "providerThreadId": null,
        "providerTurnId": null, "nativeItemRef": null, "parentItemId": null,
        "ordinal": ordinal, "status": status, "title": null, "startedAt": ts(ordinal),
        "completedAt": null, "updatedAt": ts(ordinal), "type": ty,
    });
    v.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    v
}

fn user(id: &str, ordinal: u32, run: &str, text: &str) -> Value {
    item(
        id,
        "user_message",
        ordinal,
        run,
        "completed",
        json!({
            "createdBy": "user", "creationSource": "web", "messageId": format!("m-{id}"),
            "inputIntent": "turn_start", "text": text, "attachments": [],
        }),
    )
}

fn assistant(id: &str, ordinal: u32, run: &str, extra: Value) -> Value {
    let mut fields = json!({ "messageId": format!("m-{id}"), "text": "", "streaming": false });
    fields
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    item(id, "assistant_message", ordinal, run, "completed", fields)
}

fn approval_item(id: &str, ordinal: u32, request: &str, status: &str) -> Value {
    item(
        id,
        "approval_request",
        ordinal,
        "run-1",
        status,
        json!({
            "requestId": request, "requestKind": "command", "prompt": "rm -rf build",
            "reason": "Clean the build folder", "fullAccessOverride": "ask_rule",
            "options": [
                { "decision": "decline", "label": "No" },
                { "decision": "accept", "label": "Yes" },
                { "decision": "acceptAlways", "label": "Always", "warning": "Applies to every thread" },
            ],
        }),
    )
}

fn request(id: &str, kind: &str, status: &str, second: u32, live: bool) -> Value {
    json!({
        "id": id, "nodeId": "node-1", "providerTurnId": null, "nativeRequestRef": null,
        "kind": kind, "status": status,
        "responseCapability": if live {
            json!({ "type": "live", "providerSessionId": "ps-1" })
        } else {
            json!({ "type": "not_resumable", "reason": "provider exited" })
        },
        "createdAt": ts(second), "resolvedAt": null,
    })
}

fn checkpoint(
    id: &str,
    scope: &str,
    run: Option<&str>,
    ordinal: Option<u32>,
    files: Value,
    second: u32,
) -> Value {
    json!({
        "id": id, "threadId": THREAD, "scopeId": scope, "runId": run, "nodeId": "node-1",
        "parentCheckpointId": null, "ordinalWithinScope": ordinal.unwrap_or(0),
        "appRunOrdinal": ordinal, "ref": format!("refs/t3/{id}"), "status": "ready",
        "files": files, "capturedAt": ts(second),
    })
}

fn rows(items: &[Value]) -> Value {
    items
        .iter()
        .enumerate()
        .map(|(position, item)| {
            json!({
                "position": position, "visibility": "local", "sourceThreadId": THREAD,
                "sourceItemId": item["id"], "item": item,
            })
        })
        .collect()
}

fn snapshot(patch: Value) -> OrchestrationV2ThreadStreamItem {
    let mut snap = fixture_snapshot();
    let projection = snap["projection"].as_object_mut().unwrap();
    projection.extend(patch.as_object().unwrap().clone());
    decode(snap)
}

fn event(ty: &str, payload: Value) -> OrchestrationV2ThreadStreamItem {
    decode(json!({
        "kind": "event", "sequence": 9,
        "event": {
            "id": "ev-1", "threadId": THREAD, "occurredAt": ts(59), "type": ty, "payload": payload,
        },
    }))
}

fn model() -> Model {
    let mut model = Model::default();
    model.projects.push(Project {
        id: ProjectId(PROJECT.into()),
        name: "app".into(),
        path: ROOT.into(),
    });
    model
}

fn conversation() -> Vec<Value> {
    vec![
        user("u1", 1, "run-1", "Clean up and run the tests"),
        item(
            "r1",
            "reasoning",
            2,
            "run-1",
            "completed",
            json!({ "text": "Looking at the tree", "streaming": false }),
        ),
        item(
            "c1",
            "command_execution",
            3,
            "run-1",
            "completed",
            json!({
                "input": "cargo test", "output": "test result: FAILED", "exitCode": 101,
            }),
        ),
        item(
            "d1",
            "dynamic_tool",
            4,
            "run-1",
            "completed",
            json!({
                "toolName": "Read", "input": { "file_path": "/work/app/src/lib.rs" }, "output": "fn main() {}",
            }),
        ),
        item(
            "f1",
            "file_change",
            5,
            "run-1",
            "completed",
            json!({
                "fileName": "/work/app/src/lib.rs", "additions": 3, "deletions": 1,
            }),
        ),
        assistant("a1", 6, "run-1", json!({ "textOmitted": true })),
        approval_item("ap1", 7, "req-1", "waiting"),
        item(
            "cp1",
            "checkpoint",
            8,
            "run-1",
            "completed",
            json!({
                "checkpointId": "cp-1", "scopeId": "scope-root", "files": [],
            }),
        ),
    ]
}

#[test]
fn the_recorded_empty_snapshot_clears_fixture_detail() {
    let mut model = t3_kernel::fixture::sample_model();
    apply_thread_item(&mut model, &decode(fixture_snapshot()));
    assert!(model.messages.is_empty());
    assert!(model.work_log.is_empty());
    assert!(model.approvals.is_empty());
    assert!(model.turn_diffs.is_empty());
}

#[test]
fn snapshot_projects_messages_and_work_in_timeline_order() {
    let mut model = model();
    apply_thread_item(
        &mut model,
        &snapshot(json!({
            "messages": [{
                "createdBy": "user", "creationSource": "web", "id": "m-a1", "threadId": THREAD,
                "runId": "run-1", "nodeId": null, "role": "assistant", "text": "Done: one test fails.",
                "attachments": [], "streaming": false, "createdAt": ts(6), "updatedAt": ts(6),
            }],
            "visibleTurnItems": rows(&conversation()),
        })),
    );

    let messages: Vec<(&str, &str)> = model
        .messages
        .iter()
        .map(|m| (m.id.as_str(), m.text.as_str()))
        .collect();
    // The assistant item omits its text; the snapshot's message has it.
    assert_eq!(
        messages,
        [
            ("m-u1", "Clean up and run the tests"),
            ("m-a1", "Done: one test fails.")
        ]
    );

    let ids: Vec<&str> = model.work_log.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(
        ids,
        ["r1", "c1", "d1", "f1", "ap1"],
        "checkpoints are not work rows"
    );
    let after: Vec<Option<&str>> = model
        .work_log
        .iter()
        .map(|e| e.after_message.as_deref())
        .collect();
    assert_eq!(
        after,
        [
            Some("m-u1"),
            Some("m-u1"),
            Some("m-u1"),
            Some("m-u1"),
            Some("m-a1")
        ]
    );

    let reasoning = &model.work_log[0];
    assert_eq!(reasoning.kind, WorkItemKind::Reasoning);
    assert_eq!(reasoning.tone, WorkTone::Thinking);
    assert_eq!(reasoning.icon, WorkIcon::Brain);
    assert_eq!(reasoning.detail.as_deref(), Some("Looking at the tree"));

    let command = &model.work_log[1];
    assert_eq!(command.kind, WorkItemKind::Command);
    assert_eq!(command.action, ToolAction::Command);
    assert_eq!(command.icon, WorkIcon::Terminal);
    assert_eq!(command.label, "cargo test");
    assert_eq!(command.command.as_deref(), Some("cargo test"));
    assert_eq!(command.detail.as_deref(), Some("test result: FAILED"));
    assert!(command.output_failed, "exit code 101");
    assert_eq!(command.run_id.as_deref(), Some("run-1"));
    assert_eq!(command.created_at_ms, t3_kernel_ms(3));

    let read = &model.work_log[2];
    assert_eq!(read.action, ToolAction::Read);
    assert_eq!(read.icon, WorkIcon::Eye);
    assert_eq!(read.read_files, ["src/lib.rs"]);
    assert_eq!(read.label, "Read src/lib.rs");
    assert_eq!(read.detail.as_deref(), Some("fn main() {}"));

    let edit = &model.work_log[3];
    assert_eq!(edit.action, ToolAction::Edit);
    assert_eq!(edit.icon, WorkIcon::SquarePen);
    assert_eq!(edit.changed_files, ["src/lib.rs"]);
    assert_eq!(edit.label, "src/lib.rs");

    let ask = &model.work_log[4];
    assert_eq!(ask.kind, WorkItemKind::ApprovalRequest);
    assert_eq!(ask.request, Some(RequestId("req-1".into())));
    assert_eq!(ask.icon, WorkIcon::MessageCircle);
    assert_eq!(ask.status, WorkStatus::Running);
}

fn t3_kernel_ms(second: u32) -> i64 {
    super::parse_iso_ms(&ts(second)).unwrap()
}

#[test]
fn snapshot_projects_pending_approvals_from_runtime_requests() {
    let mut model = model();
    apply_thread_item(
        &mut model,
        &snapshot(json!({
            "turnItems": [approval_item("ap1", 7, "req-1", "waiting")],
            "runtimeRequests": [
                request("req-2", "file-read", "pending", 40, false),
                request("req-1", "command", "pending", 30, true),
                request("req-0", "command", "resolved", 10, true),
                request("req-q", "user_input", "pending", 20, true),
            ],
        })),
    );
    let ids: Vec<&str> = model
        .approvals
        .iter()
        .map(|a| a.request.0.as_str())
        .collect();
    assert_eq!(
        ids,
        ["req-1", "req-2"],
        "pending approvals only, oldest first"
    );

    let first = &model.approvals[0];
    assert_eq!(first.kind, ApprovalKind::Command);
    assert_eq!(first.detail.as_deref(), Some("rm -rf build"));
    assert_eq!(first.reason.as_deref(), Some("Clean the build folder"));
    assert_eq!(
        first.full_access_override,
        Some(FullAccessOverride::AskRule)
    );
    assert!(first.can_respond);
    assert_eq!(first.created_at_ms, t3_kernel_ms(30));
    let options: Vec<(ApprovalDecision, &str, Option<&str>)> = first
        .options
        .iter()
        .map(|o| (o.decision, o.label.as_str(), o.warning.as_deref()))
        .collect();
    assert_eq!(
        options,
        [
            (ApprovalDecision::Decline, "No", None),
            (ApprovalDecision::Accept, "Yes", None),
            (
                ApprovalDecision::AcceptAlways,
                "Always",
                Some("Applies to every thread")
            ),
        ]
    );

    let second = &model.approvals[1];
    assert_eq!(second.kind, ApprovalKind::FileRead);
    assert!(!second.can_respond, "not_resumable");
    assert_eq!(second.detail, None);
    assert_eq!(second.options, default_approval_options());
}

#[test]
fn snapshot_projects_turn_diffs_newest_first() {
    let file =
        json!([{ "path": "src/lib.rs", "kind": "modified", "additions": 3, "deletions": 1 }]);
    let mut model = model();
    apply_thread_item(
        &mut model,
        &snapshot(json!({
            "checkpointScopes": [{
                "id": "scope-repo", "threadId": THREAD, "runId": null, "nodeId": "node-1",
                "parentScopeId": "scope-root", "providerThreadId": null, "kind": "manual",
                "ordinalWithinParent": 0, "advancesAppRunCount": false, "cwd": "/work/app/vendor",
                "repositoryPath": "vendor", "createdAt": ts(0),
            }],
            "checkpoints": [
                checkpoint("cp-0", "scope-root", None, None, json!([]), 0),
                checkpoint("cp-1", "scope-root", Some("run-1"), Some(1), file.clone(), 10),
                checkpoint("cp-2", "scope-root", Some("run-2"), Some(2), json!([]), 20),
                checkpoint("cp-r", "scope-repo", Some("run-2"), Some(2), file, 21),
            ],
        })),
    );
    let turns: Vec<(&str, u32)> = model
        .turn_diffs
        .iter()
        .map(|d| (d.run.0.as_str(), d.turn_count))
        .collect();
    assert_eq!(turns, [("run-2", 2), ("run-1", 1)]);
    assert_eq!(model.turn_diffs[0].completed_at_ms, t3_kernel_ms(20));
    assert_eq!(
        model.turn_diffs[0].patch,
        TurnPatch::Loaded {
            files: vec![],
            truncated: false
        },
        "a ready checkpoint with no files changed nothing"
    );
    assert_eq!(model.turn_diffs[1].patch, TurnPatch::Loading);

    // A fetched patch survives the next snapshot while its checkpoint is the same capture.
    model.turn_diffs[1].patch = TurnPatch::from_diff("");
    apply_thread_item(
        &mut model,
        &snapshot(json!({
            "checkpoints": [checkpoint("cp-1", "scope-root", Some("run-1"), Some(1), json!([{
                "path": "src/lib.rs", "kind": "modified", "additions": 3, "deletions": 1,
            }]), 10)],
        })),
    );
    assert_eq!(model.turn_diffs[0].patch, TurnPatch::from_diff(""));
}

#[test]
fn live_events_stream_messages_and_work() {
    let mut model = model();
    model.threads.push(t3_kernel::fixture::thread(
        THREAD,
        PROJECT,
        "Fixture thread",
        t3_kernel::ThreadStatus::Idle,
        0,
    ));
    apply_thread_item(
        &mut model,
        &snapshot(json!({ "visibleTurnItems": rows(&[user("u1", 1, "run-1", "Go")]) })),
    );

    let running = item(
        "c1",
        "command_execution",
        2,
        "run-1",
        "running",
        json!({ "input": "npm test" }),
    );
    apply_thread_item(&mut model, &event("turn-item.updated", running));
    assert_eq!(model.work_log.len(), 1);
    assert_eq!(model.work_log[0].status, WorkStatus::Running);
    assert_eq!(model.work_log[0].after_message.as_deref(), Some("m-u1"));
    let rows = model.timeline();
    assert!(matches!(&rows[1], TimelineItem::Work(g) if matches!(g.shape, WorkShape::Live { .. })));

    // The assistant's message arrives, then its item without the repeated text.
    apply_thread_item(
        &mut model,
        &event(
            "message.updated",
            json!({
                "createdBy": "agent", "creationSource": "provider", "id": "m-a1", "threadId": THREAD,
                "runId": "run-1", "nodeId": null, "role": "assistant", "text": "All green.",
                "attachments": [], "streaming": true, "createdAt": ts(3), "updatedAt": ts(3),
            }),
        ),
    );
    apply_thread_item(
        &mut model,
        &event(
            "turn-item.updated",
            assistant("a1", 3, "run-1", json!({ "textOmitted": true })),
        ),
    );
    assert_eq!(model.messages.len(), 2);
    assert_eq!(model.messages[1].text, "All green.");

    // The command finishes after the message: it keeps its place before it.
    let done = item(
        "c1",
        "command_execution",
        2,
        "run-1",
        "completed",
        json!({
            "input": "npm test", "output": "ok", "exitCode": 0,
        }),
    );
    apply_thread_item(&mut model, &event("turn-item.updated", done));
    assert_eq!(model.work_log.len(), 1);
    assert_eq!(model.work_log[0].status, WorkStatus::Completed);
    assert_eq!(model.work_log[0].after_message.as_deref(), Some("m-u1"));
    assert_eq!(model.work_log[0].detail.as_deref(), Some("ok"));
    assert!(!model.work_log[0].output_failed);

    // A new item goes after the latest message.
    let search = item(
        "s1",
        "web_search",
        4,
        "run-1",
        "completed",
        json!({ "patterns": ["rust serde"] }),
    );
    apply_thread_item(&mut model, &event("turn-item.updated", search));
    let search = &model.work_log[1];
    assert_eq!(search.after_message.as_deref(), Some("m-a1"));
    assert_eq!(search.action, ToolAction::Search);
    assert_eq!(search.icon, WorkIcon::Globe);
    assert_eq!(search.label, "rust serde");
}

#[test]
fn live_approvals_follow_their_request_in_either_order() {
    // The item first, then its request.
    let mut model = model();
    apply_thread_item(
        &mut model,
        &event(
            "turn-item.updated",
            approval_item("ap1", 7, "req-1", "waiting"),
        ),
    );
    assert_eq!(model.approvals.len(), 1);
    assert_eq!(model.approvals[0].detail.as_deref(), Some("rm -rf build"));
    apply_thread_item(
        &mut model,
        &event(
            "runtime-request.updated",
            request("req-1", "command", "pending", 30, false),
        ),
    );
    assert_eq!(model.approvals.len(), 1);
    assert!(!model.approvals[0].can_respond);
    assert_eq!(
        model.approvals[0].reason.as_deref(),
        Some("Clean the build folder")
    );

    // Answered: the request resolves, the approval goes, the work row stays.
    apply_thread_item(
        &mut model,
        &event(
            "runtime-request.updated",
            request("req-1", "command", "resolved", 30, true),
        ),
    );
    assert!(model.approvals.is_empty());
    apply_thread_item(
        &mut model,
        &event(
            "turn-item.updated",
            approval_item("ap1", 7, "req-1", "completed"),
        ),
    );
    assert!(
        model.approvals.is_empty(),
        "a finished item does not bring it back"
    );
    assert_eq!(model.work_log.len(), 1);

    // The request first, then its item.
    let mut model = self::model();
    apply_thread_item(
        &mut model,
        &event(
            "runtime-request.updated",
            request("req-2", "mcp-elicitation", "pending", 31, true),
        ),
    );
    assert_eq!(model.approvals[0].kind, ApprovalKind::AppAccess);
    assert_eq!(model.approvals[0].detail, None);
    assert_eq!(model.approvals[0].options, default_approval_options());
    apply_thread_item(
        &mut model,
        &event(
            "turn-item.updated",
            approval_item("ap2", 8, "req-2", "waiting"),
        ),
    );
    assert_eq!(model.approvals[0].detail.as_deref(), Some("rm -rf build"));
    assert_eq!(model.approvals[0].options.len(), 3);
    assert!(model.approvals[0].can_respond);

    // Requests that are not approvals never show as one.
    apply_thread_item(
        &mut model,
        &event(
            "runtime-request.updated",
            request("req-q", "user_input", "pending", 32, true),
        ),
    );
    assert_eq!(model.approvals.len(), 1);
}

#[test]
fn live_checkpoints_add_and_refresh_turns() {
    let mut model = model();
    let file = json!([{ "path": "a.rs", "kind": "added", "additions": 1, "deletions": 0 }]);
    apply_thread_item(
        &mut model,
        &event(
            "checkpoint.captured",
            checkpoint("cp-1", "s", Some("run-1"), Some(1), file.clone(), 10),
        ),
    );
    apply_thread_item(
        &mut model,
        &event(
            "checkpoint.captured",
            checkpoint("cp-2", "s", Some("run-2"), Some(2), file.clone(), 20),
        ),
    );
    apply_thread_item(
        &mut model,
        &event(
            "checkpoint.captured",
            checkpoint("cp-0", "s", None, None, json!([]), 0),
        ),
    );
    let runs: Vec<&str> = model.turn_diffs.iter().map(|d| d.run.0.as_str()).collect();
    assert_eq!(runs, ["run-2", "run-1"]);
    assert!(
        model
            .turn_diffs
            .iter()
            .all(|d| d.patch == TurnPatch::Loading)
    );

    model.turn_diffs[0].patch = TurnPatch::from_diff("");
    apply_thread_item(
        &mut model,
        &event(
            "checkpoint.captured",
            checkpoint("cp-2", "s", Some("run-2"), Some(2), file.clone(), 20),
        ),
    );
    assert_eq!(
        model.turn_diffs[0].patch,
        TurnPatch::from_diff(""),
        "same capture keeps its patch"
    );
    apply_thread_item(
        &mut model,
        &event(
            "checkpoint.captured",
            checkpoint("cp-3", "s", Some("run-2"), Some(2), file, 25),
        ),
    );
    assert_eq!(model.turn_diffs.len(), 2);
    assert_eq!(
        model.turn_diffs[0].patch,
        TurnPatch::Loading,
        "a new capture refetches"
    );
    assert_eq!(model.turn_diffs[0].completed_at_ms, t3_kernel_ms(25));
}

#[test]
fn classifies_other_item_types() {
    let mut model = model();
    let items = vec![
        user("u1", 1, "run-1", "Go"),
        item(
            "e1",
            "error",
            2,
            "run-1",
            "failed",
            json!({
                "failure": { "class": "provider_error", "message": "Upstream 500" },
            }),
        ),
        item(
            "e2",
            "error",
            3,
            "run-1",
            "running",
            json!({
                "failure": { "class": "provider_error", "message": "Upstream 500" },
                "retry": { "attempt": 2, "maxAttempts": 5, "retryDelayMs": 1500 },
            }),
        ),
        item(
            "n1",
            "system_notice",
            4,
            "run-1",
            "completed",
            json!({ "message": "MCP server offline", "level": "warning" }),
        ),
        item(
            "t1",
            "todo_list",
            5,
            "run-1",
            "completed",
            json!({
                "planId": "p1",
                "steps": [
                    { "id": "1", "text": "Read", "status": "completed" },
                    { "id": "2", "text": "Write", "status": "running" },
                ],
            }),
        ),
        item(
            "g1",
            "file_search",
            6,
            "run-1",
            "completed",
            json!({
                "title": "Searched files *.rs", "pattern": "*.rs",
                "results": [{ "fileName": "/work/app/src/lib.rs" }],
            }),
        ),
        item(
            "x1",
            "dynamic_tool",
            7,
            "run-1",
            "cancelled",
            json!({
                "toolName": "mcp__linear__get_issue", "input": {}, "toolNonExecutionKind": "declined",
                "toolSource": { "key": "linear", "name": "Linear", "kind": "integration" },
            }),
        ),
        item(
            "k1",
            "thread_created",
            8,
            "run-1",
            "completed",
            json!({
                "targetThreadId": "t2", "targetRunId": null, "targetProviderInstanceId": "codex",
                "targetModel": "gpt-5",
            }),
        ),
    ];
    apply_thread_item(
        &mut model,
        &snapshot(json!({ "visibleTurnItems": rows(&items) })),
    );
    let log = &model.work_log;

    assert_eq!(log[0].tone, WorkTone::Error);
    assert_eq!(log[0].icon, WorkIcon::CircleAlert);
    assert_eq!(log[0].label, "Upstream 500");
    assert_eq!(log[0].status, WorkStatus::Failed);

    assert_eq!(
        log[1].tone,
        WorkTone::Info,
        "a retrying provider is not a final error"
    );
    assert_eq!(log[1].label, "Retrying provider (2/5)");
    assert_eq!(
        log[1].detail.as_deref(),
        Some("Upstream 500 Retrying in 1.5s.")
    );

    assert_eq!(log[2].kind, WorkItemKind::SystemNotice);
    assert_eq!(log[2].icon, WorkIcon::CircleAlert);
    assert_eq!(log[2].label, "MCP server offline");

    assert_eq!(log[3].kind, WorkItemKind::TodoList);
    assert_eq!(log[3].label, "Tasks 1/2 · Write");
    assert_eq!(log[3].icon, WorkIcon::ListTodo);

    assert_eq!(log[4].action, ToolAction::FileSearch);
    assert_eq!(log[4].label, "Searched files *.rs");
    assert_eq!(log[4].detail.as_deref(), Some("src/lib.rs"));

    assert_eq!(log[5].status, WorkStatus::Declined);
    assert_eq!(log[5].action, ToolAction::Other);
    assert_eq!(log[5].icon, WorkIcon::Wrench);
    assert_eq!(log[5].label, "mcp__linear__get_issue");
    let source = log[5].source.as_ref().unwrap();
    assert_eq!(
        (source.name.as_str(), source.kind),
        ("Linear", ToolSourceKind::Integration)
    );

    assert_eq!(log[6].action, ToolAction::ThreadCreate);
    assert_eq!(log[6].icon, WorkIcon::T3Code);
    assert_eq!(log[6].label, "Created thread");
}

#[test]
fn queued_user_messages_stay_hidden() {
    let queued = item(
        "q1",
        "user_message",
        9,
        "run-2",
        "pending",
        json!({
            "createdBy": "user", "creationSource": "web", "messageId": "m-q1",
            "inputIntent": "queued_turn", "text": "Next", "attachments": [],
        }),
    );
    let mut model = model();
    apply_thread_item(
        &mut model,
        &snapshot(json!({
            "visibleTurnItems": rows(&[user("u1", 1, "run-1", "Go"), queued.clone()]),
        })),
    );
    assert_eq!(model.messages.len(), 1);

    apply_thread_item(
        &mut model,
        &event(
            "message.updated",
            json!({
                "createdBy": "user", "creationSource": "web", "id": "m-q1", "threadId": THREAD,
                "runId": "run-2", "nodeId": null, "role": "user", "text": "Next",
                "attachments": [], "streaming": false, "createdAt": ts(9), "updatedAt": ts(9),
            }),
        ),
    );
    apply_thread_item(&mut model, &event("turn-item.updated", queued.clone()));
    assert_eq!(model.messages.len(), 1);

    let mut started = queued;
    started["status"] = json!("completed");
    apply_thread_item(&mut model, &event("turn-item.updated", started));
    assert_eq!(model.messages.len(), 2);
    assert_eq!(model.messages[1].text, "Next");
}
