//! Builds `t3_wire::types::OrchestrationV2Command` payloads from `t3_kernel::Intent`s.
//!
//! Upstream references at `UPSTREAM`:
//! - `packages/contracts/src/orchestrationV2.ts`
//! - `apps/server/src/ws.ts` (`orchestration.dispatchCommand`)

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
        _ => return None,
    };

    serde_json::from_value::<OrchestrationV2Command>(value).ok()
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
        assert!(matches!(send, Some(OrchestrationV2Command::MessageDispatch(_))));

        let stop = intent_to_command(&Intent::StopTurn(ThreadId("t-1".into())), Some("run-1"), None);
        assert!(matches!(stop, Some(OrchestrationV2Command::RunInterrupt(_))));

        assert!(intent_to_command(&Intent::StopTurn(ThreadId("t-1".into())), None, None).is_none());

        let new_thread = intent_to_command(
            &Intent::NewThread {
                project: ProjectId("p-1".into()),
            },
            None,
            None,
        );
        assert!(matches!(new_thread, Some(OrchestrationV2Command::ThreadCreate(_))));

        let approve = intent_to_command(
            &Intent::RespondToApproval {
                thread: ThreadId("t-1".into()),
                request: RequestId("req-1".into()),
                decision: ApprovalDecision::Accept,
            },
            None,
            None,
        );
        assert!(matches!(
            approve,
            Some(OrchestrationV2Command::RuntimeRequestRespond(_))
        ));
    }
}
