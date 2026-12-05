//! The running turn's start (`Thread::turn_started_at_ms`) from the thread's runs: the snapshot's
//! latest live activity run, then `run.created` / `run.updated` events.

use super::*;
use crate::project::parse_iso_ms;
use t3_kernel::{ThreadId, ThreadStatus};

fn run(id: &str, ordinal: u32, status: &str, started: Option<u32>, extra: Value) -> Value {
    let mut v = json!({
        "id": id, "threadId": THREAD, "ordinal": ordinal, "providerInstanceId": "codex",
        "modelSelection": { "instanceId": "codex", "model": "gpt-5" },
        "providerThreadId": null, "userMessageId": format!("m-{id}"), "rootNodeId": null,
        "activeAttemptId": null, "status": status, "requestedAt": ts(1),
        "startedAt": started.map(ts), "completedAt": null, "checkpointId": null,
        "contextHandoffId": null,
    });
    v.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    v
}

fn with_thread() -> Model {
    let mut model = model();
    model.threads.push(t3_kernel::fixture::thread(
        THREAD,
        PROJECT,
        "Fixture thread",
        ThreadStatus::Idle,
        0,
    ));
    model
}

fn started(model: &Model) -> Option<i64> {
    model
        .thread(&ThreadId(THREAD.into()))
        .unwrap()
        .turn_started_at_ms
}

fn at(second: u32) -> Option<i64> {
    parse_iso_ms(&ts(second))
}

#[test]
fn snapshot_dates_the_turn_from_its_latest_live_run() {
    let mut model = with_thread();
    let runs = json!([
        run(
            "run-1",
            1,
            "completed",
            Some(2),
            json!({ "completedAt": ts(9) })
        ),
        run(
            "run-2",
            2,
            "running",
            Some(20),
            json!({ "workStartedAt": ts(21) })
        ),
    ]);
    apply_thread_item(&mut model, &snapshot(json!({ "runs": runs })));
    // `workStartedAt ?? startedAt ?? requestedAt`.
    assert_eq!(started(&model), at(21));
    assert!(
        model
            .thread(&ThreadId(THREAD.into()))
            .unwrap()
            .turn_running()
    );

    // A queued run is not live yet: nothing runs.
    let runs = json!([
        run(
            "run-1",
            1,
            "completed",
            Some(2),
            json!({ "completedAt": ts(9) })
        ),
        run("run-2", 2, "queued", None, json!({})),
    ]);
    apply_thread_item(&mut model, &snapshot(json!({ "runs": runs })));
    assert_eq!(started(&model), None);
}

#[test]
fn run_events_start_and_end_the_turn() {
    let mut model = with_thread();
    apply_thread_item(&mut model, &snapshot(json!({ "runs": [] })));
    assert_eq!(started(&model), None);

    // Created queued, then starting without a start: the request time stands in.
    apply_thread_item(
        &mut model,
        &event("run.created", run("run-1", 1, "queued", None, json!({}))),
    );
    assert_eq!(started(&model), None);
    apply_thread_item(
        &mut model,
        &event("run.updated", run("run-1", 1, "starting", None, json!({}))),
    );
    assert_eq!(started(&model), at(1));
    apply_thread_item(
        &mut model,
        &event(
            "run.updated",
            run("run-1", 1, "running", Some(3), json!({})),
        ),
    );
    assert_eq!(started(&model), at(3));

    // A late update to an older, finished run leaves the running turn alone.
    let old = run(
        "run-0",
        1,
        "completed",
        Some(40),
        json!({ "completedAt": ts(41) }),
    );
    apply_thread_item(&mut model, &event("run.updated", old));
    assert_eq!(started(&model), at(3));

    let done = run(
        "run-1",
        1,
        "completed",
        Some(3),
        json!({ "completedAt": ts(30) }),
    );
    apply_thread_item(&mut model, &event("run.updated", done));
    assert_eq!(started(&model), None);
}
