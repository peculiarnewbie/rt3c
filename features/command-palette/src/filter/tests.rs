use super::*;
use crate::logic::{
    Group, Item, ItemKind, PaletteState, Run, ViewKind, open, root_groups, thread_items,
};
use crate::search::{Opens, ThreadSubject, fold_search_query};
use t3_kernel::fixture;
use t3_kernel::{AppState, Project, ProjectId, Route, Thread, ThreadId, ThreadStatus};

fn app(projects: &[&str], threads: Vec<Thread>) -> AppState {
    let mut s = AppState::default();
    s.model.now_ms = fixture::NOW_MS;
    s.model.projects = projects
        .iter()
        .map(|name| Project {
            id: ProjectId(name.to_lowercase()),
            name: (*name).to_owned(),
            path: format!("~/code/{name}"),
        })
        .collect();
    s.model.threads = threads;
    s
}

fn thread(id: &str, project: &str, title: &str, mins_ago: i64) -> Thread {
    fixture::thread(id, project, title, ThreadStatus::Idle, mins_ago)
}

fn action(value: &str, title: &str, terms: &[&str]) -> Item {
    Item {
        kind: ItemKind::Action,
        value: value.into(),
        search_terms: std::iter::once(title)
            .chain(terms.iter().copied())
            .map(str::to_owned)
            .collect(),
        title: title.into(),
        run: Run::None,
        ..Item::default()
    }
}

fn subject_item(value: &str, subject: ThreadSubject) -> Item {
    Item {
        kind: ItemKind::Action,
        value: value.into(),
        title: subject.title.clone(),
        thread: Some(subject),
        run: Run::None,
        ..Item::default()
    }
}

fn filter(input: FilterInput<'_>) -> Vec<Group> {
    filter_groups(&input)
}

fn thread_filter<'a>(s: &'a AppState, query: &'a str) -> Vec<Group> {
    let items = thread_items(s);
    filter(FilterInput {
        active_groups: &[],
        query,
        in_submenu: false,
        all_options: None,
        project_search_items: &[],
        settings_search_items: &[],
        thread_search_items: &items,
        now: s.model.now_ms,
    })
}

fn labels(groups: &[Group]) -> Vec<&str> {
    groups.iter().map(|group| group.label.as_str()).collect()
}

fn titles(group: &Group) -> Vec<&str> {
    group.items.iter().map(|item| item.title.as_str()).collect()
}

#[test]
fn ranks_thread_title_matches_ahead_of_context_project_matches() {
    let s = app(
        &["Project"],
        vec![
            thread("context", "project", "Fix navbar spacing", 20),
            thread("title", "project", "Project kickoff notes", 10),
        ],
    );
    let groups = thread_filter(&s, "project");
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].value, "threads-search");
    assert_eq!(
        groups[0]
            .items
            .iter()
            .map(|item| item.value.as_str())
            .collect::<Vec<_>>(),
        ["thread:title", "thread:context"]
    );
}

#[test]
fn searches_submenu_options_from_the_root_and_from_a_submenu() {
    let projects = vec![
        action("new-thread-in:t3code", "t3code", &["t3code"]),
        action("new-thread-in:web", "web", &["web"]),
    ];
    let new_thread_in = Item {
        kind: ItemKind::Submenu,
        value: "action:new-thread-in".into(),
        search_terms: vec!["new thread".into()],
        title: "New thread in...".into(),
        groups: vec![Group {
            value: "projects".into(),
            label: "Projects".into(),
            items: projects,
        }],
        ..Item::default()
    };
    let add_project = action("action:add-project", "Add project", &["add project"]);
    let root = vec![Group {
        value: "actions".into(),
        label: "Actions".into(),
        items: vec![new_thread_in.clone(), add_project.clone()],
    }];
    let s = app(&[], vec![thread("t", "p", "Thread about t3code", 5)]);
    let threads = thread_items(&s);
    let search = |query: &str, is_in_submenu: bool| {
        let nested = crate::logic::build_nested_search_items(
            &[new_thread_in.clone(), add_project.clone()],
            query,
        );
        filter(FilterInput {
            active_groups: if is_in_submenu {
                &new_thread_in.groups
            } else {
                &root
            },
            query,
            in_submenu: is_in_submenu,
            all_options: Some(AllOptions {
                root_groups: &root,
                nested_items: &nested,
            }),
            project_search_items: &[],
            settings_search_items: &[],
            thread_search_items: &threads,
            now: s.model.now_ms,
        })
        .into_iter()
        .map(|group| {
            (
                group.label.clone(),
                titles(&group)
                    .into_iter()
                    .map(str::to_owned)
                    .collect::<Vec<_>>(),
            )
        })
        .collect::<Vec<_>>()
    };

    assert_eq!(
        search("new thread in t3code", false)[0],
        ("Suggestions".into(), vec!["New thread in t3code".into()])
    );
    assert!(
        !search("new thread", false)
            .iter()
            .any(|(label, _)| label == "Suggestions")
    );
    assert_eq!(
        search("t3", true),
        vec![("Projects".into(), vec!["t3code".into()])]
    );
    assert_eq!(
        search("add project", true),
        vec![("Actions".into(), vec!["Add project".into()])]
    );
}

#[test]
fn orders_groups_by_their_best_match_so_a_command_wins_a_tie() {
    let s = app(&[], vec![thread("t", "p", "Upgrade to pnpm 12", 5)]);
    let threads = thread_items(&s);
    let actions = vec![Group {
        value: "actions".into(),
        label: "Actions".into(),
        items: vec![action("action:upload", "Upload file", &["Upload file"])],
    }];
    let labelled = |query: &str| {
        filter(FilterInput {
            active_groups: &actions,
            query,
            in_submenu: false,
            all_options: None,
            project_search_items: &[],
            settings_search_items: &[],
            thread_search_items: &threads,
            now: s.model.now_ms,
        })
        .into_iter()
        .map(|group| group.label)
        .collect::<Vec<_>>()
    };
    assert_eq!(labelled("upgrade"), ["Threads"]);
    assert_eq!(labelled("upl"), ["Actions"]);
    assert_eq!(labelled("up"), ["Actions", "Threads"]);
    assert_eq!(labelled("pnpm up"), ["Threads"]);

    let prs = vec![Group {
        value: "actions".into(),
        label: "Actions".into(),
        items: vec![
            action(
                "action:open-prs",
                "Open pull requests",
                &["pr", "prs", "review"],
            ),
            action("action:project", "Project settings", &["Project settings"]),
        ],
    }];
    let ordered = filter(FilterInput {
        active_groups: &prs,
        query: "pr",
        in_submenu: false,
        all_options: None,
        project_search_items: &[],
        settings_search_items: &[],
        thread_search_items: &[],
        now: s.model.now_ms,
    });
    assert_eq!(
        ordered[0]
            .items
            .iter()
            .map(|item| item.value.as_str())
            .collect::<Vec<_>>(),
        ["action:open-prs", "action:project"]
    );
}

#[test]
fn runs_the_command_for_its_whole_name_and_lists_the_open_thread_last() {
    let mut s = app(
        &[],
        vec![
            thread("thread-new", "p", "New thread", 30),
            thread("thread-open", "p", "New thread layout", 10),
            thread("thread-other", "p", "New thread button", 20),
        ],
    );
    s.route = Route::Thread(ThreadId("thread-open".into()));
    let threads = thread_items(&s);
    let actions = vec![Group {
        value: "actions".into(),
        label: "Actions".into(),
        items: vec![action(
            "action:new-thread",
            "New thread in t3code",
            &["new thread in t3code"],
        )],
    }];
    let groups = filter(FilterInput {
        active_groups: &actions,
        query: "new thread",
        in_submenu: false,
        all_options: None,
        project_search_items: &[],
        settings_search_items: &[],
        thread_search_items: &threads,
        now: s.model.now_ms,
    });
    assert_eq!(labels(&groups), ["Actions", "Threads"]);
    assert_eq!(
        groups[1].items.last().map(|item| item.title.as_str()),
        Some("New thread layout")
    );
}

#[test]
fn lists_a_project_above_threads_that_only_hold_its_name_when_the_name_is_typed() {
    let s = app(
        &["Lakebed"],
        vec![thread("t", "lakebed", "Lakebed performance gains", 5)],
    );
    let threads = thread_items(&s);
    let projects = crate::logic::project_search_items(&s);
    let labels = |query: &str| {
        filter(FilterInput {
            active_groups: &[],
            query,
            in_submenu: false,
            all_options: None,
            project_search_items: &projects,
            settings_search_items: &[],
            thread_search_items: &threads,
            now: s.model.now_ms,
        })
        .into_iter()
        .map(|group| group.label)
        .collect::<Vec<_>>()
    };
    assert_eq!(labels("lakebed"), ["Projects", "Threads"]);
    assert_eq!(labels("lake"), ["Threads", "Projects"]);
}

#[test]
fn keeps_a_command_first_over_a_thread_in_daily_use_that_matches_as_well() {
    let now = fixture::NOW_MS;
    let thread = ThreadSubject {
        title: "New onboarding flow".into(),
        activity_at: Some(now - 60_000),
        opens: Some(Opens {
            opened_at: now - 60_000,
            scored_at: Some(now - 60_000),
            score: 7.0,
        }),
        ..ThreadSubject::default()
    };
    let items = vec![subject_item("thread:daily", thread)];
    let actions = vec![Group {
        value: "actions".into(),
        label: "Actions".into(),
        items: vec![action("action:new-thread", "New thread", &["chat"])],
    }];
    let groups = filter(FilterInput {
        active_groups: &actions,
        query: "new",
        in_submenu: false,
        all_options: None,
        project_search_items: &[],
        settings_search_items: &[],
        thread_search_items: &items,
        now,
    });
    assert_eq!(labels(&groups), ["Actions", "Threads"]);
}

#[test]
fn ranks_an_order_independent_setting_title_match_above_a_split_context_match() {
    let settings = vec![
        action(
            "setting:context-match",
            "Context match",
            &["Pairing settings", "remote backend"],
        ),
        action("setting:remote-pairing", "Remote pairing", &["connections"]),
    ];
    let groups = filter(FilterInput {
        active_groups: &[],
        query: "pairing remote",
        in_submenu: false,
        all_options: None,
        project_search_items: &[],
        settings_search_items: &settings,
        thread_search_items: &[],
        now: fixture::NOW_MS,
    });
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].value, "settings-search");
    assert_eq!(
        groups[0]
            .items
            .iter()
            .map(|item| item.value.as_str())
            .collect::<Vec<_>>(),
        ["setting:remote-pairing", "setting:context-match"]
    );
}

#[test]
fn searches_a_styled_command_title_by_its_plain_text() {
    let item = Item {
        title: "New thread in t3code".into(),
        search_title: Some("New thread in t3code".into()),
        ..action("action:new-thread", "New thread in t3code", &["chat"])
    };
    let groups = filter(FilterInput {
        active_groups: &[Group {
            value: "actions".into(),
            label: "Actions".into(),
            items: vec![item],
        }],
        query: "> new t3code",
        in_submenu: false,
        all_options: None,
        project_search_items: &[],
        settings_search_items: &[],
        thread_search_items: &[],
        now: fixture::NOW_MS,
    });
    assert_eq!(groups[0].items[0].value, "action:new-thread");
}

#[test]
fn forgives_a_typo_when_nothing_matches_exactly() {
    let settings = vec![action(
        "setting:keybindings",
        "Keybindings",
        &["General", "shortcuts"],
    )];
    let groups = filter(FilterInput {
        active_groups: &[],
        query: "keybindngs",
        in_submenu: false,
        all_options: None,
        project_search_items: &[],
        settings_search_items: &settings,
        thread_search_items: &[],
        now: fixture::NOW_MS,
    });
    assert_eq!(groups[0].items[0].value, "setting:keybindings");
}

#[test]
fn normalizes_case_without_the_host_locale() {
    let settings = vec![action(
        "setting:version-control",
        "Version control",
        &["git"],
    )];
    let groups = filter(FilterInput {
        active_groups: &[],
        query: "GIT",
        in_submenu: false,
        all_options: None,
        project_search_items: &[],
        settings_search_items: &settings,
        thread_search_items: &[],
        now: fixture::NOW_MS,
    });
    assert_eq!(groups[0].items[0].value, "setting:version-control");
}

#[test]
fn surfaces_threads_when_the_query_is_their_id_without_outranking_titles() {
    let s = app(
        &["T3 Code"],
        vec![
            thread("thread-alpha-1234", "t3 code", "Unrelated work", 50),
            thread(
                "thread-other-9999",
                "t3 code",
                "Fix thread-alpha-1234 flakes",
                60,
            ),
        ],
    );
    let groups = thread_filter(&s, "  THREAD-ALPHA-1234  ");
    assert_eq!(
        groups[0]
            .items
            .iter()
            .map(|item| item.value.as_str())
            .collect::<Vec<_>>(),
        ["thread:thread-other-9999", "thread:thread-alpha-1234"]
    );
}

#[test]
fn ranks_word_start_title_matches_above_newer_mid_word_matches() {
    let mut branch = thread("branch", "p", "Refactor login", 10);
    branch.branch = Some("feature/auth-cleanup".into());
    let s = app(
        &[],
        vec![
            thread("mid", "p", "Fix oauth redirect", 1),
            thread("word", "p", "Clean up auth tokens", 30),
            branch,
        ],
    );
    let groups = thread_filter(&s, "auth");
    assert_eq!(
        groups[0]
            .items
            .iter()
            .map(|item| item.value.as_str())
            .collect::<Vec<_>>(),
        ["thread:word", "thread:branch", "thread:mid"]
    );
}

#[test]
fn breaks_ties_between_equal_matches_by_latest_activity() {
    let now = 1_764_763_200_000;
    let mut stale = thread("stale", "p", "Auth refactor", 10);
    stale.updated_at_ms = now - 10 * 24 * 60 * 60 * 1000;
    let mut fresh = thread("fresh", "p", "Fix auth refresh", 10);
    fresh.updated_at_ms = now - 24 * 60 * 60 * 1000;
    let mut s = app(&[], vec![stale, fresh]);
    s.model.now_ms = now;
    let groups = thread_filter(&s, "auth");
    assert_eq!(
        groups[0]
            .items
            .iter()
            .map(|item| item.value.as_str())
            .collect::<Vec<_>>(),
        ["thread:fresh", "thread:stale"]
    );
}

#[test]
fn the_default_list_is_actions_then_recent_threads_without_the_open_one() {
    let mut s = AppState {
        model: t3_kernel::fixture::sample_model(),
        ..AppState::default()
    };
    s.route = Route::Thread(ThreadId("t-1".into()));
    open(&mut s);
    let groups = visible_groups(&s);
    assert_eq!(labels(&groups), ["Actions", "Recent Threads"]);
    let recent = &groups[1];
    assert!(!recent.items.iter().any(|item| item.value == "thread:t-1"));
    assert_eq!(recent.items.len(), s.model.threads.len() - 1);

    let state = s.slots.get_mut::<PaletteState>();
    state.set_query(">");
    let groups = visible_groups(&s);
    assert_eq!(labels(&groups), ["Actions"]);

    let state = s.slots.get_mut::<PaletteState>();
    state.set_query("qqqqq");
    assert!(visible_groups(&s).is_empty());
}

#[test]
fn the_submenu_view_starts_with_the_projects_and_restores_the_parent_query() {
    let mut s = AppState {
        model: t3_kernel::fixture::sample_model(),
        ..AppState::default()
    };
    open(&mut s);
    s.slots.get_mut::<PaletteState>().set_query("> new");
    crate::logic::push_view(s.slots.get_mut::<PaletteState>(), ViewKind::NewThreadIn);
    let groups = visible_groups(&s);
    assert_eq!(labels(&groups), ["Projects"]);
    assert!(
        groups[0]
            .items
            .iter()
            .all(|item| item.value.starts_with("new-thread-in:"))
    );
    assert!(crate::logic::pop_view(s.slots.get_mut::<PaletteState>()));
    assert_eq!(s.slots.get::<PaletteState>().unwrap().query_text(), "> new");
}

#[test]
fn rows_key_labels_first_and_items_by_group_and_value() {
    let groups = root_groups(&{
        let mut s = AppState::default();
        s.model = t3_kernel::fixture::sample_model();
        s.model.now_ms = fixture::NOW_MS;
        s
    });
    let (rows, values, indexes) = build_rows(&groups);
    assert!(matches!(
        rows[0].kind,
        RowKind::Label { ref label, first: true } if label == "Actions"
    ));
    assert_eq!(rows[0].key, "group:actions");
    assert_eq!(values.len(), indexes.len());
    assert_eq!(
        row_key_for_item_value(&rows, &values[0]).as_deref(),
        Some(format!("actions:{}", values[0]).as_str())
    );
    assert_eq!(
        find_highlighted(&groups, Some(&values[0]))
            .map(|item| item.value)
            .as_deref(),
        Some(values[0].as_str())
    );
    assert_eq!(fold_search_query("New Thread"), "new thread");
}
