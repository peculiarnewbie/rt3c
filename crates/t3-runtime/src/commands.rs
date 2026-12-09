//! Builds `t3_wire::types::OrchestrationV2Command` payloads from `t3_kernel::Intent`s.
//!
//! Upstream references at `UPSTREAM`:
//! - `packages/contracts/src/orchestrationV2.ts`
//! - `apps/server/src/ws.ts` (`orchestration.dispatchCommand`)
//! - `packages/client-runtime/src/operations/commands.ts` (the thread actions: `pinThread`,
//!   `settleThread`, `snoozeThread`, `reorderPinnedThread`, …)

use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::json;
use t3_kernel::{ApprovalDecision, Intent, ModelSelection};
use t3_wire::types::OrchestrationV2Command;

static NEXT_SEQ: AtomicU64 = AtomicU64::new(1);

fn fresh_id(prefix: &str) -> String {
    let seq = NEXT_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("rt3c-{prefix}-{seq:016x}")
}

fn approval_decision_str(decision: ApprovalDecision) -> &'static str {
    match decision {
        ApprovalDecision::Accept => "accept",
        ApprovalDecision::AcceptForSession => "acceptForSession",
        ApprovalDecision::AcceptAlways => "acceptAlways",
        ApprovalDecision::Decline => "decline",
        ApprovalDecision::Cancel => "cancel",
    }
}

/// Converts a server-bound `Intent` into an `OrchestrationV2Command`.
///
/// `active_run_id` is required for `Intent::StopTurn` (looked up from the thread's latest shell
/// state). `default_model` is used when creating a new thread.
pub fn intent_to_command(
    intent: &Intent,
    active_run_id: Option<&str>,
    default_model: Option<&ModelSelection>,
) -> Option<OrchestrationV2Command> {
    let creation_source = "web";

    let value = match intent {
        Intent::SendMessage { thread, text } => json!({
            "type": "message.dispatch",
            "createdBy": "user",
            "creationSource": creation_source,
            "commandId": fresh_id("cmd"),
            "threadId": thread.0,
            "messageId": fresh_id("msg"),
            "text": text,
            "attachments": [],
            "dispatchMode": { "type": "start_immediately" },
        }),
        Intent::StopTurn(thread) => {
            let run_id = active_run_id?;
            json!({
                "type": "run.interrupt",
                "commandId": fresh_id("cmd"),
                "threadId": thread.0,
                "runId": run_id,
            })
        }
        Intent::NewThread { project } => {
            let model_selection = match default_model {
                Some(sel) => json!({
                    "instanceId": sel.provider.0,
                    "model": sel.model,
                }),
                None => json!({
                    "instanceId": "codex",
                    "model": "gpt-5-codex",
                }),
            };
            json!({
                "type": "thread.create",
                "createdBy": "user",
                "creationSource": creation_source,
                "commandId": fresh_id("cmd"),
                "threadId": fresh_id("thread"),
                "projectId": project.0,
                "title": "New thread",
                "modelSelection": model_selection,
                "runtimeMode": "full-access",
                "interactionMode": "default",
                "branch": null,
                "worktreePath": null,
            })
        }
        Intent::RespondToApproval {
            thread,
            request,
            decision,
        } => json!({
            "type": "runtime-request.respond",
            "commandId": fresh_id("cmd"),
            "threadId": thread.0,
            "requestId": request.0,
            "decision": approval_decision_str(*decision),
        }),
        Intent::SelectModel {
            thread: Some(thread),
            selection,
        } => json!({
            "type": "thread.model-selection.set",
            "commandId": fresh_id("cmd"),
            "threadId": thread.0,
            "modelSelection": {
                "instanceId": selection.provider.0,
                "model": selection.model,
            },
        }),
        _ => return thread_action_command(intent),
    };

    OrchestrationV2Command::from_json(value)
}

/// Unix ms as the ISO 8601 UTC string the server's `DateTime` schema reads.
pub fn iso_from_ms(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let rest = ms.rem_euclid(86_400_000);
    let (y, m, d) = t3_kernel::civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000
    )
}

/// The thread actions' commands, shaped as upstream's `operations/commands.ts` sends them.
/// The intent comes from `t3_kernel::apply_thread_action`, so a pin's key is already resolved.
fn thread_action_command(intent: &Intent) -> Option<OrchestrationV2Command> {
    let simple = |kind: &str, thread: &t3_kernel::ThreadId| {
        json!({ "type": kind, "commandId": fresh_id("cmd"), "threadId": thread.0 })
    };
    let value = match intent {
        Intent::PinThread { thread, order_key } => {
            let mut v = simple("thread.pin", thread);
            if let Some(key) = order_key {
                v["orderKey"] = json!(key);
            }
            v
        }
        Intent::UnpinThread(thread) => simple("thread.unpin", thread),
        Intent::SettleThread(thread) => simple("thread.settle", thread),
        // Reason "user" holds the thread active until real activity, suppressing auto-settle.
        Intent::UnsettleThread(thread) => {
            let mut v = simple("thread.unsettle", thread);
            v["reason"] = json!("user");
            v
        }
        Intent::SnoozeThread { thread, until_ms } => {
            let mut v = simple("thread.snooze", thread);
            v["snoozedUntil"] = json!(iso_from_ms(*until_ms));
            v
        }
        Intent::UnsnoozeThread(thread) => {
            let mut v = simple("thread.unsnooze", thread);
            v["reason"] = json!("user");
            v
        }
        Intent::RenameThread { thread, title } => {
            let mut v = simple("thread.metadata.update", thread);
            v["title"] = json!(title);
            v
        }
        Intent::RegenerateThreadTitle(thread) => {
            let mut v = simple("thread.metadata.update", thread);
            v["regenerateTitle"] = json!(true);
            v
        }
        Intent::MarkThreadUnread(thread) => simple("thread.mark-unread", thread),
        Intent::ArchiveThread(thread) => simple("thread.archive", thread),
        Intent::DeleteThread(thread) => simple("thread.delete", thread),
        Intent::ReorderPinnedThread { thread, order_key } => {
            let mut v = simple("thread.pin.reorder", thread);
            v["orderKey"] = json!(order_key);
            v
        }
        Intent::ReorderActiveThread { thread, order_key } => {
            let mut v = simple("thread.active.reorder", thread);
            v["orderKey"] = json!(order_key);
            v
        }
        _ => return None,
    };
    OrchestrationV2Command::from_json(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t3_kernel::{ProjectId, RequestId, ThreadId};

    #[test]
    fn builds_send_message_and_stop_turn_commands() {
        let send = intent_to_command(
            &Intent::SendMessage {
                thread: ThreadId("t-1".into()),
                text: "hello".into(),
            },
            None,
            None,
        );
        assert_eq!(send.as_ref().and_then(OrchestrationV2Command::kind), Some("message.dispatch"));

        let stop = intent_to_command(&Intent::StopTurn(ThreadId("t-1".into())), Some("run-1"), None);
        assert_eq!(stop.as_ref().and_then(OrchestrationV2Command::kind), Some("run.interrupt"));

        assert!(intent_to_command(&Intent::StopTurn(ThreadId("t-1".into())), None, None).is_none());

        let new_thread = intent_to_command(
            &Intent::NewThread {
                project: ProjectId("p-1".into()),
            },
            None,
            None,
        );
        assert_eq!(new_thread.as_ref().and_then(OrchestrationV2Command::kind), Some("thread.create"));

        let approve = intent_to_command(
            &Intent::RespondToApproval {
                thread: ThreadId("t-1".into()),
                request: RequestId("req-1".into()),
                decision: ApprovalDecision::Accept,
            },
            None,
            None,
        );
        assert_eq!(
            approve.as_ref().and_then(OrchestrationV2Command::kind),
            Some("runtime-request.respond")
        );
    }

    /// The JSON a thread action sends, without the per-call `commandId`.
    fn sent(intent: Intent) -> serde_json::Value {
        let command = intent_to_command(&intent, None, None).expect("a command");
        let mut value = serde_json::to_value(&command).expect("serializes");
        let id = value["commandId"].take();
        assert!(id.as_str().is_some_and(|id| id.starts_with("rt3c-cmd-")));
        value.as_object_mut().expect("object").remove("commandId");
        value
    }

    fn t(id: &str) -> ThreadId {
        ThreadId(id.into())
    }

    #[test]
    fn pin_sends_its_order_key_only_when_it_has_one() {
        assert_eq!(
            sent(Intent::PinThread { thread: t("t-1"), order_key: Some("g".into()) }),
            json!({ "type": "thread.pin", "threadId": "t-1", "orderKey": "g" })
        );
        assert_eq!(
            sent(Intent::PinThread { thread: t("t-1"), order_key: None }),
            json!({ "type": "thread.pin", "threadId": "t-1" })
        );
        assert_eq!(
            sent(Intent::UnpinThread(t("t-1"))),
            json!({ "type": "thread.unpin", "threadId": "t-1" })
        );
    }

    #[test]
    fn settle_and_unsettle_as_upstream_sends_them() {
        assert_eq!(
            sent(Intent::SettleThread(t("t-2"))),
            json!({ "type": "thread.settle", "threadId": "t-2" })
        );
        assert_eq!(
            sent(Intent::UnsettleThread(t("t-2"))),
            json!({ "type": "thread.unsettle", "threadId": "t-2", "reason": "user" })
        );
    }

    #[test]
    fn snooze_sends_an_iso_wake_time() {
        assert_eq!(
            sent(Intent::SnoozeThread { thread: t("t-3"), until_ms: 1_775_822_400_000 }),
            json!({ "type": "thread.snooze", "threadId": "t-3", "snoozedUntil": "2026-04-10T12:00:00.000Z" })
        );
        assert_eq!(
            sent(Intent::SnoozeThread { thread: t("t-3"), until_ms: t3_kernel::INDEFINITE_SNOOZE_UNTIL_MS }),
            json!({ "type": "thread.snooze", "threadId": "t-3", "snoozedUntil": "9999-12-31T23:59:59.000Z" })
        );
        assert_eq!(
            sent(Intent::UnsnoozeThread(t("t-3"))),
            json!({ "type": "thread.unsnooze", "threadId": "t-3", "reason": "user" })
        );
    }

    #[test]
    fn reorders_send_the_new_key() {
        assert_eq!(
            sent(Intent::ReorderPinnedThread { thread: t("t-4"), order_key: "mn".into() }),
            json!({ "type": "thread.pin.reorder", "threadId": "t-4", "orderKey": "mn" })
        );
        assert_eq!(
            sent(Intent::ReorderActiveThread { thread: t("t-4"), order_key: "0abc".into() }),
            json!({ "type": "thread.active.reorder", "threadId": "t-4", "orderKey": "0abc" })
        );
    }

    #[test]
    fn the_other_thread_actions() {
        assert_eq!(
            sent(Intent::RenameThread { thread: t("t-5"), title: "New name".into() }),
            json!({ "type": "thread.metadata.update", "threadId": "t-5", "title": "New name" })
        );
        assert_eq!(
            sent(Intent::RegenerateThreadTitle(t("t-5"))),
            json!({ "type": "thread.metadata.update", "threadId": "t-5", "regenerateTitle": true })
        );
        for (intent, kind) in [
            (Intent::MarkThreadUnread(t("t-5")), "thread.mark-unread"),
            (Intent::ArchiveThread(t("t-5")), "thread.archive"),
            (Intent::DeleteThread(t("t-5")), "thread.delete"),
        ] {
            assert_eq!(sent(intent), json!({ "type": kind, "threadId": "t-5" }));
        }
        // Copies stay on this machine.
        assert!(intent_to_command(&Intent::CopyThreadId(t("t-5")), None, None).is_none());
    }
}
