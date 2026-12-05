//! Scene data for the timeline: the plain-text cards' states, the Markdown constructs and the
//! work-log groups (`t-work`). Upstream's ChatMarkdown is exercised by
//! `apps/web/src/components/ChatMarkdown.tsx` at `UPSTREAM`; each scene below is one construct a
//! reader can compare against the web app.

use t3_kernel::{
    AppState, ApprovalDecision, ApprovalKind, ApprovalOption, FullAccessOverride, Message,
    MessageRole, PendingApproval, RequestId, TimelineItem, WorkEntry, WorkIcon, WorkItemKind,
    WorkStatus, WorkTone, default_approval_options, fixture,
};

use crate::approval::{ApprovalState, State as ApprovalMenu};
use crate::work::WorkLogState;

fn message(id: &str, role: MessageRole, text: &str) -> Message {
    Message {
        id: id.into(),
        role,
        text: text.into(),
    }
}

fn user(text: &str) -> Message {
    message("markdown-user", MessageRole::User, text)
}

fn assistant(text: &str) -> Message {
    message("markdown-assistant", MessageRole::Assistant, text)
}

fn pair(question: &str, answer: &str) -> Vec<Message> {
    vec![user(question), assistant(answer)]
}

pub fn empty(s: &mut AppState) {
    s.model.messages.clear();
}

pub fn markdown_empty(s: &mut AppState) {
    s.model.messages.clear();
}

pub fn long_text(s: &mut AppState) {
    s.model.messages = vec![
        Message {
            id: "long-user".into(),
            role: MessageRole::User,
            text: "The last release notes were hard to scan: every fix sits in one long paragraph, \
                   so the upgrade checklist and the breaking changes blur together. Could you \
                   rewrite them as a short summary first, then a section per change with the \
                   migration step beside it? Keep the version numbers and the links, and leave \
                   out the internal ticket ids this time.\n\nA second paragraph so the bubble has \
                   to wrap and grow rather than stay on one line."
                .into(),
        },
        Message {
            id: "long-assistant".into(),
            role: MessageRole::Assistant,
            text: "Here is a tighter structure for the release notes.\n\nSummary: two sentences on \
                   what changed for people upgrading from the previous version, naming the one \
                   change that needs action.\n\nBreaking changes: one heading per change, the new \
                   call beside the old one, and the migration step in a sentence. Everything that \
                   only renames or moves stays in a short paragraph underneath.\n\nFixes and \
                   additions follow in separate lists, ordered by what a reader is most likely to \
                   hit, with links to the pull requests and no internal ticket ids."
                .into(),
        },
    ];
}

pub fn many(s: &mut AppState) {
    let mut messages = Vec::with_capacity(80);
    for i in 0..70 {
        // One reply per question, so every assistant message is the terminal reply of its run,
        // as the meta line below it is drawn for.
        let is_user = i % 2 == 0;
        let text = if is_user {
            format!(
                "Question {}: can you check the {} path and tell me what changed?",
                i / 2 + 1,
                ["login", "upload", "settings", "billing"][i % 4]
            )
        } else {
            format!(
                "Reply {i}: the {} path is fine now. I moved the guard before the first await, \
                 added a regression test, and ran the suite twice without a failure.",
                ["login", "upload", "settings", "billing"][i % 4]
            )
        };
        messages.push(Message {
            id: format!("many-{i}"),
            role: if is_user {
                MessageRole::User
            } else {
                MessageRole::Assistant
            },
            text,
        });
    }
    s.model.messages = messages;
}

/// A realistic reply that uses every construct ChatMarkdown supports.
pub fn markdown_default(s: &mut AppState) {
    s.model.messages = pair(
        "Can you make the login test stop flaking? It failed **4 times** in 20 runs.",
        r#"## What changed

The test clicks *Sign in* before React has attached the handler. `waitForHydration()` resolves one frame too early, so the click lands on an inert button.

**Fix:** wait for `data-ready="true"`, then retry once if the form has not navigated.

- keep the existing `fill` helper
- assert the button is enabled first
- run the test 50 times

```ts
test("signs in", async ({ page }) => {
  await page.goto("/login");
  await expect(page.locator("form[data-ready]")).toBeVisible();
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page).toHaveURL("/dashboard");
});
```

| Run | Before | After |
| --- | ---: | ---: |
| 1 | 4 failures | 0 |
| 2 | 3 failures | 0 |
| 3 | 5 failures | 0 |

> The suite is green for the first time in three weeks.

The change is in [the pull request](https://example.com/acme-web/pull/412); notes are in `docs/testing.md`."#,
    );
}

/// The default Markdown conversation in the light theme, for its own snapshot.
pub fn markdown_light(s: &mut AppState) {
    markdown_default(s);
    s.dark = false;
}

pub fn markdown_headings(s: &mut AppState) {
    s.model.messages = pair(
        "Show me every heading level.",
        r#"# Release notes

A short paragraph under the title, with `inline code` and a [link](https://example.com).

## 2.4.0

### Fixes

#### Composer

##### Attachments

###### Legacy notes

The last level is the quiet one."#,
    );
}

pub fn markdown_lists(s: &mut AppState) {
    s.model.messages = pair(
        "List the folders and then the steps.",
        r#"- Inbox
  - unread
    - mentions
  - starred
- Drafts
- Sent

1. Reproduce the failure
2. Bisect the commits
   1. narrow to the renderer
   2. narrow to the store
3. Add the regression test

- [x] write the failing test
- [x] fix the guard
- [ ] run the suite on CI
- [ ] merge"#,
    );
}

pub fn markdown_code(s: &mut AppState) {
    s.model.messages = pair(
        "Show the code block styles, including a long line.",
        r#"A Rust block:

```rust
fn main() {
    let mut counts = std::collections::BTreeMap::new();
    for word in "the quick brown fox".split_whitespace() {
        *counts.entry(word).or_insert(0) += 1;
    }
    println!("{counts:?}");
}
```

A TypeScript block:

```ts
type Reply = { id: string; text: string };

export function latest(replies: Reply[]): Reply | undefined {
  return replies.at(-1);
}
```

JSON and shell:

```json
{
  "name": "acme-web",
  "scripts": { "test": "vitest" }
}
```

```bash
for i in $(seq 1 50); do
  pnpm test login.test.ts --repeat-each=1 || exit 1
done
```

A fence with no language:

```text
Run 1: 0 failures
Run 2: 0 failures
```

A long line, so the wrap toggle has something to do:

```text
A single unwrapped code line that is long enough to run past the chat lane's right edge, so the wrap button has something to do.
```"#,
    );
}

pub fn markdown_table(s: &mut AppState) {
    s.model.messages = pair(
        "Show a table with numbers and a wide one.",
        r#"| Path | Method | Status | Latency |
| --- | --- | ---: | ---: |
| `/login` | `POST` | 200 | 41 ms |
| `/upload` | `POST` | 413 | 1.2 s |
| `/settings` | `PATCH` | 204 | 18 ms |

A wide table scrolls sideways instead of squeezing its columns into single letters:

| Route | Handler | Auth | Cache | Rate limit | Owner | Notes |
| --- | --- | --- | --- | --- | --- | --- |
| `/login` | `loginHandler` | public | no | 10 / min | auth | Sets the session cookie |
| `/upload` | `uploadHandler` | session | no | 20 / hour | files | 25 MB limit |
| `/settings` | `settingsHandler` | session | private | 60 / min | web | Partial updates |"#,
    );
}

pub fn markdown_links(s: &mut AppState) {
    s.model.messages = pair(
        "Where are the notes?",
        r#"A [relative link](../docs/testing.md), an [absolute one](https://example.com/docs), and an autolink <https://example.com/releases>.

A bare URL https://example.com/acme-web/pull/412 is linked too. A [link with **bold** text](https://example.com) keeps its styling."#,
    );
}

pub fn markdown_inline(s: &mut AppState) {
    s.model.messages = pair(
        "Show the inline styles.",
        r#"Text with **bold**, *italic*, ***both***, ~~struck~~, and `inline code`.

**`bold code`** keeps the same code size inside the bold run.

A soft line break
stays a space.

Two trailing spaces force a hard break  
inside the same paragraph."#,
    );
}

pub fn markdown_user(s: &mut AppState) {
    s.model.messages = vec![message(
        "markdown-user",
        MessageRole::User,
        r#"Please check these before you touch the test:

- `login.ts` waits **after** the first await
- the assertion at [line 42](https://example.com/login.test.ts#L42) runs too early

```ts
const ready = await page.locator("form[data-ready]").count();
```"#,
    )];
}

pub fn markdown_long_text(s: &mut AppState) {
    s.model.messages = pair(
        "Give me the full migration guide, not the summary.",
        r#"# Migrating to the new client

The old client kept its connection state in three places: the socket, a module-level boolean, and a `useEffect` cleanup that raced the reconnect timer. The new client has one owner, `Connection`, and everything else reads from it. That is the whole migration; the rest of this page is what changes at each call site.

## Opening a connection

Call `connect()` once, from the app root. It returns a handle whose `state` is a `Live` value, so a component can read it without subscribing or re-rendering the whole tree. If you used `useConnection()` before, replace the hook with the handle and pass it down; the hook is gone, and deliberately so, because a second call would open a second socket.

## Sending a request

`send()` takes the request and returns a promise for the reply. There is no queue in the client any more: the server orders the requests it receives, and the client's job is only to deliver them in call order. If a request is still unsent when the handle closes, the promise rejects with `ConnectionClosed` rather than hanging forever.

- `send()` never retries on its own; retries are a caller's policy.
- A rejected promise carries the server's error, not a string.
- Closing the handle rejects everything still in flight, in call order.

## Handling reconnects

The server replays events from the last acknowledged sequence number, so a reconnect does not need any client-side reconciliation. Keep the sequence number in the handle, not in your store. If you were persisting it, delete that field; the next `connect()` establishes a fresh baseline and an old number would make the server replay history the store already has.

> The one exception is a cold start from a persisted cache. There the cached sequence number is a lower bound, and the first replay may repeat events the cache already applied. Apply them again: every event carries an id, so a duplicate is cheap and a gap is not.

## What still differs

Attachments and previews keep their own stores; they are not part of the connection and do not need to migrate. The editor's draft cache also stays where it is. Everything that used to listen for a reconnect to flush local state can drop that listener: `Connection` flushes the outgoing queue before it reports `open` the second time."#,
    );
}

pub fn markdown_many(s: &mut AppState) {
    let mut messages = Vec::with_capacity(80);
    for i in 0..70 {
        let is_user = i % 2 == 0;
        let area = ["login", "upload", "settings", "billing"][i % 4];
        let text = if is_user {
            format!(
                "Question {}: can you check the **{area}** path and tell me what changed?",
                i / 2 + 1
            )
        } else if i % 6 == 1 {
            format!(
                "### {area}\n\nReply {i}: the `{area}` guard now runs before the first await.\n\n- \
                 regression test added\n- suite run twice\n\n```ts\nawait expect(page).toHaveURL(\"/{area}\");\n```"
            )
        } else {
            format!(
                "Reply {i}: the `{area}` path is fine now. I moved the guard before the first \
                 await, added a regression test, and ran the suite twice without a failure.\n\n\
                 | Check | Result |\n| --- | --- |\n| lint | pass |\n| tests | pass |"
            )
        };
        messages.push(Message {
            id: format!("markdown-many-{i}"),
            role: if is_user {
                MessageRole::User
            } else {
                MessageRole::Assistant
            },
            text,
        });
    }
    s.model.messages = messages;
}

// ---------------------------------------------------------------------------------------------
// Work-log scenes: the fixture thread `t-work` (three turns, the last still running), with the
// group and entry states a reader can reach by pressing rows.

/// Every work group in the open thread, in timeline order.
fn work_group_ids(s: &AppState) -> Vec<String> {
    s.model
        .timeline()
        .into_iter()
        .filter_map(|item| match item {
            TimelineItem::Work(group) => Some(group.id),
            _ => None,
        })
        .collect()
}

fn open_work_thread(s: &mut AppState) {
    fixture::open_thread(s, fixture::WORK_THREAD);
}

/// `t-work` as it first opens: every group closed, only the rows between messages.
pub fn work_default(s: &mut AppState) {
    open_work_thread(s);
}

/// `t-work` with every group header pressed open: all entries listed, none of their details.
pub fn work_expanded(s: &mut AppState) {
    open_work_thread(s);
    s.slots.get_mut::<WorkLogState>().expanded_groups = work_group_ids(s);
}

/// The live group open on its own: the declined command, the edit, the rename and the running test.
pub fn work_live(s: &mut AppState) {
    open_work_thread(s);
    let id = work_group_ids(s).pop();
    if let Some(id) = id {
        s.slots.get_mut::<WorkLogState>().expanded_groups = vec![id];
    }
}

/// The live group with a thought in it, so the closed row carries the live thought line above the
/// running entry (`LiveWorkEntryTimelineRow`).
pub fn work_live_thought(s: &mut AppState) {
    open_work_thread(s);
    let thought = WorkEntry {
        id: "w-thought".into(),
        run_id: Some("r-3".into()),
        after_message: Some("w-m3".into()),
        created_at_ms: fixture::NOW_MS - 90_000,
        kind: WorkItemKind::Reasoning,
        tone: WorkTone::Thinking,
        icon: WorkIcon::Brain,
        label: "Thinking".into(),
        detail: Some(
            "**Checking the fixture rename**\n\nThe files now live next to the others, so the \
             import in the login test needs the new path. I'll run the suite once the move is in."
                .into(),
        ),
        ..WorkEntry::default()
    };
    match s.model.work_log.iter().position(|e| e.id == "w-e12") {
        Some(at) => s.model.work_log.insert(at, thought),
        None => s.model.work_log.push(thought),
    }
}

/// Every group open and the entries with output or files open: command output, an edit's files
/// and a passing run's result.
pub fn work_entry_detail(s: &mut AppState) {
    work_expanded(s);
    s.slots.get_mut::<WorkLogState>().expanded_entries =
        ["w-e5", "w-e6", "w-e7"].map(String::from).to_vec();
}

/// An error entry after the running turn: the destructive row upstream draws for a failed run.
pub fn work_error(s: &mut AppState) {
    open_work_thread(s);
    s.model.work_log.push(WorkEntry {
        id: "w-error".into(),
        run_id: Some("r-4".into()),
        after_message: Some("w-m3".into()),
        created_at_ms: fixture::NOW_MS - 20_000,
        kind: WorkItemKind::Error,
        tone: WorkTone::Error,
        status: WorkStatus::Failed,
        icon: WorkIcon::CircleAlert,
        label: "The provider run failed".into(),
        detail: Some(
            "The connection closed while the model was responding. The thread can continue from \
             the last message."
                .into(),
        ),
        ..WorkEntry::default()
    });
}

/// `t-work` in the light theme.
pub fn work_light(s: &mut AppState) {
    open_work_thread(s);
    s.dark = false;
}

// ---------------------------------------------------------------------------------------------
// Approval scenes: the fixture thread `t-approval` (one command waiting for approval), with the
// row states a reader can meet: a whole request, an empty one, long text, many requests, app
// access with a full-access override, a gone provider and the open More menu.

fn open_approval_thread(s: &mut AppState) {
    fixture::open_thread(s, fixture::APPROVAL_THREAD);
}

fn approval_entry(id: &str, request: &str, mins_ago: i64) -> WorkEntry {
    WorkEntry {
        id: id.into(),
        run_id: Some("r-a".into()),
        after_message: Some("a-m1".into()),
        created_at_ms: fixture::NOW_MS - mins_ago * 60_000,
        kind: WorkItemKind::ApprovalRequest,
        icon: WorkIcon::MessageCircle,
        label: "Approval requested".into(),
        request: Some(RequestId(request.into())),
        ..WorkEntry::default()
    }
}

/// `t-approval` as it first opens: the migration command waits for an answer.
pub fn approval_default(s: &mut AppState) {
    open_approval_thread(s);
}

/// A request with no detail: the row names the kind instead ("Command approval").
pub fn approval_empty(s: &mut AppState) {
    open_approval_thread(s);
    if let Some(approval) = s.model.approvals.first_mut() {
        approval.detail = None;
        approval.reason = None;
        approval.app_name = None;
    }
}

/// A command and a reason long enough to fill the box past its `max-h-40`, with a named
/// character run (the right-to-left override) and a long unbroken token.
pub fn approval_long_text(s: &mut AppState) {
    open_approval_thread(s);
    if let Some(approval) = s.model.approvals.first_mut() {
        approval.detail = Some(
            "pnpm exec sqlite3 data/staging.db <<'SQL'\n\
             \u{202E}PRAGMA foreign_keys = OFF;\n\
             BEGIN TRANSACTION;\n\
             ALTER TABLE uploads ADD COLUMN created_at TEXT NOT NULL DEFAULT (datetime('now'));\n\
             CREATE INDEX uploads_created_at_idx ON uploads (created_at);\n\
             UPDATE uploads SET created_at = datetime('now') WHERE created_at IS NULL;\n\
             CREATE TRIGGER uploads_created_at_default AFTER INSERT ON uploads\n\
               BEGIN UPDATE uploads SET created_at = datetime('now') WHERE rowid = new.rowid; END;\n\
             COMMIT;\n\
             PRAGMA foreign_keys = ON;\n\
             SQL\n\
             ./scripts/backfill-created-at.ts --batch-size=5000 --concurrency=4 --dry-run=false\n\
             a_single_unbroken_token_that_is_long_enough_to_wrap_inside_the_fixed_layout_box_anywhere"
                .into(),
        );
        approval.reason = Some(
            "Applies 0042_uploads_created_at.sql to the staging database, backfills every existing \
             row in batches, and installs a trigger for new uploads. The write takes about four \
             minutes; the app keeps serving reads while it runs."
                .into(),
        );
    }
}

/// Text past `APPROVAL_TEXT_LIMIT` (100,000 UTF-16 units): the row shows its beginning and its
/// end, with a note of how much is left out.
pub fn approval_cut_text(s: &mut AppState) {
    open_approval_thread(s);
    if let Some(approval) = s.model.approvals.first_mut() {
        let mut text = String::with_capacity(100_500);
        text.push_str("pnpm exec node ./scripts/backfill-created-at.ts --all \\\n");
        text.push_str(&"x".repeat(100_100));
        text.push_str("\\\n--commit\n");
        approval.detail = Some(text);
        approval.reason = Some("The text is longer than a card draws in full.".into());
    }
}

/// Four requests waiting at once: each stands alone in the timeline, in the order they were asked.
pub fn approval_many(s: &mut AppState) {
    open_approval_thread(s);
    let kinds = [
        ApprovalKind::FileChange,
        ApprovalKind::FileRead,
        ApprovalKind::Command,
    ];
    let details = [
        "Edit db/migrations/0042_uploads_created_at.sql",
        "Read ~/.config/acme/staging.env",
        "npm run db:backfill -- --env staging",
    ];
    for (i, (kind, detail)) in kinds.into_iter().zip(details).enumerate() {
        let request = format!("req-many-{i}");
        s.model.work_log.push(approval_entry(
            &format!("a-many-{i}"),
            &request,
            2 - i as i64,
        ));
        s.model.approvals.push(PendingApproval {
            request: RequestId(request),
            kind,
            created_at_ms: fixture::NOW_MS - (2 - i as i64) * 60_000,
            detail: Some(detail.into()),
            reason: None,
            app_name: None,
            options: default_approval_options(),
            can_respond: true,
            full_access_override: None,
        });
    }
}

/// An app access request with an app name, a reason and a full-access override, and a provider
/// option that carries a warning.
pub fn approval_app_access(s: &mut AppState) {
    open_approval_thread(s);
    if let Some(approval) = s.model.approvals.first_mut() {
        approval.kind = ApprovalKind::AppAccess;
        approval.detail = Some("Linear (MCP) wants to read this thread's messages.".into());
        approval.app_name = Some("Linear".into());
        approval.reason = Some(
            "The app asked for the thread so it can file the migration as an issue. Access lasts \
             until the run ends."
                .into(),
        );
        approval.full_access_override = Some(FullAccessOverride::AskRule);
        approval.options = vec![
            ApprovalOption {
                decision: ApprovalDecision::Cancel,
                label: "Cancel".into(),
                warning: None,
            },
            ApprovalOption {
                decision: ApprovalDecision::Decline,
                label: "Decline".into(),
                warning: None,
            },
            ApprovalOption {
                decision: ApprovalDecision::AcceptForSession,
                label: "Always allow this session".into(),
                warning: Some(
                    "Allows every app in this thread for the rest of the session.".into(),
                ),
            },
            ApprovalOption {
                decision: ApprovalDecision::Accept,
                label: "Approve".into(),
                warning: Some("Shares the whole thread, including earlier turns.".into()),
            },
        ];
    }
}

/// The provider process is gone: the row says so and offers no answers.
pub fn approval_provider_gone(s: &mut AppState) {
    open_approval_thread(s);
    if let Some(approval) = s.model.approvals.first_mut() {
        approval.can_respond = false;
    }
}

/// The More menu open, above the trigger at the row's end.
pub fn approval_menu(s: &mut AppState) {
    open_approval_thread(s);
    s.slots.get_mut::<ApprovalState>().menu = ApprovalMenu::Open {
        request: fixture::APPROVAL_REQUEST.into(),
    };
}

/// The approval row in the light theme.
pub fn approval_light(s: &mut AppState) {
    open_approval_thread(s);
    s.dark = false;
}

// ---------------------------------------------------------------------------------------------
// Working-row scenes: the running thread `t-1`, whose turn started 2 minutes before the
// fixture's now ("Working for 2m 0s"), and the same turn once it has finished.

/// `t-1` open while its turn runs: the working row sits above the reply.
pub fn working_default(s: &mut AppState) {
    fixture::open_thread(s, "t-1");
}

/// `t-1` after its turn finished: upstream drops the working row and shows the reply alone.
pub fn working_finished(s: &mut AppState) {
    fixture::open_thread(s, "t-1");
    if let Some(thread) = s.model.threads.iter_mut().find(|t| t.id.0 == "t-1") {
        thread.status = t3_kernel::ThreadStatus::Idle;
        thread.completed_at_ms = Some(fixture::NOW_MS);
        thread.turn_started_at_ms = None;
    }
}

/// [`working_default`] in the light theme.
pub fn working_light(s: &mut AppState) {
    working_default(s);
    s.dark = false;
}

/// A running turn the server has not dated yet: upstream reads "Working...".
pub fn working_unknown_start(s: &mut AppState) {
    working_default(s);
    if let Some(thread) = s.model.threads.iter_mut().find(|t| t.id.0 == "t-1") {
        thread.turn_started_at_ms = None;
    }
}
