//! Which items a thread card shows on which of its three lines. Port of upstream
//! `packages/client-runtime/src/threadRowLayout.ts` (re-exported by
//! `apps/web/src/components/sidebar/sidebarRowLayout.ts`), tests from `threadRowLayout.test.ts`.
//! Only resolving a layout is ported: rt3c draws the default layout, and upstream's layout
//! editor (moving items, adding spacers, changing forms) is out of scope.

use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Line {
    Top,
    Middle,
    Bottom,
    Hidden,
}

/// `SIDEBAR_ROW_LINES`, in order.
pub const LINES: [Line; 4] = [Line::Top, Line::Middle, Line::Bottom, Line::Hidden];

impl Line {
    pub fn as_str(self) -> &'static str {
        match self {
            Line::Top => "top",
            Line::Middle => "middle",
            Line::Bottom => "bottom",
            Line::Hidden => "hidden",
        }
    }
}

/// `SIDEBAR_ROW_ITEMS` ids. Stored in client settings upstream, so the strings never change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ItemId {
    Title,
    ProjectIcon,
    ProjectName,
    Environment,
    Branch,
    Terminals,
    PullRequest,
    Issues,
    /// Stored as "agents" from before it was named; the provider running the thread.
    Agents,
    Subagents,
    /// The time since the last activity, or in its place the thread's status (Working, Done…).
    Time,
    Spacer,
}

/// `SIDEBAR_ROW_ITEMS`, in order.
pub const ITEMS: [ItemId; 12] = [
    ItemId::Title,
    ItemId::ProjectIcon,
    ItemId::ProjectName,
    ItemId::Environment,
    ItemId::Branch,
    ItemId::Terminals,
    ItemId::PullRequest,
    ItemId::Issues,
    ItemId::Agents,
    ItemId::Subagents,
    ItemId::Time,
    ItemId::Spacer,
];

impl ItemId {
    pub fn as_str(self) -> &'static str {
        match self {
            ItemId::Title => "title",
            ItemId::ProjectIcon => "projectIcon",
            ItemId::ProjectName => "projectName",
            ItemId::Environment => "environment",
            ItemId::Branch => "branch",
            ItemId::Terminals => "terminals",
            ItemId::PullRequest => "pullRequest",
            ItemId::Issues => "issues",
            ItemId::Agents => "agents",
            ItemId::Subagents => "subagents",
            ItemId::Time => "time",
            ItemId::Spacer => "spacer",
        }
    }

    fn parse(s: &str) -> Option<ItemId> {
        ITEMS.into_iter().find(|i| i.as_str() == s)
    }

    /// `sidebarRowItemForms`: the forms an item can take, default first; empty for one look.
    pub fn forms(self) -> &'static [Form] {
        match self {
            ItemId::Environment | ItemId::Branch => &[Form::Wide, Form::Compact],
            ItemId::Title => &[Form::Truncate, Form::Wrap],
            _ => &[],
        }
    }
}

/// `SidebarRowItemForm`: environment and branch show as icon and name ("wide") or icon only
/// ("compact"); the title stays on one line ("truncate") or wraps ("wrap").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    Wide,
    Compact,
    Truncate,
    Wrap,
}

impl Form {
    fn as_str(self) -> &'static str {
        match self {
            Form::Wide => "wide",
            Form::Compact => "compact",
            Form::Truncate => "truncate",
            Form::Wrap => "wrap",
        }
    }
}

/// `SidebarRowToken`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub id: ItemId,
    pub form: Option<Form>,
    /// Unique within a layout, so several spacers can be told apart.
    pub key: String,
}

/// `SidebarRowLayout`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub top: Vec<Token>,
    pub middle: Vec<Token>,
    pub bottom: Vec<Token>,
    pub hidden: Vec<Token>,
    /// Lines kept even when empty, so every card has the same height (middle and bottom only).
    pub keep_lines: Vec<Line>,
}

impl Layout {
    pub fn line(&self, line: Line) -> &[Token] {
        match line {
            Line::Top => &self.top,
            Line::Middle => &self.middle,
            Line::Bottom => &self.bottom,
            Line::Hidden => &self.hidden,
        }
    }

    fn line_mut(&mut self, line: Line) -> &mut Vec<Token> {
        match line {
            Line::Top => &mut self.top,
            Line::Middle => &mut self.middle,
            Line::Bottom => &mut self.bottom,
            Line::Hidden => &mut self.hidden,
        }
    }
}

/// `DefaultStoredLayout`: each line as stored ("id" or "id:form"), and the kept lines.
pub struct StoredDefaults {
    pub top: &'static [&'static str],
    pub middle: &'static [&'static str],
    pub bottom: &'static [&'static str],
    pub hidden: &'static [&'static str],
    pub keep: &'static [Line],
}

impl StoredDefaults {
    fn line(&self, line: Line) -> &'static [&'static str] {
        match line {
            Line::Top => self.top,
            Line::Middle => self.middle,
            Line::Bottom => self.bottom,
            Line::Hidden => self.hidden,
        }
    }
}

/// `DEFAULT_STORED_LAYOUT`: the card every new user sees.
pub const DEFAULT_STORED_LAYOUT: StoredDefaults = StoredDefaults {
    top: &["projectIcon", "projectName", "spacer", "time"],
    middle: &["title"],
    bottom: &[
        "environment:wide",
        "spacer",
        "terminals",
        "subagents",
        "pullRequest",
        "issues",
        "agents",
    ],
    hidden: &["branch:wide"],
    keep: &[],
};

/// `MOBILE_DEFAULT_STORED_LAYOUT`: mobile's two-line look.
pub const MOBILE_DEFAULT_STORED_LAYOUT: StoredDefaults = StoredDefaults {
    top: &["projectIcon", "title:wrap", "time"],
    middle: &[],
    bottom: &["environment:wide", "spacer", "pullRequest", "agents"],
    hidden: &[
        "projectName",
        "branch:wide",
        "terminals",
        "subagents",
        "issues",
    ],
    keep: &[Line::Middle, Line::Bottom],
};

/// `StoredSidebarRowLayout`: line name (or "keep") to stored values, as client settings hold it.
pub type Stored = BTreeMap<String, Vec<String>>;

fn parse_token(stored: &str) -> Option<(ItemId, Option<Form>)> {
    let mut parts = stored.split(':');
    let id = ItemId::parse(parts.next()?)?;
    let form = parts.next();
    let forms = id.forms();
    let form = forms
        .iter()
        .copied()
        .find(|f| Some(f.as_str()) == form)
        .or_else(|| forms.first().copied());
    Some((id, form))
}

/// `resolveSidebarRowLayout`: a stored layout made whole. Unknown values are dropped, each item
/// appears once (spacers may repeat), a hidden title goes back to the middle line, and items the
/// stored layout never mentions take their default line.
pub fn resolve_sidebar_row_layout(stored: &Stored, defaults: &StoredDefaults) -> Layout {
    let mut layout = Layout::default();
    let mut placed: Vec<ItemId> = Vec::new();
    let mut spacers = 0;
    let mut place = |layout: &mut Layout, line: Line, (id, form): (ItemId, Option<Form>)| {
        if id == ItemId::Spacer {
            if line != Line::Hidden {
                layout.line_mut(line).push(Token {
                    id,
                    form,
                    key: format!("spacer-{spacers}"),
                });
                spacers += 1;
            }
            return;
        }
        if placed.contains(&id) {
            return;
        }
        placed.push(id);
        // Every row needs its title, so a hidden title goes back to the middle line.
        let line = if id == ItemId::Title && line == Line::Hidden {
            Line::Middle
        } else {
            line
        };
        layout.line_mut(line).push(Token {
            id,
            form,
            key: id.as_str().into(),
        });
    };
    let has_stored = LINES
        .iter()
        .any(|l| stored.get(l.as_str()).is_some_and(|v| !v.is_empty()));
    // Height is all-or-nothing: an older layout that kept one line keeps both.
    let keeps = if has_stored {
        stored
            .get("keep")
            .is_some_and(|k| k.iter().any(|l| l == "middle" || l == "bottom"))
    } else {
        defaults
            .keep
            .iter()
            .any(|l| matches!(l, Line::Middle | Line::Bottom))
    };
    if keeps {
        layout.keep_lines = vec![Line::Middle, Line::Bottom];
    }
    for line in LINES {
        if has_stored {
            for value in stored.get(line.as_str()).into_iter().flatten() {
                if let Some(token) = parse_token(value) {
                    place(&mut layout, line, token);
                }
            }
        } else {
            for value in defaults.line(line) {
                if let Some(token) = parse_token(value) {
                    place(&mut layout, line, token);
                }
            }
        }
    }
    // Items a saved layout never mentions, such as ones added later, take their default line.
    for line in LINES {
        for value in defaults.line(line) {
            if let Some(token) = parse_token(value).filter(|(id, _)| *id != ItemId::Spacer) {
                place(&mut layout, line, token);
            }
        }
    }
    layout
}

/// `DEFAULT_SIDEBAR_ROW_LAYOUT`.
pub fn default_layout() -> Layout {
    resolve_sidebar_row_layout(&Stored::new(), &DEFAULT_STORED_LAYOUT)
}

fn stored_lines(layout: &Layout) -> Stored {
    let mut out: Stored = LINES
        .iter()
        .map(|&line| {
            let values = layout
                .line(line)
                .iter()
                .map(|t| match t.form {
                    Some(form) => format!("{}:{}", t.id.as_str(), form.as_str()),
                    None => t.id.as_str().into(),
                })
                .collect();
            (line.as_str().into(), values)
        })
        .collect();
    out.insert(
        "keep".into(),
        layout
            .keep_lines
            .iter()
            .map(|l| l.as_str().into())
            .collect(),
    );
    out
}

/// `storedSidebarRowLayout`: a layout equal to the default saves as `{}`, so later default
/// changes still reach it.
pub fn stored_sidebar_row_layout(layout: &Layout, defaults: &StoredDefaults) -> Stored {
    let stored = stored_lines(layout);
    if stored == stored_lines(&resolve_sidebar_row_layout(&Stored::new(), defaults)) {
        Stored::new()
    } else {
        stored
    }
}

/// What each visible line of one card holds, or `None` when it folds away.
#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedLines {
    pub top: Option<Vec<Token>>,
    pub middle: Option<Vec<Token>>,
    pub bottom: Option<Vec<Token>>,
}

/// `resolveSidebarRowLines`: a line with nothing but agents and spacers folds, and its agents
/// join the title's line. A kept line holds its place unless it has no items at all. A spacer
/// counts: a line holding only a spacer is a blank line someone asked for.
pub fn resolve_sidebar_row_lines(
    lines: &Layout,
    title_line: Line,
    keep_lines: &[Line],
    has_content: impl Fn(&Token) -> bool,
) -> ResolvedLines {
    let folds = |line: Line| {
        let tokens = lines.line(line);
        let kept = line != Line::Top && keep_lines.contains(&line) && !tokens.is_empty();
        line != Line::Top
            && line != title_line
            && !kept
            && !tokens
                .iter()
                .any(|t| t.id != ItemId::Agents && t.id != ItemId::Spacer && has_content(t))
    };
    let folded: Vec<Line> = [Line::Middle, Line::Bottom]
        .into_iter()
        .filter(|&l| folds(l))
        .collect();
    let folded_agents: Vec<Token> = folded
        .iter()
        .flat_map(|&l| lines.line(l).iter().filter(|t| t.id == ItemId::Agents))
        .cloned()
        .collect();
    let resolve = |line: Line| {
        if folded.contains(&line) {
            return None;
        }
        let mut tokens = lines.line(line).to_vec();
        if line == title_line {
            tokens.extend(folded_agents.iter().cloned());
        }
        Some(tokens)
    };
    ResolvedLines {
        top: resolve(Line::Top),
        middle: resolve(Line::Middle),
        bottom: resolve(Line::Bottom),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored(lines: &[(&str, &[&str])]) -> Stored {
        lines
            .iter()
            .map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect()))
            .collect()
    }

    fn ids(tokens: &Option<Vec<Token>>) -> Option<Vec<ItemId>> {
        tokens.as_ref().map(|t| t.iter().map(|t| t.id).collect())
    }

    mod thread_row_lines {
        use super::*;

        fn layout() -> Layout {
            resolve_sidebar_row_layout(
                &stored(&[
                    ("top", &["projectIcon", "projectName", "spacer"]),
                    ("middle", &["title"]),
                    ("bottom", &["branch", "spacer", "agents"]),
                ]),
                &DEFAULT_STORED_LAYOUT,
            )
        }

        fn resolve(has_branch: bool, keep: &[Line]) -> ResolvedLines {
            resolve_sidebar_row_lines(&layout(), Line::Middle, keep, |t| {
                t.id == ItemId::Title || (t.id == ItemId::Branch && has_branch)
            })
        }

        #[test]
        fn folds_a_line_with_only_agents_and_spacers_and_moves_its_agents_to_the_titles_line() {
            let lines = resolve(false, &[]);
            assert_eq!(lines.bottom, None);
            assert_eq!(
                ids(&lines.middle),
                Some(vec![ItemId::Title, ItemId::Agents])
            );
            assert_eq!(
                ids(&resolve(true, &[]).bottom).map(|b| b[..3].to_vec()),
                Some(vec![ItemId::Branch, ItemId::Spacer, ItemId::Agents])
            );
        }

        #[test]
        fn keeps_a_kept_line_with_items_a_spacer_included_but_never_one_with_nothing_on_it() {
            assert!(resolve(false, &[Line::Bottom]).bottom.is_some());
            let empty = Layout {
                bottom: vec![],
                ..layout()
            };
            let lines = resolve_sidebar_row_lines(&empty, Line::Middle, &[Line::Bottom], |_| true);
            assert_eq!(lines.bottom, None);
            let spacer_only = Layout {
                bottom: vec![Token {
                    id: ItemId::Spacer,
                    form: None,
                    key: "spacer-9".into(),
                }],
                ..layout()
            };
            let kept =
                resolve_sidebar_row_lines(&spacer_only, Line::Middle, &[Line::Bottom], |_| false);
            assert!(kept.bottom.is_some());
            let unkept = resolve_sidebar_row_lines(&spacer_only, Line::Middle, &[], |_| false);
            assert_eq!(unkept.bottom, None);
        }
    }

    /// `it.each` "tolerates $name and fills in what it never mentions".
    #[test]
    fn stored_layouts_tolerate_junk_duplicates_and_a_hidden_title() {
        let cases = [
            stored(&[("top", &["", ":", "bogus", "branch:bogus"])]),
            stored(&[
                ("top", &["title", "time"]),
                ("bottom", &["title", "time", "time"]),
            ]),
            stored(&[
                ("hidden", &["title", "spacer"]),
                ("keep", &["top", "hidden"]),
            ]),
        ];
        for case in cases {
            let layout = resolve_sidebar_row_layout(&case, &DEFAULT_STORED_LAYOUT);
            let mut placed: Vec<ItemId> = LINES
                .iter()
                .flat_map(|&l| layout.line(l).iter().map(|t| t.id))
                .filter(|&id| id != ItemId::Spacer)
                .collect();
            placed.sort();
            let mut all: Vec<ItemId> = ITEMS.into_iter().filter(|&i| i != ItemId::Spacer).collect();
            all.sort();
            assert_eq!(placed, all, "{case:?}");
            assert!(!layout.hidden.iter().any(|t| t.id == ItemId::Title));
            assert!(layout.keep_lines.is_empty());
            assert_eq!(
                resolve_sidebar_row_layout(
                    &stored_sidebar_row_layout(&layout, &DEFAULT_STORED_LAYOUT),
                    &DEFAULT_STORED_LAYOUT
                ),
                layout
            );
        }
    }

    #[test]
    fn saves_an_unchanged_mobile_layout_as_empty_so_later_default_changes_reach_it() {
        let layout = resolve_sidebar_row_layout(&Stored::new(), &MOBILE_DEFAULT_STORED_LAYOUT);
        assert_eq!(
            layout.top.iter().map(|t| t.id).collect::<Vec<_>>(),
            vec![ItemId::ProjectIcon, ItemId::Title, ItemId::Time]
        );
        assert!(stored_sidebar_row_layout(&layout, &MOBILE_DEFAULT_STORED_LAYOUT).is_empty());
    }

    /// "saves Environment as icon only, and keeps an unchanged layout saved as empty". The edit
    /// itself (`setSidebarRowTokenForm`) is the layout editor's, so the compact form is stored
    /// directly here.
    #[test]
    fn item_forms_resolve_and_an_unchanged_layout_saves_as_empty() {
        let layout = default_layout();
        assert!(stored_sidebar_row_layout(&layout, &DEFAULT_STORED_LAYOUT).is_empty());
        let mut stored = stored_lines(&layout);
        stored.get_mut("bottom").unwrap()[0] = "environment:compact".into();
        let compact = resolve_sidebar_row_layout(&stored, &DEFAULT_STORED_LAYOUT);
        assert_eq!(compact.bottom[0].form, Some(Form::Compact));
        assert_eq!(
            stored_sidebar_row_layout(&compact, &DEFAULT_STORED_LAYOUT)["bottom"][0],
            "environment:compact"
        );
    }

    #[test]
    fn the_default_card_matches_upstream() {
        let layout = default_layout();
        let line = |l: Line| layout.line(l).iter().map(|t| t.id).collect::<Vec<_>>();
        use ItemId::*;
        assert_eq!(
            line(Line::Top),
            vec![ProjectIcon, ProjectName, Spacer, Time]
        );
        assert_eq!(line(Line::Middle), vec![Title]);
        assert_eq!(
            line(Line::Bottom),
            vec![
                Environment,
                Spacer,
                Terminals,
                Subagents,
                PullRequest,
                Issues,
                Agents
            ]
        );
        assert_eq!(line(Line::Hidden), vec![Branch]);
        assert_eq!(layout.bottom[0].form, Some(Form::Wide));
        assert_eq!(layout.middle[0].form, Some(Form::Truncate));
    }
}
