//! The sample world every snapshot starts from. Keep it stable: parity captures of the web app
//! are seeded with the same projects and threads from `parity/fixture.json`; the test below
//! keeps the two in step. Where the web capture can't match (thread statuses), see
//! `parity/README.md`.

use crate::model::*;

pub const NOW_MS: i64 = 1_764_763_200_000; // 2025-12-03T12:00:00Z

pub fn sample_model() -> Model {
    let p = |id: &str, name: &str| Project {
        id: ProjectId(id.into()),
        name: name.into(),
        path: format!("~/code/{name}"),
    };
    let t = |id: &str, project: &str, title: &str, status: ThreadStatus, mins_ago: i64| Thread {
        id: ThreadId(id.into()),
        project: ProjectId(project.into()),
        title: title.into(),
        status,
        updated_at_ms: NOW_MS - mins_ago * 60_000,
        branch: Some(format!("t3/{id}")),
    };
    Model {
        projects: vec![p("p-web", "acme-web"), p("p-api", "acme-api")],
        threads: vec![
            t(
                "t-1",
                "p-web",
                "Fix the flaky login test",
                ThreadStatus::Running,
                2,
            ),
            t(
                "t-2",
                "p-web",
                "Dark mode for settings",
                ThreadStatus::NeedsInput,
                40,
            ),
            t(
                "t-3",
                "p-web",
                "Bump Vite to 8",
                ThreadStatus::Idle,
                60 * 26,
            ),
            t(
                "t-4",
                "p-api",
                "Rate limit the upload route",
                ThreadStatus::Failed,
                15,
            ),
            t(
                "t-5",
                "p-api",
                "Explain the auth middleware",
                ThreadStatus::Idle,
                60 * 24 * 6,
            ),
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
        }
        for msg in &m.messages {
            let escaped = msg.text.replace('"', "\\\"");
            assert!(json.contains(&escaped), "parity/fixture.json lacks message {:?}", msg.id);
        }
    }
}
