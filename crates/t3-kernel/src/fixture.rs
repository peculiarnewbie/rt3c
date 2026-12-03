//! The sample world every snapshot starts from. Keep it stable: parity captures of the web app
//! are seeded with the same projects and threads from `parity/fixture.json`; the test below
//! keeps the two in step (projects, threads, their age and sidebar section). Where the web
//! capture can't match (thread statuses), see `parity/README.md`.

use crate::model::*;

pub const NOW_MS: i64 = 1_764_763_200_000; // 2025-12-03T12:00:00Z
const MIN: i64 = 60_000;
/// Upstream `INDEFINITE_SNOOZE_UNTIL` (9999-12-31T23:59:59Z): snoozed until woken by hand.
pub const INDEFINITE_SNOOZE_MS: i64 = 253_402_300_799_000;
/// The environment every fixture thread runs in. Parity captures label the web app's
/// environment the same (`parity/fixture.json`).
pub const ENVIRONMENT_LABEL: &str = "Local";
pub const ENVIRONMENT_MACHINE: &str = "laptop";

/// A thread `mins_ago` minutes old in the fixture environment, settled nowhere: a finished
/// thread whose run ended at its last activity and that the user opened just before (so not
/// Done). Tweak the returned value for the other states.
pub fn thread(id: &str, project: &str, title: &str, status: ThreadStatus, mins_ago: i64) -> Thread {
    let at = NOW_MS - mins_ago * MIN;
    // A waiting thread's run has ended; background work or another thread holds it.
    let running = matches!(status, ThreadStatus::Running | ThreadStatus::Preparing);
    Thread {
        id: ThreadId(id.into()),
        project: ProjectId(project.into()),
        title: title.into(),
        status,
        updated_at_ms: at,
        branch: Some(format!("t3/{id}")),
        completed_at_ms: (!running).then_some(at),
        last_visited_at_ms: Some(at + MIN),
        environment_label: ENVIRONMENT_LABEL.into(),
        environment_machine: ENVIRONMENT_MACHINE.into(),
        provider: "codex".into(),
        ..Thread::default()
    }
}

/// The run ended after the user's last visit: the sidebar shows Done (or Failed for a failure).
fn unseen(mut t: Thread) -> Thread {
    t.last_visited_at_ms = t.completed_at_ms.map(|at| at - MIN);
    t
}

pub fn sample_model() -> Model {
    let p = |id: &str, name: &str| Project {
        id: ProjectId(id.into()),
        name: name.into(),
        path: format!("~/code/{name}"),
    };
    let t = thread;
    Model {
        projects: vec![p("p-web", "acme-web"), p("p-api", "acme-api")],
        // One thread per sidebar section: Working (t-1), Active (t-2, t-4), Pinned (t-3),
        // Settled (t-5), Snoozed (t-6).
        threads: vec![
            Thread {
                provider: "claudeAgent".into(),
                ..t(
                    "t-1",
                    "p-web",
                    "Fix the flaky login test",
                    ThreadStatus::Running,
                    2,
                )
            },
            t(
                "t-2",
                "p-web",
                "Dark mode for settings",
                ThreadStatus::NeedsInput,
                40,
            ),
            Thread {
                pinned_at_ms: Some(NOW_MS - 25 * 60 * MIN),
                ..unseen(t(
                    "t-3",
                    "p-web",
                    "Bump Vite to 8",
                    ThreadStatus::Idle,
                    60 * 26,
                ))
            },
            unseen(t(
                "t-4",
                "p-api",
                "Rate limit the upload route",
                ThreadStatus::Failed,
                15,
            )),
            Thread {
                settled: true,
                settled_at_ms: Some(NOW_MS - 60 * 24 * 6 * MIN),
                ..t(
                    "t-5",
                    "p-api",
                    "Explain the auth middleware",
                    ThreadStatus::Idle,
                    60 * 24 * 6,
                )
            },
            Thread {
                snoozed_until_ms: Some(INDEFINITE_SNOOZE_MS),
                ..t(
                    "t-6",
                    "p-api",
                    "Upgrade the CI runners",
                    ThreadStatus::Idle,
                    60 * 3,
                )
            },
        ],
        messages: vec![
            Message {
                id: "m-1".into(),
                role: MessageRole::User,
                text: "The login test fails about one run in five. Can you find out why?".into(),
            },
            Message {
                id: "m-2".into(),
                role: MessageRole::Assistant,
                text: "The test clicks Sign in before the form has hydrated. I'll wait for the \
                       form's ready marker before clicking, then run it 50 times to confirm."
                    .into(),
            },
        ],
        now_ms: NOW_MS,
    }
}

/// One active thread per status the sample model leaves out, for the sidebar's status scene.
/// The web capture has no counterpart: its replayed threads all finish.
pub fn status_showcase() -> Vec<Thread> {
    let t = |n: usize, title: &str, status: ThreadStatus, mins_ago: i64| {
        thread(&format!("t-s{n}"), "p-web", title, status, mins_ago)
    };
    let mut woke = t(9, "Retry the nightly export", ThreadStatus::Idle, 60 * 5);
    woke.snoozed_until_ms = Some(NOW_MS - 30 * MIN);
    vec![
        t(1, "Approve the schema migration", ThreadStatus::Approval, 3),
        t(2, "Guest asks about pricing copy", ThreadStatus::Request, 4),
        t(3, "Set up the docs worktree", ThreadStatus::Preparing, 1),
        t(4, "Wait for the e2e subagent", ThreadStatus::Waiting, 6),
        t(
            5,
            "Summarise last week's incidents",
            ThreadStatus::Limited,
            9,
        ),
        t(6, "Sync the remote fixtures", ThreadStatus::Connecting, 12),
        t(
            7,
            "Profile the image pipeline",
            ThreadStatus::Reconnecting,
            20,
        ),
        t(8, "Benchmark on the build box", ThreadStatus::Offline, 35),
        woke,
        unseen(t(10, "Rename the billing module", ThreadStatus::Idle, 50)),
        t(11, "Tidy the README", ThreadStatus::Idle, 70),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `parity/fixture.json` seeds the web app for parity captures; it must describe this model.
    #[test]
    fn parity_fixture_matches() {
        let json = include_str!("../../../parity/fixture.json");
        let m = sample_model();
        for p in &m.projects {
            assert!(
                json.contains(&format!(r#""id": "{}", "name": "{}""#, p.id.0, p.name)),
                "parity/fixture.json lacks project {}",
                p.name
            );
        }
        for t in &m.threads {
            let row = format!(
                r#""id": "{}", "project": "{}", "title": "{}""#,
                t.id.0, t.project.0, t.title
            );
            let mins = format!(r#""minsAgo": {},"#, (NOW_MS - t.updated_at_ms) / 60_000);
            let at = json
                .find(&row)
                .unwrap_or_else(|| panic!("parity/fixture.json lacks thread {}", t.title));
            let entry = &json[at..json[at..].find('}').map_or(json.len(), |e| at + e)];
            assert!(entry.contains(&mins), "{}: minsAgo differs", t.title);
            let section = if t.pinned_at_ms.is_some() {
                Some("pinned")
            } else if t.settled {
                Some("settled")
            } else if t.snoozed_until_ms.is_some() {
                Some("snoozed")
            } else {
                None
            };
            match section {
                Some(section) => assert!(
                    entry.contains(&format!(r#""section": "{section}""#)),
                    "{}: section differs",
                    t.title
                ),
                None => assert!(!entry.contains(r#""section""#), "{}: section", t.title),
            }
            assert_eq!(t.environment_label, ENVIRONMENT_LABEL);
        }
        assert!(
            json.contains(&format!(
                r#""environment": {{ "label": "{ENVIRONMENT_LABEL}", "machine": "{ENVIRONMENT_MACHINE}" }}"#
            )),
            "parity/fixture.json environment differs"
        );
        for msg in &m.messages {
            let escaped = msg.text.replace('"', "\\\"");
            assert!(
                json.contains(&escaped),
                "parity/fixture.json lacks message {:?}",
                msg.id
            );
        }
    }
}
