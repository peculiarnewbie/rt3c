//! The settings section nav. Upstream:
//! `apps/web/src/components/settings/SettingsSidebarNav.tsx` and the nav groups in
//! `settingsSearch.ts` at `UPSTREAM`.
//!
//! Upstream's nav is a fixed list of routes. rt3c settings pages are `Region::SettingsPage`
//! features, so this keeps upstream's groups and order and appends any page feature whose title
//! has no upstream entry. Page bodies are hosted by `lib.rs`.

use rune::{Color, El, Icon, ScrollSpec, col, icon, row, text};
use t3_kernel::{AppState, Region};
use t3_ui::primitives::kbd::{KbdVariant, kbd};
use t3_ui::{Palette, type_scale};

use crate::SettingsShellState;
use crate::icons;

pub(crate) struct Item {
    pub title: &'static str,
    pub icon: &'static Icon,
}

pub(crate) struct Group {
    pub heading: &'static str,
    pub hidden: bool,
    pub items: &'static [Item],
}

/// Upstream `ALL_SETTINGS_NAV_GROUPS`: the default nav. `Secrets` is absent, as upstream
/// hides it until some environment enables secret providers; rt3c has no such capability yet.
const GROUPS: &[Group] = &[
    Group {
        heading: "Preferences",
        hidden: true,
        items: &[
            Item {
                title: "General",
                icon: &icons::SETTINGS,
            },
            Item {
                title: "Appearance",
                icon: &icons::PALETTE,
            },
            Item {
                title: "Chat",
                icon: &icons::MESSAGE_SQUARE_TEXT,
            },
            Item {
                title: "Diffs & pull requests",
                icon: &icons::FILE_DIFF,
            },
            Item {
                title: "Keybindings",
                icon: &icons::KEYBOARD,
            },
            Item {
                title: "Voice",
                icon: &icons::MIC,
            },
            Item {
                title: "SnapShots",
                icon: &icons::SNAP_SHOT,
            },
        ],
    },
    Group {
        heading: "Agents",
        hidden: false,
        items: &[
            Item {
                title: "Providers",
                icon: &icons::BOT,
            },
            Item {
                title: "Threads",
                icon: &icons::MESSAGES_SQUARE,
            },
            Item {
                title: "Browser",
                icon: &icons::GLOBE,
            },
            Item {
                title: "Devices",
                icon: &icons::SMARTPHONE,
            },
            Item {
                title: "Scheduled tasks",
                icon: &icons::CALENDAR_CLOCK,
            },
        ],
    },
    Group {
        heading: "Code",
        hidden: false,
        items: &[
            Item {
                title: "Projects",
                icon: &icons::PANELS_TOP_LEFT,
            },
            Item {
                title: "Source control & issues",
                icon: &icons::GIT_BRANCH,
            },
            Item {
                title: "Worktrees",
                icon: &icons::FOLDER_TREE,
            },
        ],
    },
    Group {
        heading: "Connections",
        hidden: false,
        items: &[
            Item {
                title: "Environments",
                icon: &icons::SERVER,
            },
            Item {
                title: "Sharing & access",
                icon: &icons::SHIELD_CHECK,
            },
        ],
    },
    Group {
        heading: "More",
        hidden: true,
        items: &[
            Item {
                title: "Maintenance",
                icon: &icons::WRENCH,
            },
            Item {
                title: "Labs",
                icon: &icons::FLASK_CONICAL,
            },
            Item {
                title: "About",
                icon: &icons::INFO,
            },
            Item {
                title: "Archive",
                icon: &icons::ARCHIVE,
            },
        ],
    },
];

/// The nav column: a scrolling `SidebarContent`-shaped list inside the modal's left pane.
/// `active` is the page title currently shown in the content pane.
pub(crate) fn nav(s: &AppState, active: &str) -> El {
    let p = t3_ui::palette(s.dark);
    let tint = NavTint::new(&p, s.dark);
    let mut groups = col().key("settings-shell/nav/groups").w_full().gap(16.0);

    for (index, group) in GROUPS.iter().enumerate() {
        groups = groups.child(nav_group(&p, &tint, index, group, active));
    }

    let extras = extra_pages();
    if !extras.is_empty() {
        let items: Vec<Item> = extras
            .into_iter()
            .map(|title| Item {
                title,
                icon: &icons::SETTINGS,
            })
            .collect();
        groups = groups.child(extra_group(&p, &tint, &items, active));
    }

    let scroll = col()
        .key("settings-shell/nav-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(12.0)
        .child(
            col()
                .key("settings-shell/nav/group")
                .w_full()
                .padding(8.0)
                .gap(8.0)
                .child(search_row(&p, &tint))
                .child(groups),
        );

    col()
        .key("settings-shell/nav")
        .role("navigation")
        .label("Settings sections")
        .w(240.0)
        .h_full()
        .shrink()
        .fill(tint.bg)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.border)
        .border_layout()
        .child(scroll)
}

/// The settings nav is a sidebar outside `[data-app-sidebar]`, so the root `--sidebar: var(--card)`
/// re-theme applies: its rows are the foreground over the card, not the app sidebar's over black.
/// TODO(t3-ui): expose `--sidebar`, `--sidebar-row-hover`, `--sidebar-row-active` and
/// `--sidebar-row-selected` for a sidebar outside the app sidebar, instead of the app-sidebar
/// palette entries.
struct NavTint {
    bg: Color,
    hover: Color,
    press: Color,
    selected: Color,
}

impl NavTint {
    fn new(p: &Palette, dark: bool) -> Self {
        if dark {
            // TODO(t3-ui): `--sidebar-row-hover`, `--sidebar-row-active` and
            // `--sidebar-row-selected` for a sidebar outside `[data-app-sidebar]`. The palette's
            // sidebar row tokens are flattened onto black; on this `card` surface the closest
            // token is `input`.
            Self {
                bg: p.card,
                hover: p.input,
                press: p.input,
                selected: p.input,
            }
        } else {
            Self {
                bg: p.sidebar,
                hover: p.sidebar_row_hover,
                press: p.sidebar_row_active,
                selected: p.sidebar_row_selected,
            }
        }
    }
}

/// The search row at the top of `SidebarContent`. Upstream filters every searchable setting;
/// rt3c has no settings index yet, so this is the field's resting shape only.
fn search_row(p: &Palette, tint: &NavTint) -> El {
    row()
        .key("settings-shell/nav/search")
        .w_full()
        .h(32.0)
        .radius(6.0)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .hover_group()
        .hover_fill(tint.hover)
        .child(
            icon(&icons::SEARCH, 16.0)
                .key("settings-shell/nav/search-icon")
                // TODO(t3-ui): `--sidebar-icon-color` (sidebar-muted-foreground at 85% over the
                // sidebar); the palette has no icon token.
                .color(p.sidebar_muted_fg.alpha(0.8))
                .group_color(p.fg),
        )
        .child(
            text("Search")
                .key("settings-shell/nav/search-text")
                .font(type_scale::SM_MEDIUM)
                .color(p.sidebar_muted_fg)
                .group_color(p.fg)
                .grow(1.0)
                .truncate(),
        )
        .child(kbd(p, "/", KbdVariant::Default))
}

fn nav_group(p: &Palette, tint: &NavTint, index: usize, group: &Group, active: &str) -> El {
    let mut column = col()
        .key(format!("settings-shell/nav/group/{index}"))
        .w_full()
        .gap(4.0);

    if !group.hidden {
        column = column.child(
            text(group.heading)
                .key(format!("settings-shell/nav/group/{index}/heading"))
                .role("heading")
                .font(type_scale::XS_MEDIUM.lh(16.0))
                .color(p.sidebar_muted_fg.alpha(0.8))
                .px(8.0),
        );
    }

    let mut menu = col()
        .key(format!("settings-shell/nav/group/{index}/menu"))
        .role("group")
        .label(group.heading)
        .w_full()
        .gap(4.0);
    for item in group.items {
        menu = menu.child(nav_item(p, tint, item, active == item.title));
    }
    column.child(menu)
}

/// A page feature registered for a title upstream does not name, in registry order.
fn extra_pages() -> Vec<&'static str> {
    t3_kernel::registry()
        .iter()
        .filter_map(|f| match f.region {
            Region::SettingsPage { title } => Some(title),
            _ => None,
        })
        .filter(|title| !is_upstream(title))
        .collect()
}

fn extra_group(p: &Palette, tint: &NavTint, items: &[Item], active: &str) -> El {
    let mut menu = col()
        .key("settings-shell/nav/group/extra/menu")
        .role("group")
        .label("More")
        .w_full()
        .gap(4.0);
    for item in items {
        menu = menu.child(nav_item(p, tint, item, active == item.title));
    }
    col()
        .key("settings-shell/nav/group/extra")
        .w_full()
        .gap(4.0)
        .child(menu)
}

fn nav_item(p: &Palette, tint: &NavTint, item: &Item, active: bool) -> El {
    let title = item.title;
    // `SidebarMenuButton` rests at `text-sidebar-muted-foreground/80`.
    let fg = if active {
        p.fg
    } else {
        p.sidebar_muted_fg.alpha(0.8)
    };
    let fill = if active {
        tint.selected
    } else {
        Color::TRANSPARENT
    };
    row()
        .key(format!("settings-shell/nav/item/{title}"))
        .role("button")
        .label(title)
        .focusable(true)
        .w_full()
        .h(32.0)
        .radius(8.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .fill(fill)
        .hover_fill(tint.hover)
        .press_fill(tint.press)
        .hover_group()
        .child(
            icon(item.icon, 16.0)
                .key(format!("settings-shell/nav/item/{title}/icon"))
                .color(if active {
                    p.fg
                } else {
                    // TODO(t3-ui): `--sidebar-icon-color` (sidebar-muted-foreground at 85%)
                    p.sidebar_muted_fg.alpha(0.85)
                })
                .group_color(p.fg),
        )
        .child(
            text(title)
                .key(format!("settings-shell/nav/item/{title}/text"))
                .font(type_scale::SM_MEDIUM)
                .color(fg)
                .group_color(p.fg)
                .grow(1.0)
                .truncate(),
        )
        .on_press(move |s: &mut AppState| {
            s.slots.get_mut::<SettingsShellState>().page = Some(title);
        })
}

/// The breadcrumb label for a page: an upstream title, else a registered page feature's title.
/// `None` for an unregistered page, which upstream shows as just "Settings".
pub(crate) fn label(page: &str) -> Option<&'static str> {
    if page.is_empty() {
        return None;
    }
    GROUPS
        .iter()
        .flat_map(|group| group.items)
        .find(|item| item.title == page)
        .map(|item| item.title)
        .or_else(|| {
            t3_kernel::registry().iter().find_map(|f| match f.region {
                Region::SettingsPage { title } if title == page => Some(title),
                _ => None,
            })
        })
}

fn is_upstream(title: &str) -> bool {
    GROUPS
        .iter()
        .flat_map(|group| group.items)
        .any(|item| item.title == title)
}
