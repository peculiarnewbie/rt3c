//! The diff panel's turn list from checkpoints.
//!
//! Upstream: `deriveThreadCheckpointSummaries` in
//! `packages/client-runtime/src/state/threadCheckpoints.ts` and the order `DiffPanel.tsx` lists
//! them in (turn count, then completion time, newest first). A turn's patch is not in the
//! projection: it stays [`TurnPatch::Loading`] until it is fetched (`orchestration.getTurnDiff`),
//! except a ready checkpoint that changed no files, which is known to be empty.
//!
//! rt3c has no per-repository sections yet, so checkpoints of repository scopes (`repositoryPath`
//! set) are left out: the list holds the thread folder's own turns, one per run.

use serde_json::Value;
use t3_kernel::{Model, RunId, TurnDiff, TurnPatch};

use super::json::{arr_at, i64_at, ms_at, str_at};

/// One checkpoint as a turn; `None` for checkpoints that are not a run's (the thread start
/// baseline, subagent and tool scopes).
fn turn_diff(checkpoint: &Value) -> Option<TurnDiff> {
    let run = str_at(checkpoint, "runId")?;
    let turn_count = u32::try_from(i64_at(checkpoint, "appRunOrdinal")?).ok()?;
    let listed = arr_at(checkpoint, "files").len();
    let total = checkpoint
        .get("filesTotal")
        .and_then(|t| i64_at(t, "count"))
        .unwrap_or(listed as i64);
    let no_changes = str_at(checkpoint, "status") == Some("ready") && listed == 0 && total == 0;
    Some(TurnDiff {
        run: RunId(run.to_owned()),
        turn_count,
        completed_at_ms: ms_at(checkpoint, "capturedAt").unwrap_or(0),
        patch: if no_changes {
            TurnPatch::Loaded {
                files: Vec::new(),
                truncated: false,
            }
        } else {
            TurnPatch::Loading
        },
    })
}

/// Keeps a fetched patch while its turn's checkpoint is the same capture.
fn keep_patch(next: &mut TurnDiff, previous: &[TurnDiff]) {
    if let Some(prev) = previous
        .iter()
        .find(|p| p.run == next.run && p.completed_at_ms == next.completed_at_ms)
        && prev.patch != TurnPatch::Loading
    {
        next.patch = prev.patch.clone();
    }
}

fn sort_newest_first(diffs: &mut [TurnDiff]) {
    diffs.sort_by(|a, b| {
        b.turn_count
            .cmp(&a.turn_count)
            .then(b.completed_at_ms.cmp(&a.completed_at_ms))
    });
}

/// Puts `next` in place of its run's turn, or adds it.
fn upsert(diffs: &mut Vec<TurnDiff>, mut next: TurnDiff) {
    match diffs.iter_mut().find(|d| d.run == next.run) {
        Some(slot) => {
            keep_patch(&mut next, std::slice::from_ref(slot));
            *slot = next;
        }
        None => diffs.push(next),
    }
}

/// The turn list of a snapshot. `previous` is the list before it, whose fetched patches stay.
pub(crate) fn turn_diffs_from_projection(
    projection: &Value,
    previous: &[TurnDiff],
) -> Vec<TurnDiff> {
    let repository_scopes: Vec<&str> = arr_at(projection, "checkpointScopes")
        .iter()
        .filter(|s| str_at(s, "repositoryPath").is_some())
        .filter_map(|s| str_at(s, "id"))
        .collect();
    let mut diffs = Vec::new();
    for checkpoint in arr_at(projection, "checkpoints") {
        if str_at(checkpoint, "scopeId").is_some_and(|s| repository_scopes.contains(&s)) {
            continue;
        }
        if let Some(mut diff) = turn_diff(checkpoint) {
            keep_patch(&mut diff, previous);
            upsert(&mut diffs, diff);
        }
    }
    sort_newest_first(&mut diffs);
    diffs
}

/// A `checkpoint.captured` event. Without the snapshot's scopes a repository checkpoint cannot
/// be told apart here; it has its run's turn count, so it lands on the same row.
pub(crate) fn apply_checkpoint_event(model: &mut Model, checkpoint: &Value) {
    if let Some(diff) = turn_diff(checkpoint) {
        upsert(&mut model.turn_diffs, diff);
        sort_newest_first(&mut model.turn_diffs);
    }
}
