//! When a thread's running turn started ([`t3_kernel::Thread::turn_started_at_ms`]), for the
//! timeline's "Working for …" row.
//!
//! Upstream at `UPSTREAM`: `resolveThreadWorkingStartedAt` and `shellRuntime` in
//! `packages/client-runtime/src/state/models.ts` (from the shell), `deriveThreadStructureRuntime`
//! in `packages/client-runtime/src/state/threadExecution.ts` (from the thread's runs: the
//! latest live activity run) and `orchestrationV2RunWorkStartedAt` in
//! `packages/contracts/src/orchestrationV2.ts`.

use serde_json::Value;
use t3_kernel::Model;
use t3_wire::types::OrchestrationV2ThreadShell;

use super::json::{arr_at, i64_at, ms_at, str_at};
use super::parse_iso_ms;

/// Upstream `ACTIVITY_RUN_STATUSES`: a run in one of these is the thread's live activity.
const ACTIVITY_RUN_STATUSES: [&str; 4] = ["preparing", "starting", "running", "waiting"];

fn is_activity(run: &Value) -> bool {
    str_at(run, "status").is_some_and(|s| ACTIVITY_RUN_STATUSES.contains(&s))
}

/// Upstream `orchestrationV2RunWorkStartedAt`: `workStartedAt ?? startedAt ?? requestedAt`.
fn run_work_started_at_ms(run: &Value) -> Option<i64> {
    ms_at(run, "workStartedAt")
        .or_else(|| ms_at(run, "startedAt"))
        .or_else(|| ms_at(run, "requestedAt"))
}

/// Upstream `resolveThreadWorkingStartedAt` over the shell's runtime summary: the activity run's
/// start when the shell carries one (`activityRunStartedAt`, null once nothing runs), else the
/// latest run's start while that run is the active one and has not completed. (Upstream also
/// keeps a runtime for a thread that never ran while background work holds it; such a thread has
/// no turn start either way.)
pub(super) fn shell_turn_started_at_ms(t: &OrchestrationV2ThreadShell) -> Option<i64> {
    let latest = t.latest_run_id.as_ref()?;
    if let Some(activity) = &t.activity_run_started_at {
        return activity.as_deref().and_then(parse_iso_ms);
    }
    let completed = t.latest_run_completed_at.as_ref().and_then(Option::as_ref);
    if completed.is_some() || t.active_run_id.as_ref() != Some(latest) {
        return None;
    }
    let iso = |at: &Option<Option<String>>| at.as_ref()?.as_deref().and_then(parse_iso_ms);
    iso(&t.latest_run_started_at).or_else(|| iso(&t.latest_run_requested_at))
}

/// From a thread snapshot: the work start of its latest live activity run, `None` when no run
/// is live.
pub(super) fn apply_projection_turn_start(model: &mut Model, projection: &Value) {
    let Some(thread_id) = projection.get("thread").and_then(|t| str_at(t, "id")) else {
        return;
    };
    let started = arr_at(projection, "runs")
        .iter()
        .filter(|run| is_activity(run))
        .max_by_key(|run| i64_at(run, "ordinal").unwrap_or(0))
        .and_then(run_work_started_at_ms);
    if let Some(thread) = model.threads.iter_mut().find(|t| t.id.0 == thread_id) {
        thread.turn_started_at_ms = started;
    }
}

/// A `run.created` / `run.updated` event: a live run sets its thread's turn start; the same run
/// ending clears it.
pub(super) fn apply_run_event(model: &mut Model, run: &Value) {
    let Some(thread_id) = str_at(run, "threadId") else {
        return;
    };
    let Some(thread) = model.threads.iter_mut().find(|t| t.id.0 == thread_id) else {
        return;
    };
    if is_activity(run) {
        thread.turn_started_at_ms = run_work_started_at_ms(run);
        return;
    }
    // Only the run the start came from ends the turn; a late update to an older run doesn't.
    let own = ["workStartedAt", "startedAt", "requestedAt"]
        .iter()
        .any(|key| ms_at(run, key).is_some() && ms_at(run, key) == thread.turn_started_at_ms);
    if own {
        thread.turn_started_at_ms = None;
    }
}
