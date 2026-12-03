//! The timelines of the extra fixture threads: [`WORK_THREAD`] mixes messages with grouped work
//! (running, completed and failed entries, several icons), [`APPROVAL_THREAD`] waits on a
//! command approval.

use super::{MIN, NOW_MS};
use crate::model::*;

/// "Make the login test reliable": three turns of work, the last still running.
pub const WORK_THREAD: &str = "t-work";
/// "Approve the schema migration": a command waits for approval.
pub const APPROVAL_THREAD: &str = "t-approval";

fn message(id: &str, role: MessageRole, text: &str) -> Message {
    Message {
        id: id.into(),
        role,
        text: text.into(),
    }
}

/// A completed tool call `mins_ago` minutes old in `run`, after message `after`.
fn entry(id: &str, after: &str, run: &str, mins_ago: i64) -> WorkEntry {
    WorkEntry {
        id: id.into(),
        run_id: Some(run.into()),
        after_message: Some(after.into()),
        created_at_ms: NOW_MS - mins_ago * MIN,
        ..WorkEntry::default()
    }
}

fn read(id: &str, after: &str, run: &str, mins_ago: i64, path: &str) -> WorkEntry {
    WorkEntry {
        action: ToolAction::Read,
        icon: WorkIcon::Eye,
        label: format!("Read {path}"),
        read_files: vec![path.into()],
        ..entry(id, after, run, mins_ago)
    }
}

fn command(id: &str, after: &str, run: &str, mins_ago: i64, cmd: &str) -> WorkEntry {
    WorkEntry {
        kind: WorkItemKind::Command,
        action: ToolAction::Command,
        icon: WorkIcon::Terminal,
        label: cmd.into(),
        command: Some(cmd.into()),
        ..entry(id, after, run, mins_ago)
    }
}

fn edit(id: &str, after: &str, run: &str, mins_ago: i64, files: &[&str]) -> WorkEntry {
    let label = match files {
        [one] => format!("Edited {one}"),
        _ => format!("Edited {} files", files.len()),
    };
    WorkEntry {
        kind: WorkItemKind::FileChange,
        action: ToolAction::Edit,
        icon: WorkIcon::SquarePen,
        label,
        changed_files: files.iter().map(|f| f.to_string()).collect(),
        ..entry(id, after, run, mins_ago)
    }
}

pub fn work_messages() -> Vec<Message> {
    vec![
        message(
            "w-m1",
            MessageRole::User,
            "The login test fails about one run in five. Find out why and fix it.",
        ),
        message(
            "w-m2",
            MessageRole::Assistant,
            "The test clicks Sign in before the form has hydrated. I made it wait for the form's \
             ready marker and ran it 50 times without a failure.",
        ),
        message(
            "w-m3",
            MessageRole::User,
            "Great. Also drop the old wait helper and move the user fixtures next to the others.",
        ),
    ]
}

pub fn work_log() -> Vec<WorkEntry> {
    vec![
        // Turn 1: reading, searching and a failing test run, grouped under one header.
        WorkEntry {
            kind: WorkItemKind::Reasoning,
            tone: WorkTone::Thinking,
            icon: WorkIcon::Brain,
            label: "Thinking".into(),
            detail: Some(
                "**Reading the test**\n\nA one-in-five failure smells like a race between the \
                 click and hydration. I'll read the test and the form first."
                    .into(),
            ),
            ..entry("w-e1", "w-m1", "r-1", 30)
        },
        read("w-e2", "w-m1", "r-1", 30, "src/login.test.ts"),
        read("w-e3", "w-m1", "r-1", 29, "src/form.ts"),
        WorkEntry {
            kind: WorkItemKind::FileSearch,
            action: ToolAction::CodeSearch,
            icon: WorkIcon::Search,
            label: "Searched code for hydrated".into(),
            ..entry("w-e4", "w-m1", "r-1", 29)
        },
        WorkEntry {
            output_failed: true,
            detail: Some(
                "FAIL src/login.test.ts\n  ✕ signs in (5012 ms)\n    Timed out waiting for \
                 /dashboard\n\nProcess exited with exit code 1"
                    .into(),
            ),
            ..command("w-e5", "w-m1", "r-1", 28, "npm test -- login --repeat 10")
        },
        // Turn 2: two edits and a passing run.
        edit(
            "w-e6",
            "w-m2",
            "r-2",
            20,
            &["src/login.test.ts", "src/form.ts"],
        ),
        WorkEntry {
            detail: Some("Tests: 50 passed, 50 total".into()),
            ..command("w-e7", "w-m2", "r-2", 18, "npm test -- login --repeat 50")
        },
        WorkEntry {
            kind: WorkItemKind::WebSearch,
            action: ToolAction::Search,
            icon: WorkIcon::Globe,
            label: "Searched the web for playwright wait for hydration".into(),
            ..entry("w-e8", "w-m2", "r-2", 17)
        },
        // Turn 3, still running: a declined call, an edit, a rename, then a running test.
        WorkEntry {
            status: WorkStatus::Declined,
            detail: Some("The user declined this command.".into()),
            ..command("w-e9", "w-m3", "r-3", 3, "rm -rf test/fixtures")
        },
        edit("w-e10", "w-m3", "r-3", 2, &["src/legacyWait.ts"]),
        command(
            "w-e11",
            "w-m3",
            "r-3",
            2,
            "git mv test/fixtures/users.json test/fixture-data/users.json",
        ),
        WorkEntry {
            status: WorkStatus::Running,
            label: "Running npm test".into(),
            ..command("w-e12", "w-m3", "r-3", 1, "npm test")
        },
    ]
}

pub fn approval_messages() -> Vec<Message> {
    vec![message(
        "a-m1",
        MessageRole::User,
        "Add a created_at column to uploads and run the migration on staging.",
    )]
}

pub const APPROVAL_REQUEST: &str = "req-migrate";

pub fn approval_log() -> Vec<WorkEntry> {
    vec![
        read("a-e1", "a-m1", "r-a", 4, "db/migrations/0041_uploads.sql"),
        edit(
            "a-e2",
            "a-m1",
            "r-a",
            3,
            &["db/migrations/0042_uploads_created_at.sql"],
        ),
        WorkEntry {
            kind: WorkItemKind::ApprovalRequest,
            icon: WorkIcon::MessageCircle,
            label: "Approval requested".into(),
            request: Some(RequestId(APPROVAL_REQUEST.into())),
            ..entry("a-e3", "a-m1", "r-a", 3)
        },
    ]
}

pub fn approvals() -> Vec<PendingApproval> {
    vec![PendingApproval {
        request: RequestId(APPROVAL_REQUEST.into()),
        kind: ApprovalKind::Command,
        created_at_ms: NOW_MS - 3 * MIN,
        detail: Some("npm run db:migrate -- --env staging".into()),
        reason: Some("Applies 0042_uploads_created_at.sql to the staging database.".into()),
        app_name: None,
        options: default_approval_options(),
        can_respond: true,
        full_access_override: None,
    }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AppState;

    fn rows(id: &str) -> Vec<String> {
        let mut s = AppState {
            model: super::super::sample_model(),
            ..AppState::default()
        };
        super::super::open_thread(&mut s, id);
        s.model
            .timeline()
            .iter()
            .map(|item| match item {
                TimelineItem::Message(i) => s.model.messages[*i].id.clone(),
                TimelineItem::Approval(i) => {
                    format!("approval {}", s.model.approvals[*i].request.0)
                }
                TimelineItem::Work(g) => {
                    format!("{:?} {:?} {} failed={}", g.shape, g.icon, g.label, g.failed)
                }
            })
            .collect()
    }

    #[test]
    fn work_thread_timeline() {
        assert_eq!(
            rows(WORK_THREAD),
            [
                "w-m1",
                "Collapsible Hammer Read 2 files, ran 1 command, and performed 1 other action failed=true",
                "w-m2",
                "Collapsible Hammer Changed 2 files, ran 1 command, and performed 1 other action failed=false",
                "w-m3",
                "Live { latest: 11 } Terminal Running npm test failed=false",
            ]
        );
    }

    #[test]
    fn approval_thread_timeline() {
        assert_eq!(
            rows(APPROVAL_THREAD),
            [
                "a-m1",
                "Collapsible Hammer Read 1 file and changed 1 file failed=false",
                "approval req-migrate",
            ]
        );
    }
}
