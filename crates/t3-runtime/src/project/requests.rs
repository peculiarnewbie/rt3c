//! Pending approvals from runtime requests and their `approval_request` turn items.
//!
//! Upstream: `derivePendingThreadRequests` in
//! `packages/client-runtime/src/state/threadRequests.ts` and `derivePendingApprovals` in
//! `apps/web/src/session-logic.ts` (oldest first). Push-hooks details and decline feedback
//! (`supportsFeedback`) are not modelled by `PendingApproval` yet.

use serde_json::Value;
use t3_kernel::{
    ApprovalDecision, ApprovalKind, ApprovalOption, FullAccessOverride, Model, PendingApproval,
    RequestId, default_approval_options,
};

use super::json::{arr_at, ms_at, owned, str_at, trimmed};

/// `ProviderRequestKind` to [`ApprovalKind`]; `None` for requests that are not approvals
/// (`user_input`, `dynamic_tool_call`, `auth_refresh`).
fn approval_kind(kind: &str) -> Option<ApprovalKind> {
    Some(match kind {
        "command" => ApprovalKind::Command,
        "file-read" => ApprovalKind::FileRead,
        "file-change" => ApprovalKind::FileChange,
        "permission" => ApprovalKind::Permission,
        "mcp-elicitation" => ApprovalKind::AppAccess,
        _ => return None,
    })
}

fn decision(value: &str) -> Option<ApprovalDecision> {
    Some(match value {
        "accept" => ApprovalDecision::Accept,
        "acceptForSession" => ApprovalDecision::AcceptForSession,
        "acceptAlways" => ApprovalDecision::AcceptAlways,
        "decline" => ApprovalDecision::Decline,
        "cancel" => ApprovalDecision::Cancel,
        _ => return None,
    })
}

/// The provider's options, in order; `None` when it sent none.
fn provider_options(item: &Value) -> Option<Vec<ApprovalOption>> {
    let options = item.get("options")?.as_array()?;
    Some(
        options
            .iter()
            .filter_map(|o| {
                Some(ApprovalOption {
                    decision: decision(str_at(o, "decision")?)?,
                    label: trimmed(o, "label")?.to_owned(),
                    warning: trimmed(o, "warning").map(str::to_owned),
                })
            })
            .collect(),
    )
}

/// Copies what an `approval_request` item says about its request into `approval`.
fn apply_item(approval: &mut PendingApproval, item: &Value) {
    approval.detail = owned(item, "prompt").filter(|s| !s.is_empty());
    approval.reason = owned(item, "reason").filter(|s| !s.is_empty());
    approval.app_name = owned(item, "appName").filter(|s| !s.is_empty());
    approval.full_access_override = match str_at(item, "fullAccessOverride") {
        Some("ask_rule") => Some(FullAccessOverride::AskRule),
        Some("provider_check") => Some(FullAccessOverride::ProviderCheck),
        _ => None,
    };
    approval.options = provider_options(item).unwrap_or_else(default_approval_options);
}

fn is_approval_item_for<'a>(item: &'a Value, request: &str) -> Option<&'a Value> {
    (str_at(item, "type") == Some("approval_request") && str_at(item, "requestId") == Some(request))
        .then_some(item)
}

/// A pending runtime request as an approval, with the details of its latest item in `items`.
fn approval_from_request<'a>(
    request: &Value,
    mut items: impl DoubleEndedIterator<Item = &'a Value>,
) -> Option<PendingApproval> {
    if str_at(request, "status") != Some("pending") {
        return None;
    }
    let id = str_at(request, "id")?;
    let mut approval = PendingApproval {
        request: RequestId(id.to_owned()),
        kind: approval_kind(str_at(request, "kind")?)?,
        created_at_ms: ms_at(request, "createdAt").unwrap_or(0),
        options: default_approval_options(),
        can_respond: can_respond(request),
        ..PendingApproval::default()
    };
    if let Some(item) = items.rfind(|item| is_approval_item_for(item, id).is_some()) {
        apply_item(&mut approval, item);
    }
    Some(approval)
}

/// `responseCapability.type === "live"`.
fn can_respond(request: &Value) -> bool {
    request
        .get("responseCapability")
        .and_then(|c| str_at(c, "type"))
        == Some("live")
}

fn sort_oldest_first(approvals: &mut [PendingApproval]) {
    approvals.sort_by_key(|a| a.created_at_ms);
}

/// Every pending approval in a snapshot. `items` are all its turn items, oldest first.
pub(crate) fn approvals_from_projection(
    requests: &[Value],
    items: &[&Value],
) -> Vec<PendingApproval> {
    let mut approvals: Vec<PendingApproval> = requests
        .iter()
        .filter_map(|r| approval_from_request(r, items.iter().copied()))
        .collect();
    sort_oldest_first(&mut approvals);
    approvals
}

/// A `runtime-request.updated` event: a pending approval is added or refreshed, any other status
/// removes it.
pub(crate) fn apply_request_event(model: &mut Model, request: &Value) {
    let Some(id) = str_at(request, "id") else {
        return;
    };
    let index = model.approvals.iter().position(|a| a.request.0 == id);
    let pending = str_at(request, "status") == Some("pending");
    let kind = str_at(request, "kind").and_then(approval_kind);
    match (index, pending, kind) {
        (Some(i), true, Some(kind)) => {
            let approval = &mut model.approvals[i];
            approval.kind = kind;
            approval.can_respond = can_respond(request);
            approval.created_at_ms = ms_at(request, "createdAt").unwrap_or(approval.created_at_ms);
        }
        (Some(i), _, _) => {
            model.approvals.remove(i);
        }
        (None, true, Some(_)) => {
            // Its item may have arrived first: it is in the work log with its request id, but
            // the details live only on the item, which the next item update brings again.
            if let Some(approval) = approval_from_request(request, std::iter::empty()) {
                model.approvals.push(approval);
            }
        }
        (None, _, _) => {}
    }
    sort_oldest_first(&mut model.approvals);
}

/// A `turn-item.updated` event for an `approval_request` item: its details go on the approval.
/// An item still waiting for an answer adds the approval when its request has not arrived yet;
/// the request event then sets whether the provider can still take an answer.
pub(crate) fn apply_item_event(model: &mut Model, item: &Value) {
    let Some(id) = str_at(item, "requestId") else {
        return;
    };
    if let Some(approval) = model.approvals.iter_mut().find(|a| a.request.0 == id) {
        apply_item(approval, item);
        return;
    }
    let waiting = matches!(
        str_at(item, "status"),
        Some("pending" | "running" | "waiting")
    );
    let Some(kind) = str_at(item, "requestKind").and_then(approval_kind) else {
        return;
    };
    if !waiting {
        return;
    }
    let mut approval = PendingApproval {
        request: RequestId(id.to_owned()),
        kind,
        created_at_ms: ms_at(item, "startedAt")
            .or_else(|| ms_at(item, "updatedAt"))
            .unwrap_or(0),
        can_respond: true,
        ..PendingApproval::default()
    };
    apply_item(&mut approval, item);
    model.approvals.push(approval);
    sort_oldest_first(&mut model.approvals);
}

/// Every turn item of a snapshot: `turnItems`, then the visible rows' items (a snapshot with
/// `turnItemsOmitLocalVisible` keeps those only in `visibleTurnItems`).
pub(crate) fn all_items(projection: &Value) -> Vec<&Value> {
    arr_at(projection, "turnItems")
        .iter()
        .chain(
            arr_at(projection, "visibleTurnItems")
                .iter()
                .filter_map(|row| row.get("item")),
        )
        .collect()
}
