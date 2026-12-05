//! The selected thread's detail: messages, work log, pending approvals and turn diffs, from its
//! snapshot and then from live domain events.
//!
//! Upstream: `deriveTimelineEntriesFromVisibleTurnItems` in `apps/web/src/session-logic.ts`
//! (which rows a snapshot's `visibleTurnItems` become) and `applyOrchestrationV2ProjectionEvent`
//! in `packages/client-runtime/src/state/orchestrationV2Projection.ts` (what each event changes).
//!
//! Upstream keeps the whole projection and re-derives its rows on every event. `Model` holds
//! only the rows, so an event patches them in place: an item updates its row and keeps its
//! place; a new item goes after the latest message, as live items arrive in order.

use serde_json::Value;
use t3_kernel::{Message, MessageRole, Model};
use t3_wire::types::{OrchestrationV2ThreadProjection, OrchestrationV2ThreadStreamItem};

use super::checkpoints::{apply_checkpoint_event, turn_diffs_from_projection};
use super::json::{arr_at, bool_at, owned, str_at};
use super::requests::{
    all_items, apply_item_event, apply_request_event, approvals_from_projection,
};
use super::turn::{apply_projection_turn_start, apply_run_event};
use super::work::work_entry;

/// Applies one `OrchestrationV2ThreadStreamItem` for the currently selected thread into `model`.
pub fn apply_thread_item(model: &mut Model, item: &OrchestrationV2ThreadStreamItem) {
    match item {
        OrchestrationV2ThreadStreamItem::Snapshot(snap) => {
            apply_thread_projection(model, &snap.projection);
        }
        OrchestrationV2ThreadStreamItem::Event(ev) => {
            if let Ok(val) = serde_json::to_value(&ev.event) {
                apply_domain_event_json(model, &val);
            }
        }
        OrchestrationV2ThreadStreamItem::Event2(ev) => {
            if let Some(payload) = &ev.event.payload {
                let wrapped = serde_json::json!({
                    "type": ev.event.r#type,
                    "payload": payload,
                });
                apply_domain_event_json(model, &wrapped);
            }
        }
        OrchestrationV2ThreadStreamItem::Synchronized(_) => {}
    }
}

/// The folder the thread works in, that paths show relative to: its worktree, else its
/// project's folder.
fn workspace_root(model: &Model, thread: &Value) -> Option<String> {
    owned(thread, "worktreePath").or_else(|| {
        let project = str_at(thread, "projectId")?;
        model
            .projects
            .iter()
            .find(|p| p.id.0 == project)
            .map(|p| p.path.clone())
    })
}

/// The root for a live item: its thread's project folder.
fn event_root(model: &Model, item: &Value) -> Option<String> {
    let thread = str_at(item, "threadId")?;
    let project = &model.threads.iter().find(|t| t.id.0 == thread)?.project;
    model
        .projects
        .iter()
        .find(|p| &p.id == project)
        .map(|p| p.path.clone())
}

/// A `user_message` that waits in the queue: upstream hides it until its run starts.
fn is_queued(item: &Value) -> bool {
    str_at(item, "type") == Some("user_message")
        && str_at(item, "inputIntent") == Some("queued_turn")
        && str_at(item, "status") == Some("pending")
}

/// A message turn item: its message id, role and text. The text is `None` when the item leaves
/// it out as a repeat of its message's (`textOmitted`).
fn item_message(item: &Value) -> Option<(String, MessageRole, Option<String>)> {
    let role = match str_at(item, "type")? {
        "user_message" => MessageRole::User,
        "assistant_message" => MessageRole::Assistant,
        _ => return None,
    };
    let text = (!bool_at(item, "textOmitted")).then(|| owned(item, "text").unwrap_or_default());
    Some((owned(item, "messageId")?, role, text))
}

fn wire_message(message: &Value) -> Option<Message> {
    let role = match str_at(message, "role")? {
        "user" => MessageRole::User,
        "assistant" => MessageRole::Assistant,
        _ => return None,
    };
    Some(Message {
        id: owned(message, "id")?,
        role,
        text: owned(message, "text").unwrap_or_default(),
    })
}

fn apply_thread_projection(model: &mut Model, proj: &OrchestrationV2ThreadProjection) {
    let Ok(projection) = serde_json::to_value(proj) else {
        return;
    };
    let thread = projection.get("thread").unwrap_or(&Value::Null);
    let root = workspace_root(model, thread);
    let messages = arr_at(&projection, "messages");
    let mut rows: Vec<&Value> = arr_at(&projection, "visibleTurnItems").iter().collect();
    rows.sort_by_key(|row| row.get("position").and_then(Value::as_u64).unwrap_or(0));

    model.messages.clear();
    model.work_log.clear();
    if rows.is_empty() {
        // A server without visible rows: its messages alone, in order.
        model.messages = messages.iter().filter_map(wire_message).collect();
    }
    let mut last_message: Option<String> = None;
    for item in rows.iter().filter_map(|row| row.get("item")) {
        if is_queued(item) {
            continue;
        }
        if let Some((id, role, text)) = item_message(item) {
            let text = text.unwrap_or_else(|| {
                messages
                    .iter()
                    .rfind(|m| str_at(m, "id") == Some(id.as_str()))
                    .and_then(|m| owned(m, "text"))
                    .unwrap_or_default()
            });
            last_message = Some(id.clone());
            model.messages.push(Message { id, role, text });
        } else if let Some(mut entry) = work_entry(item, root.as_deref()) {
            entry.after_message = last_message.clone();
            model.work_log.push(entry);
        }
    }

    let items = all_items(&projection);
    model.approvals = approvals_from_projection(arr_at(&projection, "runtimeRequests"), &items);
    model.turn_diffs = turn_diffs_from_projection(&projection, &model.turn_diffs);
    apply_projection_turn_start(model, &projection);
}

/// Adds or updates a message, keeping its place. `None` text keeps the text it has.
fn upsert_message(model: &mut Model, id: String, role: MessageRole, text: Option<String>) {
    match model.messages.iter_mut().find(|m| m.id == id) {
        Some(existing) => {
            existing.role = role;
            if let Some(text) = text {
                existing.text = text;
            }
        }
        None => model.messages.push(Message {
            id,
            role,
            text: text.unwrap_or_default(),
        }),
    }
}

/// A `turn-item.updated` event.
fn apply_turn_item_event(model: &mut Model, item: &Value) {
    if is_queued(item) {
        if let Some(id) = str_at(item, "messageId") {
            model.messages.retain(|m| m.id != id);
        }
        return;
    }
    if let Some((id, role, text)) = item_message(item) {
        upsert_message(model, id, role, text);
        return;
    }
    if str_at(item, "type") == Some("approval_request") {
        apply_item_event(model, item);
    }
    let root = event_root(model, item);
    let Some(mut entry) = work_entry(item, root.as_deref()) else {
        return;
    };
    match model.work_log.iter_mut().find(|e| e.id == entry.id) {
        Some(existing) => {
            entry.after_message = existing.after_message.take();
            *existing = entry;
        }
        None => {
            entry.after_message = model.messages.last().map(|m| m.id.clone());
            model.work_log.push(entry);
        }
    }
}

/// Applies one domain event (`{ type, payload }`) to the selected thread's rows.
pub(crate) fn apply_domain_event_json(model: &mut Model, val: &Value) {
    let Some(kind) = str_at(val, "type") else {
        return;
    };
    let payload = val.get("payload").unwrap_or(val);
    match kind {
        "message.created" | "message.updated" | "message.upsert" => {
            let message = payload.get("message").unwrap_or(payload);
            if let Some(m) = wire_message(message) {
                upsert_message(model, m.id, m.role, Some(m.text));
            }
        }
        "message.delta" | "message.text.delta" => {
            if let (Some(id), Some(delta)) =
                (str_at(payload, "messageId"), str_at(payload, "delta"))
            {
                match model.messages.iter_mut().find(|m| m.id == id) {
                    Some(existing) => existing.text.push_str(delta),
                    None => model.messages.push(Message {
                        id: id.to_owned(),
                        role: MessageRole::Assistant,
                        text: delta.to_owned(),
                    }),
                }
            }
        }
        "turn-item.updated" => apply_turn_item_event(model, payload),
        "runtime-request.updated" => apply_request_event(model, payload),
        "checkpoint.captured" => apply_checkpoint_event(model, payload),
        "run.created" | "run.updated" => apply_run_event(model, payload),
        _ => {}
    }
}
