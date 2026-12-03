//! The selected thread's timeline as rows: messages with the work between them grouped, and
//! pending approvals drawn where they were asked.
//!
//! Upstream: the `work`, `work-live` and `work-toggle` rows `deriveMessagesTimelineRows` builds
//! in `apps/web/src/components/chat/MessagesTimeline.logic.ts`. Simplified: turn and attempt
//! folds, context compaction, the working/thinking rows and viewed-image strips are not derived
//! yet, and an entry is hidden only when it is reasoning with no text.

use std::collections::HashMap;

use super::Model;
use super::work_log::{
    GroupKind, WorkEntry, WorkIcon, WorkItemKind, WorkStatus, WorkTone, summarize_tool_group,
    tool_group_kind,
};

/// One row of the timeline. Indices point into the [`Model`] the rows came from.
#[derive(Clone, Debug, PartialEq)]
pub enum TimelineItem {
    /// `model.messages[i]`.
    Message(usize),
    /// A run of consecutive work entries.
    Work(WorkGroup),
    /// `model.approvals[i]`, drawn in place of the work entry that asked it.
    Approval(usize),
}

impl TimelineItem {
    /// A stable key for `virtual_rows`.
    pub fn key(&self, model: &Model) -> String {
        match self {
            TimelineItem::Message(i) => format!("message:{}", model.messages[*i].id),
            TimelineItem::Work(group) => format!("work:{}", group.id),
            TimelineItem::Approval(i) => format!("approval:{}", model.approvals[*i].request.0),
        }
    }
}

/// How a work group draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkShape {
    /// One finished entry on its own line: `label` with the entry's icon, expandable to its
    /// detail (upstream "work" row).
    Single,
    /// Still running: one line naming the latest running entry `model.work_log[latest]`,
    /// expandable to every entry (upstream "work-live" row, with a shimmer while active).
    Live { latest: usize },
    /// Finished: a summary header ("Ran 2 commands and changed 3 files") with a timestamp,
    /// expanding to every entry (upstream "work-toggle" row).
    Collapsible,
}

/// Consecutive work entries of one run, drawn as one row.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkGroup {
    /// The first entry's id; key a group's expanded state on it.
    pub id: String,
    /// `model.work_log` indices of the entries the group shows, in order.
    pub entries: Vec<usize>,
    pub shape: WorkShape,
    /// The row's text.
    pub label: String,
    pub icon: WorkIcon,
    /// Draw the icon in the failure colour, and say "tool call failed" to screen readers.
    pub failed: bool,
    /// For a [`WorkShape::Collapsible`] header: what the group holds.
    pub kind: GroupKind,
    /// The group's first entry time, for the header's timestamp.
    pub created_at_ms: i64,
}

/// Entries that always draw alone (upstream: errors, notices, notifications, todo lists).
fn stands_alone(entry: &WorkEntry) -> bool {
    entry.tone == WorkTone::Error
        || (entry.kind == WorkItemKind::Error && entry.status == WorkStatus::Failed)
        || matches!(
            entry.kind,
            WorkItemKind::SystemNotice | WorkItemKind::Notification | WorkItemKind::TodoList
        )
}

fn visible(entry: &WorkEntry) -> bool {
    entry.kind != WorkItemKind::Reasoning
        || entry
            .detail
            .as_deref()
            .is_some_and(|d| !d.trim().is_empty())
}

/// Upstream `singleToolCallLabel`, for an entry that is not an edit.
fn single_label(entry: &WorkEntry) -> String {
    if entry.kind == WorkItemKind::Reasoning {
        let text = entry
            .detail
            .as_deref()
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        return if text.is_empty() {
            "Thought".into()
        } else {
            text
        };
    }
    entry.label.clone()
}

fn group(model: &Model, indices: Vec<usize>) -> Option<WorkGroup> {
    let log = &model.work_log;
    let id = log[*indices.first()?].id.clone();
    let created_at_ms = log[indices[0]].created_at_ms;
    let entries: Vec<usize> = indices.into_iter().filter(|&i| visible(&log[i])).collect();
    let refs: Vec<&WorkEntry> = entries.iter().map(|&i| &log[i]).collect();
    let kind = tool_group_kind(&refs);
    let (shape, label, icon, failed) = if let Some(&latest) = entries
        .iter()
        .rev()
        .find(|&&i| log[i].status == WorkStatus::Running)
    {
        let entry = &log[latest];
        (
            WorkShape::Live { latest },
            single_label(entry),
            entry.icon,
            entry.shows_failure(),
        )
    } else if let [only] = refs[..]
        && only.is_tool_like()
    {
        let label = if only.action == super::ToolAction::Edit {
            summarize_tool_group(&refs).summary
        } else {
            single_label(only)
        };
        (WorkShape::Single, label, only.icon, only.shows_failure())
    } else {
        let label = match refs[..] {
            [] => return None,
            [only] if !only.is_tool_like() => only.label.clone(),
            _ => summarize_tool_group(&refs).summary,
        };
        let failed = refs
            .iter()
            .rev()
            .find(|e| e.is_tool_like())
            .is_some_and(|e| e.shows_failure());
        (WorkShape::Collapsible, label, kind.icon(), failed)
    };
    Some(WorkGroup {
        id,
        entries,
        shape,
        label,
        icon,
        failed,
        kind,
        created_at_ms,
    })
}

/// The selected thread's rows, in order. Entries sit after the message they name in
/// [`WorkEntry::after_message`] (before the first message when `None`, at the end when the
/// message is unknown); consecutive entries of one run form a [`WorkGroup`].
///
/// Derive the rows once per `view` and share them with the row builder:
///
/// ```ignore
/// let rows = std::rc::Rc::new(s.model.timeline());
/// let (keys, build) = (rows.clone(), rows.clone());
/// col().virtual_rows(
///     rows.len(),
///     90.0,
///     move |s: &AppState, i| Cow::Owned(keys[i].key(&s.model)),
///     move |s: &AppState, i| match &build[i] {
///         TimelineItem::Message(m) => message_row(s, *m),
///         TimelineItem::Work(group) => work_row(s, group),
///         TimelineItem::Approval(a) => approval_row(s, *a),
///     },
/// )
/// ```
pub fn timeline(model: &Model) -> Vec<TimelineItem> {
    let mut before: Vec<usize> = Vec::new();
    let mut after: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, entry) in model.work_log.iter().enumerate() {
        match &entry.after_message {
            None => before.push(i),
            Some(id) => after.entry(id.as_str()).or_default().push(i),
        }
    }
    // The timeline in order: Ok(message) or Err(work entry).
    let mut sequence: Vec<Result<usize, usize>> = before.into_iter().map(Err).collect();
    for (m, message) in model.messages.iter().enumerate() {
        sequence.push(Ok(m));
        sequence.extend(
            after
                .remove(message.id.as_str())
                .into_iter()
                .flatten()
                .map(Err),
        );
    }
    let mut orphans: Vec<usize> = after.into_values().flatten().collect();
    orphans.sort_unstable();
    sequence.extend(orphans.into_iter().map(Err));

    let pending = |entry: &WorkEntry| {
        entry
            .request
            .as_ref()
            .and_then(|r| model.approvals.iter().position(|a| &a.request == r))
    };
    let mut items = Vec::new();
    let mut run: Vec<usize> = Vec::new();
    let flush = |run: &mut Vec<usize>, items: &mut Vec<TimelineItem>| {
        if let Some(g) = group(model, std::mem::take(run)) {
            items.push(TimelineItem::Work(g));
        }
    };
    for step in sequence {
        let i = match step {
            Ok(m) => {
                flush(&mut run, &mut items);
                items.push(TimelineItem::Message(m));
                continue;
            }
            Err(i) => i,
        };
        let entry = &model.work_log[i];
        if let Some(a) = pending(entry) {
            flush(&mut run, &mut items);
            items.push(TimelineItem::Approval(a));
        } else if stands_alone(entry) {
            flush(&mut run, &mut items);
            flush(&mut vec![i], &mut items);
        } else {
            if run
                .last()
                .is_some_and(|&last| model.work_log[last].run_id != entry.run_id)
            {
                flush(&mut run, &mut items);
            }
            run.push(i);
        }
    }
    flush(&mut run, &mut items);
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        Message, MessageRole, PendingApproval, RequestId, ToolAction, WorkEntry, WorkItemKind,
    };

    fn message(id: &str) -> Message {
        Message {
            id: id.into(),
            role: MessageRole::User,
            text: id.into(),
        }
    }

    fn work(id: &str, after: &str, run: &str, action: ToolAction) -> WorkEntry {
        WorkEntry {
            id: id.into(),
            after_message: Some(after.into()),
            run_id: Some(run.into()),
            kind: WorkItemKind::Command,
            action,
            label: id.into(),
            ..WorkEntry::default()
        }
    }

    fn shape(items: &[TimelineItem]) -> Vec<String> {
        items
            .iter()
            .map(|item| match item {
                TimelineItem::Message(i) => format!("m{i}"),
                TimelineItem::Approval(i) => format!("a{i}"),
                TimelineItem::Work(g) => format!("{:?}:{}", g.shape, g.label),
            })
            .collect()
    }

    #[test]
    fn interleaves_and_groups_by_run() {
        let model = Model {
            messages: vec![message("q"), message("r")],
            work_log: vec![
                work("c1", "q", "run-1", ToolAction::Command),
                work("c2", "q", "run-1", ToolAction::Command),
                work("c3", "q", "run-2", ToolAction::Command),
                WorkEntry {
                    status: WorkStatus::Running,
                    label: "Running npm test".into(),
                    ..work("c4", "r", "run-3", ToolAction::Command)
                },
            ],
            ..Model::default()
        };
        assert_eq!(
            shape(&model.timeline()),
            [
                "m0",
                "Collapsible:Ran 2 commands",
                "Single:c3",
                "m1",
                "Live { latest: 3 }:Running npm test",
            ]
        );
    }

    #[test]
    fn pending_approvals_and_errors_stand_alone() {
        let request = RequestId("req".into());
        let model = Model {
            messages: vec![message("q")],
            work_log: vec![
                work("c1", "q", "run", ToolAction::Command),
                WorkEntry {
                    kind: WorkItemKind::ApprovalRequest,
                    request: Some(request.clone()),
                    ..work("ask", "q", "run", ToolAction::Other)
                },
                WorkEntry {
                    tone: WorkTone::Error,
                    label: "Provider crashed".into(),
                    ..work("err", "q", "run", ToolAction::Other)
                },
            ],
            approvals: vec![PendingApproval {
                request,
                ..PendingApproval::default()
            }],
            ..Model::default()
        };
        assert_eq!(
            shape(&model.timeline()),
            ["m0", "Single:c1", "a0", "Single:Provider crashed"]
        );
    }
}
