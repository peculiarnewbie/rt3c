//! What the thread details card lists and in what order, plus the editor and project script data
//! its rows show. Upstream at `UPSTREAM`: `apps/web/src/components/chat/threadDetailsItems.ts`
//! (with its `.test.ts` cases below), `packages/contracts/src/editor.ts` (`EDITORS`) and
//! `apps/web/src/editorPreferences.ts` (`usePreferredEditor`).
//!
//! The items menu and its saved overrides are out of scope (rt3c keeps no client settings yet),
//! so the card renders [`resolve_visibility`] and [`resolve_order`] of empty settings: the
//! defaults. The functions take the settings anyway so they port upstream's cases.

/// A card item the user can show or hide (`THREAD_DETAILS_ITEMS`). Ids are stored in client
/// settings upstream, so never rename one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DetailsItem {
    pub id: &'static str,
    pub label: &'static str,
    pub default_visible: bool,
}

const fn item(id: &'static str, label: &'static str, default_visible: bool) -> DetailsItem {
    DetailsItem {
        id,
        label,
        default_visible,
    }
}

pub const THREAD_DETAILS_ITEMS: &[DetailsItem] = &[
    item("environment", "Environment and worktree", true),
    item("openIn", "Open in editor", true),
    item("scripts", "Project scripts", true),
    item("branch", "Branch and pull request", true),
    item("gitActions", "Git actions", true),
    item("changes", "Changes", true),
    item("servers", "Servers", true),
    item("automations", "Automations", true),
    item("lineage", "Lineage", true),
    item("sideChats", "Side chats", true),
    item("tasks", "Agent tasks", false),
    item("usage", "Usage limits", false),
    item("context", "Context window", false),
    item("machineLoad", "Machine load", false),
];

/// The client settings the card reads (`threadDetailsItems`, `threadDetailsUsageEnabled`,
/// `threadDetailsOrder`). `Default` is a new user's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DetailsSettings {
    /// Overrides that differ from the default, by item id.
    pub items: Vec<(String, bool)>,
    /// The retired Labs toggle that showed Usage and Context.
    pub usage_enabled: bool,
    /// A saved block order; empty is the default.
    pub order: Vec<String>,
}

impl DetailsSettings {
    fn override_for(&self, id: &str) -> Option<bool> {
        self.items.iter().find(|(k, _)| k == id).map(|(_, v)| *v)
    }
}

/// People who turned on the retired Labs toggle keep Usage and Context until they change them.
fn default_visible(item: &DetailsItem, settings: &DetailsSettings) -> bool {
    if item.id == "usage" || item.id == "context" {
        settings.usage_enabled
    } else {
        item.default_visible
    }
}

/// `resolveThreadDetailsVisibility`: each item's visibility, by item id.
pub fn resolve_visibility(settings: &DetailsSettings) -> Vec<(&'static str, bool)> {
    THREAD_DETAILS_ITEMS
        .iter()
        .map(|item| {
            let visible = settings
                .override_for(item.id)
                .unwrap_or_else(|| default_visible(item, settings));
            (item.id, visible)
        })
        .collect()
}

/// Whether `id` is visible in a [`resolve_visibility`] result.
pub fn is_visible(visibility: &[(&'static str, bool)], id: &str) -> bool {
    visibility.iter().any(|(k, v)| *k == id && *v)
}

/// `setThreadDetailsItem`: the overrides after showing or hiding `item`; stores only choices that
/// differ from the default, so a later default change reaches everyone else.
pub fn set_item(settings: &DetailsSettings, item: &DetailsItem, visible: bool) -> Vec<(String, bool)> {
    let mut rest: Vec<(String, bool)> = settings
        .items
        .iter()
        .filter(|(k, _)| k != item.id)
        .cloned()
        .collect();
    if visible != default_visible(item, settings) {
        rest.push((item.id.to_owned(), visible));
    }
    rest
}

/// A block's section group: neighbours of one group share a section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockGroup {
    Workspace,
    VersionControl,
}

/// One of the card's movable blocks (`THREAD_DETAILS_BLOCKS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DetailsBlock {
    pub id: &'static str,
    pub group: Option<BlockGroup>,
    pub label: &'static str,
}

const fn block(id: &'static str, group: Option<BlockGroup>, label: &'static str) -> DetailsBlock {
    DetailsBlock { id, group, label }
}

pub const THREAD_DETAILS_BLOCKS: &[DetailsBlock] = &[
    block("environment", Some(BlockGroup::Workspace), "Environment and worktree"),
    block("openIn", Some(BlockGroup::Workspace), "Open in editor"),
    block("scripts", Some(BlockGroup::Workspace), "Project scripts"),
    block("branch", Some(BlockGroup::VersionControl), "Branch and pull request"),
    block("git", Some(BlockGroup::VersionControl), "Git actions"),
    block("repositories", Some(BlockGroup::VersionControl), "Repositories"),
    block("servers", None, "Servers"),
    block("automations", None, "Automations"),
    block("relationships", None, "Lineage and side chats"),
    block("tasks", None, "Agent tasks"),
    block("usage", None, "Usage limits"),
    block("context", None, "Context window"),
    block("machineLoad", None, "Machine load"),
];

pub fn details_block(id: &str) -> Option<&'static DetailsBlock> {
    THREAD_DETAILS_BLOCKS.iter().find(|b| b.id == id)
}

/// `resolveThreadDetailsOrder`: the saved order first (unknown ids and repeats dropped); a block
/// it never mentions, such as one added later, keeps its default neighbour.
pub fn resolve_order(settings: &DetailsSettings) -> Vec<&'static str> {
    let mut order: Vec<&'static str> = Vec::new();
    for id in &settings.order {
        if let Some(block) = details_block(id)
            && !order.contains(&block.id)
        {
            order.push(block.id);
        }
    }
    for (index, block) in THREAD_DETAILS_BLOCKS.iter().enumerate() {
        if order.contains(&block.id) {
            continue;
        }
        let at = match index {
            0 => 0,
            _ => {
                let previous = THREAD_DETAILS_BLOCKS[index - 1].id;
                order.iter().position(|id| *id == previous).map_or(0, |i| i + 1)
            }
        };
        order.insert(at, block.id);
    }
    order
}

/// `moveThreadDetailsBlock`: moves `id` to where `target` is (`arrayMove`); an order equal to the
/// default saves as empty.
pub fn move_block(order: &[&'static str], id: &str, target: &str) -> Vec<&'static str> {
    let mut next = order.to_vec();
    if let (Some(from), Some(to)) = (
        next.iter().position(|b| *b == id),
        next.iter().position(|b| *b == target),
    ) {
        let moved = next.remove(from);
        next.insert(to, moved);
    }
    if is_default_order(&next) {
        Vec::new()
    } else {
        next
    }
}

pub fn is_default_order(order: &[&'static str]) -> bool {
    order.len() == THREAD_DETAILS_BLOCKS.len()
        && order.iter().zip(THREAD_DETAILS_BLOCKS).all(|(a, b)| *a == b.id)
}

/// The editors upstream can open a folder in (`EDITORS`), in its preference order, with their
/// labels. The first one the server reports available is the default choice.
pub const EDITORS: &[(&str, &str)] = &[
    ("cursor", "Cursor"),
    ("trae", "Trae"),
    ("kiro", "Kiro"),
    ("vscode", "VS Code"),
    ("vscode-insiders", "VS Code Insiders"),
    ("vscodium", "VSCodium"),
    ("zed", "Zed"),
    ("antigravity", "Antigravity"),
    ("idea", "IntelliJ IDEA"),
    ("aqua", "Aqua"),
    ("clion", "CLion"),
    ("datagrip", "DataGrip"),
    ("dataspell", "DataSpell"),
    ("goland", "GoLand"),
    ("phpstorm", "PhpStorm"),
    ("pycharm", "PyCharm"),
    ("rider", "Rider"),
    ("rubymine", "RubyMine"),
    ("rustrover", "RustRover"),
    ("webstorm", "WebStorm"),
    ("file-manager", "File Manager"),
    ("devin", "Devin"),
];

/// `editorLabelForPlatform` off macOS and Windows: the editor's label (`Editor` when unknown).
pub fn editor_label(id: &str) -> &'static str {
    EDITORS
        .iter()
        .find(|(k, _)| *k == id)
        .map_or("Editor", |(_, label)| label)
}

/// `usePreferredEditor` with nothing remembered yet (rt3c keeps no `LAST_EDITOR_KEY`): the first
/// of [`EDITORS`] the server has.
pub fn preferred_editor(available: &[String]) -> Option<&'static str> {
    EDITORS
        .iter()
        .map(|(id, _)| *id)
        .find(|id| available.iter().any(|a| a == id))
}

/// A project's script (`ProjectScript`), as the card's scripts row shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectScript {
    pub id: String,
    pub name: String,
    /// `ProjectScriptIcon`: `play`, `test`, `lint`, `configure`, `build` or `debug`.
    pub icon: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usage() -> &'static DetailsItem {
        THREAD_DETAILS_ITEMS.iter().find(|i| i.id == "usage").unwrap()
    }
    fn servers() -> &'static DetailsItem {
        THREAD_DETAILS_ITEMS.iter().find(|i| i.id == "servers").unwrap()
    }
    fn settings(items: &[(&str, bool)], usage_enabled: bool) -> DetailsSettings {
        DetailsSettings {
            items: items.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
            usage_enabled,
            order: Vec::new(),
        }
    }
    fn order(ids: &[&str]) -> DetailsSettings {
        DetailsSettings {
            order: ids.iter().map(|s| (*s).to_owned()).collect(),
            ..DetailsSettings::default()
        }
    }

    #[test]
    fn resolves_usage_and_context_from_overrides_and_the_retired_labs_flag() {
        let rows: [(bool, &[(&str, bool)], bool, bool); 4] = [
            (false, &[], false, false),
            (true, &[], true, true),
            (true, &[("usage", false)], false, true),
            (false, &[("usage", true), ("retired", false)], true, false),
        ];
        for (legacy, items, usage, context) in rows {
            let visibility = resolve_visibility(&settings(items, legacy));
            assert_eq!(is_visible(&visibility, "usage"), usage, "{legacy} {items:?}");
            assert_eq!(is_visible(&visibility, "context"), context, "{legacy} {items:?}");
            assert!(is_visible(&visibility, "servers"));
        }
    }

    #[test]
    fn stores_only_choices_that_differ_from_the_default() {
        let legacy_on = settings(&[], true);
        assert_eq!(set_item(&legacy_on, usage(), false), vec![("usage".to_owned(), false)]);
        assert_eq!(set_item(&legacy_on, usage(), true), vec![]);
        let hidden = settings(&[("servers", false)], false);
        assert_eq!(set_item(&hidden, servers(), true), vec![]);
    }

    #[test]
    fn orders_blocks_from_the_saved_list_keeping_unknown_ids_out_and_missing_ones_near_their_default_neighbor()
     {
        assert_eq!(
            resolve_order(&order(&[
                "relationships",
                "retired",
                "environment",
                "branch",
                "relationships"
            ])),
            vec![
                "relationships",
                "tasks",
                "usage",
                "context",
                "machineLoad",
                "environment",
                "openIn",
                "scripts",
                "branch",
                "git",
                "repositories",
                "servers",
                "automations",
            ]
        );
    }

    #[test]
    fn saves_an_order_equal_to_the_default_as_empty() {
        let default = resolve_order(&DetailsSettings::default());
        let moved = move_block(&default, "usage", "environment");
        assert_eq!(moved[0], "usage");
        let saved = order(&moved);
        assert_eq!(move_block(&resolve_order(&saved), "usage", "tasks"), Vec::<&str>::new());
        assert_eq!(
            move_block(&default, "environment", "openIn")[..2],
            ["openIn", "environment"]
        );
    }

    #[test]
    fn the_default_card_shows_every_default_item_in_default_order() {
        let visibility = resolve_visibility(&DetailsSettings::default());
        assert!(is_visible(&visibility, "environment"));
        assert!(!is_visible(&visibility, "tasks"));
        assert!(is_default_order(&resolve_order(&DetailsSettings::default())));
        assert_eq!(preferred_editor(&["zed".into(), "cursor".into()]), Some("cursor"));
        assert_eq!(preferred_editor(&[]), None);
        assert_eq!(editor_label("vscode"), "VS Code");
    }
}
