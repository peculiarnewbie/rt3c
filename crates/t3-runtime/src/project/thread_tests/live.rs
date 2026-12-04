//! Live thread events (messages, work, approvals, checkpoints) and item classification.

use super::*;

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
