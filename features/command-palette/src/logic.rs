//! The command palette's data: rows, groups, how they are built from the model, and the state
//! the dialog keeps. Ported from upstream `apps/web/src/components/CommandPalette.logic.ts`
//! (T3 Code 23edd5bf83), with the parts that need data rt3c has no model for left out.

use rune::TextEdit;
use t3_kernel::{AppState, Intent, Project, ProjectId, Thread, ThreadId};

use crate::search::ThreadSubject;

/// Upstream `RECENT_THREAD_LIMIT`.
pub const RECENT_THREAD_LIMIT: usize = 12;
/// Upstream `PALETTE_THREAD_LIMIT` and `PALETTE_SECONDARY_LIMIT`.
pub const PALETTE_THREAD_LIMIT: usize = 20;
pub const PALETTE_SECONDARY_LIMIT: usize = 3;

/// The icon a row draws. Upstream passes a lucide element; the feature maps these to its own
/// SVG bodies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RowIcon {
    #[default]
    None,
    Message,
    SquarePen,
    FileSearch,
    TextSearch,
    FolderPlus,
    Folder,
    Settings,
    Chart,
    Monitor,
    Plug,
    Rotate,
}

/// What running an action should do. Anything the app has no intent for is [`Run::None`] and
/// stays listed but inert, as upstream lists actions before their feature lands.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Run {
    #[default]
    None,
    SelectThread(ThreadId),
    NewThread(ProjectId),
    OpenSettings,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemKind {
    #[default]
    Action,
    Submenu,
}

/// One command row (`CommandPaletteActionItem | CommandPaletteSubmenuItem`).
#[derive(Clone, Debug, Default)]
pub struct Item {
    pub kind: ItemKind,
    pub value: String,
    pub search_terms: Vec<String>,
    pub title: String,
    /// The title as plain text when [`title`](Self::title) is styled, for searching.
    pub search_title: Option<String>,
    /// A trailing part of the title drawn semibold (upstream's `<span class="font-semibold">`).
    pub title_emphasis: Option<String>,
    pub description: Option<String>,
    pub timestamp: Option<String>,
    pub icon: RowIcon,
    pub disabled: bool,
    /// Upstream's `keepOpen`: the action does not close the palette when run.
    pub keep_open: bool,
    pub shortcut: Option<String>,
    /// A row listed last in its group (the open thread, a keybinding setting).
    pub secondary: bool,
    pub thread: Option<ThreadSubject>,
    pub groups: Vec<Group>,
    pub run: Run,
}

#[derive(Clone, Debug, Default)]
pub struct Group {
    pub value: String,
    pub label: String,
    pub items: Vec<Item>,
}

/// A view pushed over the root list. Only the project picker exists in rt3c so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewKind {
    NewThreadIn,
}

/// The palette's UI state. `views` is upstream's `searchState.views`: each entry remembers the
/// query it was pushed over, so Backspace and Escape return to it.
#[derive(Default)]
pub struct PaletteState {
    pub open: bool,
    pub query: TextEdit,
    pub highlighted: Option<String>,
    pub views: Vec<(ViewKind, String)>,
}

impl PaletteState {
    pub fn view(&self) -> Option<ViewKind> {
        self.views.last().map(|(view, _)| *view)
    }

    pub fn query_text(&self) -> &str {
        &self.query.text
    }

    pub fn set_query(&mut self, text: &str) {
        self.query = TextEdit::new(text);
        self.highlighted = None;
    }
}

/// Open a fresh palette session: no query, nothing highlighted, at the root.
pub fn open(s: &mut AppState) {
    let state = s.slots.get_mut::<PaletteState>();
    state.open = true;
    state.query = TextEdit::default();
    state.highlighted = None;
    state.views.clear();
}

pub fn close(s: &mut AppState) {
    s.slots.get_mut::<PaletteState>().open = false;
}

pub fn is_open(s: &AppState) -> bool {
    s.slots
        .get::<PaletteState>()
        .is_some_and(|state| state.open)
}

pub fn push_view(state: &mut PaletteState, view: ViewKind) {
    let parent_query = state.query.text.clone();
    state.views.push((view, parent_query));
    state.query = TextEdit::default();
    state.highlighted = None;
}

pub fn pop_view(state: &mut PaletteState) -> bool {
    let Some((_, parent_query)) = state.views.pop() else {
        return false;
    };
    state.query = TextEdit::new(parent_query);
    state.highlighted = None;
    true
}

/// The project the contextual "New thread in …" action names: the open thread's project,
/// else the first project (upstream's preferred project picker entry).
pub fn active_project(s: &AppState) -> Option<&Project> {
    s.selected_thread()
        .and_then(|id| s.model.thread(id))
        .and_then(|thread| s.model.project(&thread.project))
        .or_else(|| s.model.projects.first())
}

fn project_location(s: &AppState, project: &Project) -> String {
    let label = s
        .model
        .threads
        .iter()
        .find(|thread| thread.project == project.id)
        .map_or("Local", |thread| thread.environment_label.as_str());
    format!("{label} · {}", project.path)
}

/// `formatRelativeTimeLabel` from upstream `timestampFormat.ts`.
pub fn relative_time_label(now_ms: i64, at_ms: i64) -> String {
    let elapsed = (now_ms - at_ms).max(0) / 1000;
    if elapsed < 60 {
        return "just now".into();
    }
    let minutes = elapsed / 60;
    if minutes < 60 {
        return format!("{minutes}m ago");
    }
    let hours = minutes / 60;
    if hours < 24 {
        return format!("{hours}h ago");
    }
    format!("{}d ago", hours / 24)
}

/// Upstream passes an environment label only with two or more environments, so one
/// environment's name never makes every thread match.
fn several_environments(s: &AppState) -> bool {
    let mut labels: Vec<&str> = s
        .model
        .threads
        .iter()
        .map(|thread| thread.environment_label.as_str())
        .filter(|label| !label.is_empty())
        .collect();
    labels.sort_unstable();
    labels.dedup();
    labels.len() > 1
}

fn thread_subtitle(s: &AppState, thread: &Thread) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if let Some(project) = s.model.project(&thread.project) {
        parts.push(project.name.clone());
    }
    if several_environments(s) && !thread.environment_label.is_empty() {
        parts.push(thread.environment_label.clone());
    }
    if let Some(branch) = thread.branch.as_deref().filter(|branch| !branch.is_empty()) {
        parts.push(branch.to_owned());
    }
    if s.selected_thread() == Some(&thread.id) {
        parts.push("Current thread".into());
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// One thread row (`buildThreadActionItems`). The subject scores the title, branch and project.
pub fn thread_item(s: &AppState, thread: &Thread) -> Item {
    let title = if thread.title.is_empty() {
        "Untitled thread".to_owned()
    } else {
        thread.title.clone()
    };
    let project_title = s
        .model
        .project(&thread.project)
        .map(|project| project.name.clone());
    Item {
        kind: ItemKind::Action,
        value: format!("thread:{}", thread.id.0),
        search_terms: vec![title.clone()],
        title,
        description: thread_subtitle(s, thread),
        timestamp: Some(relative_time_label(s.model.now_ms, thread.updated_at_ms)),
        icon: RowIcon::Message,
        secondary: s.selected_thread() == Some(&thread.id),
        thread: Some(ThreadSubject {
            id: thread.id.0.clone(),
            title: thread.title.clone(),
            branch: thread.branch.clone(),
            project_title,
            environment_label: several_environments(s).then(|| thread.environment_label.clone()),
            activity_at: Some(thread.updated_at_ms),
            opens: None,
        }),
        run: Run::SelectThread(thread.id.clone()),
        ..Item::default()
    }
}

/// Every visible thread as a row, in model order (`buildThreadActionItems` filters archived
/// threads; the model has none yet).
pub fn thread_items(s: &AppState) -> Vec<Item> {
    s.model
        .threads
        .iter()
        .map(|thread| thread_item(s, thread))
        .collect()
}

/// Threads ordered by last use, the open thread omitted: upstream's Recent Threads group.
pub fn recent_thread_items(s: &AppState) -> Vec<Item> {
    let active = s.selected_thread();
    let mut threads: Vec<&Thread> = s
        .model
        .threads
        .iter()
        .filter(|thread| Some(&thread.id) != active)
        .collect();
    threads.sort_by_key(|thread| {
        std::cmp::Reverse(
            thread
                .updated_at_ms
                .max(thread.last_visited_at_ms.unwrap_or(0)),
        )
    });
    threads
        .into_iter()
        .take(RECENT_THREAD_LIMIT)
        .map(|thread| thread_item(s, thread))
        .collect()
}

fn latest_open_thread<'a>(s: &'a AppState, project: &'a ProjectId) -> Option<&'a Thread> {
    s.model
        .threads_in(project)
        .filter(|thread| !thread.settled)
        .filter(|thread| {
            thread
                .snoozed_until_ms
                .is_none_or(|until| until <= s.model.now_ms)
        })
        .max_by_key(|thread| thread.updated_at_ms)
}

/// A project row. Search rows open the project's latest openable thread, or start a thread
/// when it has none; the "New thread in…" submenu always starts one.
fn project_item(s: &AppState, project: &Project, prefix: &str, new_thread: bool) -> Item {
    let value = format!("{prefix}:{}", project.id.0);
    let title = project.name.clone();
    let mut description = project_location(s, project);
    if new_thread && active_project(s).is_some_and(|active| active.id == project.id) {
        description = format!("Current · {description}");
    }
    let run = if new_thread {
        Run::NewThread(project.id.clone())
    } else {
        latest_open_thread(s, &project.id)
            .map(|thread| Run::SelectThread(thread.id.clone()))
            .unwrap_or_else(|| Run::NewThread(project.id.clone()))
    };
    Item {
        kind: ItemKind::Action,
        value,
        // TODO(t3-ui): upstream draws ProjectFavicon's monogram tile here; Folder is its
        // no-favicon fallback.
        search_terms: vec![title.clone(), project.path.clone()],
        title,
        description: Some(description),
        icon: RowIcon::Folder,
        run,
        ..Item::default()
    }
}

/// Projects as root search results (`buildProjectSearchItems`).
pub fn project_search_items(s: &AppState) -> Vec<Item> {
    s.model
        .projects
        .iter()
        .map(|project| project_item(s, project, "project", false))
        .collect()
}

/// Projects as targets of the "New thread in…" submenu (`buildNewThreadInProjectItems`),
/// numbered with the thread-jump shortcuts upstream shows.
pub fn new_thread_in_project_items(s: &AppState) -> Vec<Item> {
    s.model
        .projects
        .iter()
        .enumerate()
        .map(|(index, project)| {
            let mut item = project_item(s, project, "new-thread-in", true);
            if index < 9 {
                item.shortcut = Some(format!("Ctrl+{}", index + 1));
            }
            item
        })
        .collect()
}

fn action(value: &str, title: &str, search_terms: &[&str], icon: RowIcon, run: Run) -> Item {
    Item {
        kind: ItemKind::Action,
        value: value.into(),
        search_terms: std::iter::once(title)
            .chain(search_terms.iter().copied())
            .map(str::to_owned)
            .collect(),
        title: title.into(),
        icon,
        run,
        ..Item::default()
    }
}

/// The Actions group with no query: upstream's default root actions, in its order, keeping
/// only those whose precondition rt3c's model can satisfy. Those without an intent stay inert.
pub fn action_items(s: &AppState) -> Vec<Item> {
    let mut items = Vec::new();
    let active = active_project(s);

    if let Some(project) = active {
        let title = format!("New thread in {}", project.name);
        items.push(Item {
            value: "action:new-thread".into(),
            search_terms: vec![
                title.clone(),
                "new thread".into(),
                "chat".into(),
                "create".into(),
                "draft".into(),
            ],
            title: title.clone(),
            search_title: Some(title.clone()),
            title_emphasis: Some(project.name.clone()),
            icon: RowIcon::SquarePen,
            shortcut: Some("Ctrl+Shift+N".into()),
            run: Run::NewThread(project.id.clone()),
            ..Item::default()
        });
    }

    if !s.model.projects.is_empty() {
        items.push(Item {
            kind: ItemKind::Submenu,
            value: "action:new-thread-in".into(),
            search_terms: [
                "New thread in...",
                "new thread",
                "project",
                "pick",
                "choose",
                "select",
            ]
            .map(str::to_owned)
            .to_vec(),
            title: "New thread in...".into(),
            icon: RowIcon::SquarePen,
            groups: vec![Group {
                value: "projects".into(),
                label: "Projects".into(),
                items: new_thread_in_project_items(s),
            }],
            ..Item::default()
        });
    }

    if s.selected_thread().is_some() {
        items.push(action(
            "action:restart-agent-session",
            "Restart agent session",
            &[
                "restart", "reset", "reload", "agent", "session", "skills", "plugins", "mcp",
            ],
            RowIcon::Rotate,
            Run::None,
        ));
    }

    items.push(Item {
        keep_open: true,
        shortcut: Some("Ctrl+P".into()),
        ..action(
            "action:open-file-picker",
            "Go to file",
            &[
                "go to file",
                "open file",
                "file picker",
                "find file",
                "quick open",
            ],
            RowIcon::FileSearch,
            Run::None,
        )
    });
    items.push(Item {
        keep_open: true,
        shortcut: Some("Ctrl+Shift+F".into()),
        ..action(
            "action:search-project-contents",
            "Search project contents",
            &[
                "search project",
                "find in files",
                "grep",
                "content search",
                "text search",
            ],
            RowIcon::TextSearch,
            Run::None,
        )
    });
    items.push(Item {
        keep_open: true,
        ..action(
            "action:add-project",
            "Add project",
            &[
                "add project",
                "folder",
                "directory",
                "browse",
                "clone",
                "remote",
                "repository",
                "repo",
                "git",
                "url",
                "environment",
            ],
            RowIcon::FolderPlus,
            Run::None,
        )
    });
    items.push(action(
        "action:use-in-another-app",
        "Use T3 Code in another app (MCP)",
        &[
            "mcp",
            "connector",
            "another app",
            "poke",
            "claude",
            "chatgpt",
            "grok",
            "muse",
            "instinct",
            "openclaw",
            "hermes",
        ],
        RowIcon::Plug,
        Run::None,
    ));
    items.push(Item {
        shortcut: Some("Ctrl+U".into()),
        ..action(
            "action:usage",
            "Open usage",
            &[
                "usage",
                "use",
                "tokens",
                "cost",
                "spend",
                "limits",
                "stats",
                "analytics",
            ],
            RowIcon::Chart,
            Run::None,
        )
    });
    items.push(Item {
        shortcut: Some("F6".into()),
        ..action(
            "action:workspace-focus:1",
            "Focus Next Workspace Area",
            &["accessibility", "navigation", "focus", "F6"],
            RowIcon::Monitor,
            Run::None,
        )
    });
    items.push(Item {
        shortcut: Some("Shift+F6".into()),
        ..action(
            "action:workspace-focus:-1",
            "Focus Previous Workspace Area",
            &["accessibility", "navigation", "focus", "F6"],
            RowIcon::Monitor,
            Run::None,
        )
    });
    items.push(action(
        "action:settings",
        "Open settings",
        &["settings", "preferences", "configuration", "keybindings"],
        RowIcon::Settings,
        Run::OpenSettings,
    ));
    if let Some(project) = active {
        items.push(Item {
            description: Some(project.name.clone()),
            ..action(
                "action:project-settings",
                "Project settings",
                &[
                    "project",
                    "settings",
                    "name",
                    "icon",
                    "scripts",
                    "model",
                    "workspace",
                    "grouping",
                    "checkout",
                    "remove",
                    "t3.json",
                ],
                RowIcon::Folder,
                Run::None,
            )
        });
    }
    items
}

/// The root list (`buildRootGroups`): Actions, then Recent Threads, then nothing else.
pub fn root_groups(s: &AppState) -> Vec<Group> {
    let mut groups = Vec::new();
    let actions = action_items(s);
    if !actions.is_empty() {
        groups.push(Group {
            value: "actions".into(),
            label: "Actions".into(),
            items: actions,
        });
    }
    let recent = recent_thread_items(s);
    if !recent.is_empty() {
        groups.push(Group {
            value: "recent-threads".into(),
            label: "Recent Threads".into(),
            items: recent,
        });
    }
    groups
}

/// The groups the current view shows before filtering.
pub fn active_groups(s: &AppState, state: &PaletteState) -> Vec<Group> {
    match state.view() {
        None => root_groups(s),
        Some(ViewKind::NewThreadIn) => vec![Group {
            value: "projects".into(),
            label: "Projects".into(),
            items: new_thread_in_project_items(s),
        }],
    }
}

/// The placeholder for the current view (`getCommandPaletteInputPlaceholder`).
pub fn placeholder(view: Option<ViewKind>) -> &'static str {
    match view {
        None => "Search commands, projects, and threads...",
        Some(ViewKind::NewThreadIn) => "Search...",
    }
}

/// Execute a row: push a submenu, or close and ask for the action.
pub fn execute(s: &mut AppState, item: Item) {
    if item.disabled {
        return;
    }
    if item.kind == ItemKind::Submenu {
        let state = s.slots.get_mut::<PaletteState>();
        push_view(state, ViewKind::NewThreadIn);
        return;
    }
    if !item.keep_open {
        close(s);
    }
    match item.run {
        Run::None => {}
        Run::SelectThread(id) => s.send(Intent::SelectThread(id)),
        Run::NewThread(project) => s.send(Intent::NewThread { project }),
        Run::OpenSettings => s.send(Intent::OpenSettings),
    }
}

/// Ported from upstream `newThreadNoProjectIndex`: where "No project" sits among the picker's
/// real projects. Entries are `(is_scratch, pinned, preferred)`.
#[cfg(test)]
pub fn new_thread_no_project_index(entries: &[(bool, bool, bool)]) -> usize {
    let projects: Vec<&(bool, bool, bool)> = entries.iter().filter(|entry| !entry.0).collect();
    let scratch_at = entries.iter().position(|entry| entry.0);
    if let Some(scratch) = scratch_at.and_then(|at| entries.get(at)) {
        if scratch.1 || scratch.2 {
            return entries[..scratch_at.unwrap_or(0)]
                .iter()
                .filter(|entry| !entry.0)
                .count();
        }
    }
    let pinned_count = projects.iter().filter(|entry| entry.1).count();
    (pinned_count + 1).min(projects.len())
}

/// Upstream `buildNestedSearchItems`: every submenu option as one root row, such as
/// "New thread in acme-web". A query that only names the submenu itself keeps the submenu row.
pub fn build_nested_search_items(items: &[Item], query: &str) -> Vec<Item> {
    let name_of = |item: &Item| {
        item.search_title
            .clone()
            .unwrap_or_else(|| item.title.clone())
    };
    let top_level_names: Vec<String> = items.iter().map(name_of).collect();
    let folded_query = crate::search::fold_search_query(query);
    let mut out = Vec::new();
    for parent in items {
        if parent.kind != ItemKind::Submenu {
            continue;
        }
        let stem = parent
            .title
            .strip_suffix("...")
            .or_else(|| parent.title.strip_suffix('…'))
            .unwrap_or(&parent.title);
        if crate::search::fold_search_query(stem).starts_with(&folded_query) {
            continue;
        }
        let prefix = if stem == parent.title {
            format!("{stem}: ")
        } else {
            format!("{} ", stem.trim_end())
        };
        for group in &parent.groups {
            for child in &group.items {
                if child.kind != ItemKind::Action {
                    continue;
                }
                let title = format!("{prefix}{}", child.title);
                if top_level_names.contains(&title) {
                    continue;
                }
                let mut nested = child.clone();
                nested.title = title.clone();
                nested.search_title = None;
                nested.title_emphasis = None;
                nested.search_terms = vec![title];
                out.push(nested);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(pinned: bool, preferred: bool, scratch: bool) -> (bool, bool, bool) {
        (scratch, pinned, preferred)
    }

    #[test]
    fn no_project_goes_after_the_pinned_projects_and_the_first_unpinned_one() {
        assert_eq!(
            new_thread_no_project_index(&[
                entry(false, true, false),
                entry(true, false, false),
                entry(true, false, false),
                entry(false, false, false),
            ]),
            3
        );
        assert_eq!(
            new_thread_no_project_index(&[
                entry(false, true, false),
                entry(false, false, false),
                entry(false, false, true),
            ]),
            1
        );
    }

    #[test]
    fn a_pinned_or_current_scratch_project_stays_in_its_own_place() {
        assert_eq!(
            new_thread_no_project_index(&[entry(false, true, true), entry(false, false, false)]),
            0
        );
        assert_eq!(
            new_thread_no_project_index(&[
                entry(true, false, false),
                entry(true, false, true),
                entry(false, false, false),
            ]),
            1
        );
    }

    #[test]
    fn relative_times_match_upstream_labels() {
        let now = 10_000_000_000_000;
        assert_eq!(relative_time_label(now, now - 30_000), "just now");
        assert_eq!(relative_time_label(now, now - 5 * 60_000), "5m ago");
        assert_eq!(relative_time_label(now, now - 3 * 3_600_000), "3h ago");
        assert_eq!(relative_time_label(now, now - 26 * 3_600_000), "1d ago");
        assert_eq!(relative_time_label(now, now + 60_000), "just now");
    }
}
