//! The card's blocks for the default items (`ThreadDetailsPanel.tsx`'s `blocks`): the run
//! context (`BranchToolbar` `panelSection="workspace"`), Open in (`OpenInPicker`), project
//! scripts (`ProjectScriptsControl`), the branch (`BranchToolbarBranchSelector`) and the git
//! actions with Changes (`GitActionsControl`). Blocks that render nothing for the default
//! fixture and need data rt3c doesn't have yet (repositories, servers, automations, lineage and
//! side chats) are left out.

use rune::{El, el, icon, row, text};
use t3_kernel::{
    AppState, EnvMode, GitQuickActionKind, Intent, LineTotals, Project, Thread,
    editor_label, format_diff_count, preferred_editor, resolve_branch_toolbar_value,
    resolve_changes_totals, resolve_quick_action,
};
use t3_ui::{Palette, icons, type_scale};

use crate::rows::{self, ink, label, row_icon};

/// What the blocks read, resolved once per card.
pub struct Ctx<'a> {
    pub s: &'a AppState,
    pub p: &'a Palette,
    pub thread: &'a Thread,
    pub project: Option<&'a Project>,
}

impl Ctx<'_> {
    /// `gitCwd`: the thread's worktree, else its project's folder.
    fn git_cwd(&self) -> Option<&str> {
        self.thread
            .worktree_path
            .as_deref()
            .or(self.project.map(|p| p.path.as_str()))
    }

    /// `isGitRepo`: the folder is a repository until its status says otherwise.
    fn is_repo(&self) -> bool {
        self.s.model.git_status.as_ref().is_none_or(|g| g.is_repo)
    }

    /// `offersGit`: a folder and a project (a No project thread's scratch folder never gets git;
    /// rt3c has no scratch projects).
    fn offers_git(&self) -> bool {
        self.git_cwd().is_some() && self.project.is_some()
    }
}

/// One block's rows, or `None` when it renders nothing.
pub fn block(ctx: &Ctx, id: &str) -> Option<Vec<El>> {
    match id {
        "environment" => Some(vec![environment(ctx)]),
        "openIn" => ctx.project.map(|_| vec![open_in(ctx)]),
        "scripts" => ctx.project.map(|project| vec![scripts(ctx, project)]),
        "branch" => (ctx.offers_git() && ctx.is_repo()).then(|| vec![branch(ctx)]),
        "git" => ctx.offers_git().then(|| git(ctx)),
        _ => None,
    }
}

/// The run context, locked for a started thread: the machine mark and the environment's label,
/// then the workspace mark (`FolderIcon`, or `FolderGitIcon` in the thread's own worktree).
fn environment(ctx: &Ctx) -> El {
    let p = ctx.p;
    let t = ctx.thread;
    // The locked row is `text-foreground/80`, `dark:text-muted-foreground`.
    let color = if p.dark { p.muted_fg } else { ink(p) };
    let workspace = if t.worktree_path.is_some() {
        &icons::FOLDER_GIT
    } else {
        &icons::FOLDER
    };
    let workspace_label = if t.worktree_path.is_some() {
        "Worktree"
    } else {
        "Local checkout"
    };
    rows::locked_row(
        "thread-details/environment",
        format!("Run context: {}, {workspace_label}", t.environment_label),
        vec![
            // `-mx-px size-4.5`: wide machine marks get a little more box.
            row()
                .w(16.0)
                .h(16.0)
                .center()
                .child(icon(icons::machine(&t.environment_machine), 18.0).color(p.muted_fg)),
            text(t.environment_label.clone())
                .key("thread-details/environment-label")
                .font(rows::LABEL)
                .color(color)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
            row_icon("thread-details/workspace-icon".into(), workspace, p).help(workspace_label),
        ],
    )
}

/// `OpenInPicker` in the panel: the preferred editor's split row.
fn open_in(ctx: &Ctx) -> El {
    let p = ctx.p;
    let editor = preferred_editor(&ctx.s.model.available_editors);
    let name = editor.map_or("Open in editor".to_owned(), |e| {
        format!("Open in {}", editor_label(e))
    });
    // `editorIconOptions`: a brand mark is `text-foreground`, the generic file manager (off
    // macOS and Windows) `text-muted-foreground`. Marks rt3c lacks (VS Code, VS Code Insiders,
    // VSCodium, Antigravity and the JetBrains IDEs aren't plain SVG shapes) keep the fallback.
    let brand = |mark: &'static rune::Icon| icon(mark, 16.0).color(p.fg);
    let mark = match editor {
        Some("cursor") => brand(&icons::CURSOR_EDITOR),
        Some("trae") => brand(&icons::TRAE_EDITOR),
        Some("kiro") => brand(&icons::KIRO_EDITOR),
        Some("zed") => brand(&icons::ZED_EDITOR),
        Some("devin") => brand(&icons::DEVIN_EDITOR),
        Some("file-manager") => {
            row_icon("thread-details/open-in-icon".into(), &icons::FOLDER_CLOSED, p)
        }
        _ => row_icon("thread-details/open-in-icon".into(), &icons::SQUARE_ARROW_OUT_UP_RIGHT, p),
    };
    let thread = ctx.thread.id.clone();
    let press: Option<Box<dyn Fn(&mut AppState)>> = editor.map(|e| {
        Box::new(move |s: &mut AppState| {
            s.send(Intent::OpenInEditor {
                thread: thread.clone(),
                editor: e.to_owned(),
            })
        }) as Box<dyn Fn(&mut AppState)>
    });
    rows::split_row(
        "thread-details/open-in",
        name.clone(),
        "Choose editor",
        p,
        vec![mark, label("thread-details/open-in-label".into(), name, p)],
        press,
    )
}

/// `ProjectScriptsControl` in the panel: the first script's split row, or Add project script.
fn scripts(ctx: &Ctx, project: &Project) -> El {
    let p = ctx.p;
    let scripts = ctx.s.model.scripts_of(&project.id);
    let project_id = project.id.clone();
    let Some(primary) = scripts.first() else {
        return rows::button_row(
            "thread-details/add-script",
            "Add project script",
            p,
            vec![
                // `PlusIcon size-3.5` in the row's ink, then the label's `ml-0.5`.
                icon(&icons::PLUS, 14.0).color(ink(p)),
                label("thread-details/add-script-label".into(), "Add project script", p).ml(2.0),
            ],
            move |s: &mut AppState| {
                s.send(Intent::AddProjectScript {
                    project: project_id.clone(),
                })
            },
        );
    };
    let thread = ctx.thread.id.clone();
    let script = primary.id.clone();
    rows::split_row(
        "thread-details/scripts",
        format!("Run {}", primary.name),
        "Script actions",
        p,
        vec![
            row_icon("thread-details/script-icon".into(), icons::script(&primary.icon), p),
            label("thread-details/script-label".into(), primary.name.clone(), p),
        ],
        Some(Box::new(move |s: &mut AppState| {
            s.send(Intent::RunProjectScript {
                thread: thread.clone(),
                project: project_id.clone(),
                script: script.clone(),
            })
        })),
    )
}

/// The branch selector in the panel (`part="select"`). The picker is not ported: inert.
fn branch(ctx: &Ctx) -> El {
    let p = ctx.p;
    let t = ctx.thread;
    let mode = if t.worktree_path.is_some() {
        EnvMode::Worktree
    } else {
        EnvMode::Local
    };
    let current = ctx
        .s
        .model
        .git_status
        .as_ref()
        .map(|g| if g.is_repo { g.ref_name.as_deref() } else { None });
    let value =
        resolve_branch_toolbar_value(mode, t.worktree_path.as_deref(), t.branch.as_deref(), current)
            // `resolveBranchTriggerLabel` with no branch.
            .unwrap_or_else(|| "Select ref".to_owned());
    rows::split_row(
        "thread-details/branch",
        format!("Branch: {value}"),
        "Choose branch",
        p,
        vec![
            row_icon("thread-details/branch-icon".into(), &icons::GIT_BRANCH, p),
            label("thread-details/branch-label".into(), value, p).truncate_middle(),
        ],
        None,
    )
}

/// `GitActionsControl` in the panel: Initialize Git outside a repository, else the quick action
/// split row and the Changes row.
fn git(ctx: &Ctx) -> Vec<El> {
    let p = ctx.p;
    let status = ctx.s.model.git_status.as_ref();
    let thread = ctx.thread.id.clone();
    if !ctx.is_repo() {
        return vec![rows::button_row(
            "thread-details/init-git",
            "Initialize Git",
            p,
            vec![
                icon(&icons::GIT_BRANCH_PLUS, 14.0).color(ink(p)),
                label("thread-details/init-git-label".into(), "Initialize Git", p).ml(2.0),
            ],
            |_| {
                // TODO(intents): `vcs.init`.
            },
        )];
    }
    let quick = resolve_quick_action(
        status,
        false,
        status.is_some_and(|g| g.is_default_ref),
        status.is_some_and(|g| g.has_primary_remote),
    );
    // `sourceControlIcon`: the host's mark, or `PullRequestGlyph.pullRequest` for a host with
    // none. rt3c has only GitHub's; other hosts' marks fall back to the glyph.
    let source_control = match status.and_then(|g| g.provider_kind.as_deref()) {
        Some("github") => &icons::GITHUB,
        _ => &icons::PULL_REQUEST,
    };
    // `GitQuickActionIcon`: commit is the commit mark, push and commit & push the upload,
    // the pull request actions the host's mark.
    let mark = match quick.kind {
        GitQuickActionKind::OpenPublish
        | GitQuickActionKind::Push
        | GitQuickActionKind::CommitPush => &icons::CLOUD_UPLOAD,
        GitQuickActionKind::RunPull => &icons::CLOUD_DOWNLOAD,
        GitQuickActionKind::Commit => &icons::GIT_COMMIT,
        GitQuickActionKind::CommitPushPr | GitQuickActionKind::CreatePr => source_control,
        GitQuickActionKind::ShowHint => match quick.label.as_str() {
            "Push" => &icons::CLOUD_UPLOAD,
            "Commit" => &icons::GIT_COMMIT,
            _ => &icons::INFO,
        },
    };
    let kind = quick.kind;
    let press: Option<Box<dyn Fn(&mut AppState)>> = (!quick.disabled).then(|| {
        let thread = thread.clone();
        Box::new(move |s: &mut AppState| {
            s.send(Intent::RunGitQuickAction {
                thread: thread.clone(),
                action: kind,
            })
        }) as Box<dyn Fn(&mut AppState)>
    });
    let mut quick_row = rows::split_row(
        "thread-details/git",
        quick.label.clone(),
        "Git action options",
        p,
        vec![
            row_icon("thread-details/git-icon".into(), mark, p),
            label("thread-details/git-label".into(), quick.label.clone(), p),
        ],
        press,
    );
    if let Some(hint) = &quick.hint {
        quick_row = quick_row.help(hint.clone());
    }
    vec![quick_row, changes(ctx, status)]
}

/// The Changes row: `Changes`, the base (`Uncommitted` or `vs <ref>`) and the line counts.
fn changes(ctx: &Ctx, status: Option<&t3_kernel::GitStatus>) -> El {
    let p = ctx.p;
    let resolved = resolve_changes_totals(status);
    let totals = resolved.as_ref().map_or(LineTotals::default(), |(_, t)| *t);
    let base = resolved.map(|(base, _)| match base {
        None => "Uncommitted".to_owned(),
        Some(r) => format!("vs {r}"),
    });
    // `text-diff-addition-foreground` / `text-diff-deletion-foreground`.
    let count = |key: &str, sign: &str, n: u64, live: rune::Color| {
        text(format!("{sign}{}", format_diff_count(n)))
            .key(format!("thread-details/changes-{key}"))
            .font(type_scale::CODE)
            .color(if n > 0 { live } else { p.muted_fg })
    };
    let mut texts = row()
        .key("thread-details/changes-texts")
        .grow(1.0)
        .min_w(0.0)
        .center_y()
        .gap(6.0)
        .child(
            text("Changes")
                .key("thread-details/changes-label")
                .font(rows::LABEL)
                .color(ink(p)),
        );
    if let Some(base) = base {
        texts = texts.child(
            text(base.clone())
                .key("thread-details/changes-base")
                .font(type_scale::SM_TIGHT)
                .color(p.muted_fg)
                .help(base)
                .shrink()
                .min_w(0.0)
                .truncate(),
        );
    }
    // `ml-auto ps-2`: the counts sit at the row's end.
    texts = texts.child(el().key("thread-details/changes-space").grow(1.0)).child(
        row()
            .key("thread-details/changes-counts")
            .pl(8.0)
            .gap(8.0)
            .child(count("added", "+", totals.insertions, p.diff_addition_fg))
            .child(count("removed", "-", totals.deletions, p.diff_deletion_fg)),
    );
    let thread = ctx.thread.id.clone();
    rows::button_row(
        "thread-details/changes",
        "Changes",
        p,
        vec![
            row_icon("thread-details/changes-icon".into(), &icons::FILE_DIFF, p),
            texts,
        ],
        move |s: &mut AppState| s.send(Intent::OpenChanges(thread.clone())),
    )
}
