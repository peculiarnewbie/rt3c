//! The read-only keybinding list's pure parts. Upstream at `UPSTREAM`:
//! `apps/web/src/components/settings/KeybindingsSettings.logic.ts` and the chord formatting in
//! `apps/web/src/keybindings.ts` (`formatShortcutKeyParts` / `formatShortcutLabel`), with the
//! shortcut and `when` grammars from `packages/shared/src/keybindings.ts`.
//!
//! Ported: the shortcut parser and serializer, the `when` expression parser and serializer, the
//! command labels, the row ids and ordering, grouping and search filtering. Editing (recording a
//! chord, conflicts, default resets, source badges) is out of scope for the read-only page, so
//! `previewLabels`, `defaultKey`, `conflicts` and `isUnassigned` are not built here.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::OnceLock;

use crate::data::{Rule, default_rules};

/// `MAX_WHEN_EXPRESSION_DEPTH`.
const MAX_WHEN_DEPTH: usize = 64;

/// `KeybindingShortcut` after parsing: the key plus its modifier booleans.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shortcut {
    pub key: String,
    pub meta: bool,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub mod_key: bool,
}

/// `normalizeKeyToken`: the persisted spelling of the space and escape keys.
fn normalize_key_token(token: &str) -> String {
    match token {
        "space" => " ".to_owned(),
        "esc" => "escape".to_owned(),
        other => other.to_owned(),
    }
}

/// `parseKeybindingShortcut`: `mod+shift+k`, `ctrl+alt+[`, and the literal plus key `mod++`.
pub fn parse_shortcut(value: &str) -> Option<Shortcut> {
    let lowered = value.to_lowercase();
    let raw: Vec<&str> = lowered.split('+').map(str::trim).collect();
    let mut tokens = raw;
    let mut trailing_empty = 0;
    while tokens.last() == Some(&"") {
        trailing_empty += 1;
        tokens.pop();
    }
    if trailing_empty == 2 {
        tokens.push("+");
    } else if trailing_empty != 0 {
        return None;
    }
    if tokens.iter().any(|token| token.is_empty()) || tokens.is_empty() {
        return None;
    }

    let mut key: Option<String> = None;
    let mut shortcut = Shortcut::default();
    for token in tokens {
        match token {
            "cmd" | "meta" => shortcut.meta = true,
            "ctrl" | "control" => shortcut.ctrl = true,
            "shift" => shortcut.shift = true,
            "alt" | "option" => shortcut.alt = true,
            "mod" => shortcut.mod_key = true,
            other => {
                if key.is_some() || other.chars().any(char::is_whitespace) {
                    return None;
                }
                key = Some(normalize_key_token(other));
            }
        }
    }
    shortcut.key = key?;
    Some(shortcut)
}

/// `shortcutToKeybindingParts`: the persisted modifier order, then the key token.
pub fn shortcut_to_parts(shortcut: &Shortcut) -> Vec<String> {
    let mut parts = Vec::new();
    if shortcut.mod_key {
        parts.push("mod".to_owned());
    }
    if shortcut.meta {
        parts.push("meta".to_owned());
    }
    if shortcut.ctrl {
        parts.push("ctrl".to_owned());
    }
    if shortcut.alt {
        parts.push("alt".to_owned());
    }
    if shortcut.shift {
        parts.push("shift".to_owned());
    }
    let key = match shortcut.key.as_str() {
        " " => "space",
        "escape" => "esc",
        other => other,
    };
    parts.push(key.to_owned());
    parts
}

/// `shortcutToKeybindingInput`.
pub fn shortcut_to_input(shortcut: &Shortcut) -> String {
    shortcut_to_parts(shortcut).join("+")
}

/// One `KeybindingWhenNode`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WhenNode {
    Identifier(String),
    Not(Box<WhenNode>),
    And(Box<WhenNode>, Box<WhenNode>),
    Or(Box<WhenNode>, Box<WhenNode>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum WhenToken {
    Identifier(String),
    Not,
    And,
    Or,
    LParen,
    RParen,
}

/// `tokenizeWhenExpression`.
fn tokenize_when(expression: &str) -> Option<Vec<WhenToken>> {
    let bytes = expression.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let current = bytes[index] as char;
        if current.is_whitespace() {
            index += 1;
            continue;
        }
        if expression[index..].starts_with("&&") {
            tokens.push(WhenToken::And);
            index += 2;
            continue;
        }
        if expression[index..].starts_with("||") {
            tokens.push(WhenToken::Or);
            index += 2;
            continue;
        }
        match current {
            '!' => {
                tokens.push(WhenToken::Not);
                index += 1;
            }
            '(' => {
                tokens.push(WhenToken::LParen);
                index += 1;
            }
            ')' => {
                tokens.push(WhenToken::RParen);
                index += 1;
            }
            _ => {
                let rest = &expression[index..];
                let mut length = 0;
                for ch in rest.chars() {
                    let allowed = if length == 0 {
                        ch.is_ascii_alphabetic() || ch == '_'
                    } else {
                        ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '-')
                    };
                    if !allowed {
                        break;
                    }
                    length += ch.len_utf8();
                }
                if length == 0 {
                    return None;
                }
                tokens.push(WhenToken::Identifier(rest[..length].to_owned()));
                index += length;
            }
        }
    }
    Some(tokens)
}

/// `parseKeybindingWhenExpression`.
pub fn parse_when(expression: &str) -> Option<WhenNode> {
    let tokens = tokenize_when(expression)?;
    if tokens.is_empty() {
        return None;
    }
    let mut index = 0;

    fn parse_primary(tokens: &[WhenToken], index: &mut usize, depth: usize) -> Option<WhenNode> {
        if depth > MAX_WHEN_DEPTH {
            return None;
        }
        match tokens.get(*index)? {
            WhenToken::Identifier(name) => {
                *index += 1;
                Some(WhenNode::Identifier(name.clone()))
            }
            WhenToken::LParen => {
                *index += 1;
                let node = parse_or(tokens, index, depth + 1)?;
                if tokens.get(*index) != Some(&WhenToken::RParen) {
                    return None;
                }
                *index += 1;
                Some(node)
            }
            _ => None,
        }
    }

    fn parse_unary(tokens: &[WhenToken], index: &mut usize, depth: usize) -> Option<WhenNode> {
        let mut not_count = 0;
        while tokens.get(*index) == Some(&WhenToken::Not) {
            *index += 1;
            not_count += 1;
            if not_count > MAX_WHEN_DEPTH {
                return None;
            }
        }
        let mut node = parse_primary(tokens, index, depth)?;
        for _ in 0..not_count {
            node = WhenNode::Not(Box::new(node));
        }
        Some(node)
    }

    fn parse_and(tokens: &[WhenToken], index: &mut usize, depth: usize) -> Option<WhenNode> {
        let mut left = parse_unary(tokens, index, depth)?;
        while tokens.get(*index) == Some(&WhenToken::And) {
            *index += 1;
            let right = parse_unary(tokens, index, depth)?;
            left = WhenNode::And(Box::new(left), Box::new(right));
        }
        Some(left)
    }

    fn parse_or(tokens: &[WhenToken], index: &mut usize, depth: usize) -> Option<WhenNode> {
        let mut left = parse_and(tokens, index, depth)?;
        while tokens.get(*index) == Some(&WhenToken::Or) {
            *index += 1;
            let right = parse_and(tokens, index, depth)?;
            left = WhenNode::Or(Box::new(left), Box::new(right));
        }
        Some(left)
    }

    let node = parse_or(&tokens, &mut index, 0)?;
    (index == tokens.len()).then_some(node)
}

/// `whenAstToExpression`; `None` (no condition) prints as the empty string.
pub fn when_to_expression(node: Option<&WhenNode>) -> String {
    match node {
        None => String::new(),
        Some(WhenNode::Identifier(name)) => name.clone(),
        Some(WhenNode::Not(inner)) => format!("!{}", wrap_when(inner)),
        Some(WhenNode::And(left, right)) => {
            format!("{} && {}", wrap_when(left), wrap_when(right))
        }
        Some(WhenNode::Or(left, right)) => {
            format!("{} || {}", wrap_when(left), wrap_when(right))
        }
    }
}

/// `wrapWhenExpression`: only a nested and/or group needs parentheses.
fn wrap_when(node: &WhenNode) -> String {
    match node {
        WhenNode::Identifier(_) | WhenNode::Not(_) => when_to_expression(Some(node)),
        WhenNode::And(_, _) | WhenNode::Or(_, _) => {
            format!("({})", when_to_expression(Some(node)))
        }
    }
}

/// The source badge a row would show. The list only builds defaults today, but the filter also
/// searches the badge text, as upstream does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    Default,
    Custom,
    Project,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Default => "Default",
            Source::Custom => "Custom",
            Source::Project => "Project",
        }
    }
}

/// One row in the list (`KeybindingRow` without the fields this page does not show).
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub command: &'static str,
    pub key: String,
    /// The `when` expression; empty when the binding has no condition.
    pub when: String,
    pub source: Source,
    pub shortcut: Shortcut,
}

/// `defaultBindingForBinding`'s identity comparison: a binding is a default when some built-in
/// rule has the same command, chord and condition.
fn is_default(command: &str, key: &str, when: &str) -> bool {
    default_rules().iter().any(|rule| {
        rule.command == command
            && parse_shortcut(rule.key).is_some_and(|shortcut| shortcut_to_input(&shortcut) == key)
            && rule_when(rule).as_deref() == Some(when)
    })
}

/// `sourceForBinding`: script bindings belong to the project, then an exact built-in match makes
/// the row a default, anything else is custom.
fn source_for(command: &str, key: &str, when: &str) -> Source {
    if command.starts_with("script.") {
        return Source::Project;
    }
    if is_default(command, key, when) {
        Source::Default
    } else {
        Source::Custom
    }
}

/// A rule's condition, normalized the way `compileResolvedKeybindingRule` compiles it. `None`
/// means the expression does not parse, which drops the rule like upstream's compile step.
fn rule_when(rule: &Rule) -> Option<String> {
    if rule.when.is_empty() {
        Some(String::new())
    } else {
        parse_when(rule.when).map(|node| when_to_expression(Some(&node)))
    }
}

/// `keybindingRowId`.
fn row_id(command: &str, key: &str, when: &str) -> String {
    format!("{command}\u{0}{key}\u{0}{when}")
}

/// The usage commands keep a fixed rank instead of the alphabetical command order, so the Usage
/// rows stay together in the order the usage page defines them.
const USAGE_COMMAND_ORDER: [&str; 8] = [
    "usage.open",
    "usage.cost",
    "usage.tokens",
    "usage.limits",
    "usage.period.day",
    "usage.period.week",
    "usage.period.month",
    "usage.period.quarter",
];

fn usage_rank(command: &str) -> Option<usize> {
    USAGE_COMMAND_ORDER
        .iter()
        .position(|candidate| *candidate == command)
}

/// `compareCommands`: the caller passes `(command) => command` in `buildKeybindingRows`, so rows
/// sort by the raw command id (locale comparison of ASCII ids matches `str::cmp` here). A
/// usage-ranked command compares as `usage.open` against non-usage ones.
fn compare_commands(left: &str, right: &str) -> Ordering {
    match (usage_rank(left), usage_rank(right)) {
        (Some(left_rank), Some(right_rank)) => left_rank.cmp(&right_rank),
        _ => {
            let left = if usage_rank(left).is_some() {
                USAGE_COMMAND_ORDER[0]
            } else {
                left
            };
            let right = if usage_rank(right).is_some() {
                USAGE_COMMAND_ORDER[0]
            } else {
                right
            };
            left.cmp(right)
        }
    }
}

/// `buildKeybindingRows` without `defaultKey`, `previewLabels` and `conflicts` (editing data):
/// parse, normalize, dedupe by row id, mark the source, sort by command and chord.
pub fn build_rows(rules: &[Rule]) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut positions: HashMap<String, usize> = HashMap::new();
    for rule in rules {
        let Some(shortcut) = parse_shortcut(rule.key) else {
            continue;
        };
        let Some(when) = rule_when(rule) else {
            continue;
        };
        let key = shortcut_to_input(&shortcut);
        let id = row_id(rule.command, &key, &when);
        let source = source_for(rule.command, &key, &when);
        let row = Row {
            id: id.clone(),
            command: rule.command,
            key,
            when,
            source,
            shortcut,
        };
        match positions.get(&id) {
            // `Map.set` on an existing id replaces the value but keeps its first position.
            Some(&at) => rows[at] = row,
            None => {
                positions.insert(id, rows.len());
                rows.push(row);
            }
        }
    }
    rows.sort_by(|left, right| {
        compare_commands(left.command, right.command).then_with(|| left.key.cmp(&right.key))
    });
    rows
}

/// The full default catalog, built once. Filtering borrows rows from it.
pub fn catalog() -> &'static [Row] {
    static CATALOG: OnceLock<Vec<Row>> = OnceLock::new();
    CATALOG.get_or_init(|| build_rows(default_rules()))
}

/// Upstream `KEYBINDING_GROUPS` plus the fallback `Other` group, in display order.
struct GroupDef {
    id: &'static str,
    title: &'static str,
    prefixes: &'static [&'static str],
}

const GROUPS: &[GroupDef] = &[
    GroupDef {
        id: "navigation",
        title: "Navigation",
        prefixes: &[
            "navigation",
            "sidebar",
            "rightPanel",
            "commandPalette",
            "filePicker",
            "projectSearch",
            "editor",
        ],
    },
    GroupDef {
        id: "threads",
        title: "Threads",
        prefixes: &["thread", "chat", "pullRequest"],
    },
    GroupDef {
        id: "composer",
        title: "Composer",
        prefixes: &["composer", "modelPicker"],
    },
    GroupDef {
        id: "terminal",
        title: "Terminal",
        prefixes: &["terminal"],
    },
    GroupDef {
        id: "preview",
        title: "Preview & diff",
        prefixes: &["preview", "diff"],
    },
    GroupDef {
        id: "appearance",
        title: "Appearance",
        prefixes: &["theme", "appearance", "themeEditor"],
    },
    GroupDef {
        id: "scripts",
        title: "Project scripts",
        prefixes: &["script"],
    },
];

const OTHER_GROUP: GroupDef = GroupDef {
    id: "other",
    title: "Other",
    prefixes: &[],
};

/// `keybindingGroupFor`: the command's first dot segment picks the group.
fn group_for(command: &str) -> &'static GroupDef {
    let prefix = command.split('.').next().unwrap_or("");
    GROUPS
        .iter()
        .find(|group| group.prefixes.contains(&prefix))
        .unwrap_or(&OTHER_GROUP)
}

/// One group's rows, for the page's sections.
pub struct GroupRows<'a> {
    pub id: &'static str,
    pub title: &'static str,
    pub rows: Vec<&'a Row>,
}

/// `groupKeybindingRows`: rows keep their sorted order inside the fixed group order; empty groups
/// are omitted.
pub fn group_rows<'a>(rows: impl IntoIterator<Item = &'a Row>) -> Vec<GroupRows<'a>> {
    let mut buckets: HashMap<&'static str, Vec<&Row>> = HashMap::new();
    for row in rows {
        buckets
            .entry(group_for(row.command).id)
            .or_default()
            .push(row);
    }
    GROUPS
        .iter()
        .chain(std::iter::once(&OTHER_GROUP))
        .filter_map(|group| {
            buckets.remove(group.id).map(|rows| GroupRows {
                id: group.id,
                title: group.title,
                rows,
            })
        })
        .collect()
}

/// `filterKeybindingRows`: the query matches the command id, its label, the stored chord, the
/// platform chord, the condition and the source badge, case-insensitively.
pub fn filter_rows<'a>(rows: &'a [Row], query: &str) -> Vec<&'a Row> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return rows.iter().collect();
    }
    rows.iter()
        .filter(|row| {
            row.command.to_lowercase().contains(&query)
                || command_label(row.command).to_lowercase().contains(&query)
                || row.key.to_lowercase().contains(&query)
                || format_shortcut_label(&row.shortcut, false)
                    .to_lowercase()
                    .contains(&query)
                || row.when.to_lowercase().contains(&query)
                || row.source.label().to_lowercase().contains(&query)
        })
        .collect()
}

/// `formatShortcutKeyParts`' key label: `Space`, `Esc`, `Up`, `PageUp`, or a capitalised token.
fn key_label(key: &str) -> String {
    if key == " " {
        return "Space".to_owned();
    }
    if key.chars().count() == 1 {
        return key.to_uppercase();
    }
    match key {
        "escape" => "Esc".to_owned(),
        "arrowup" => "Up".to_owned(),
        "arrowdown" => "Down".to_owned(),
        "arrowleft" => "Left".to_owned(),
        "arrowright" => "Right".to_owned(),
        "pageup" => "PageUp".to_owned(),
        "pagedown" => "PageDown".to_owned(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        }
    }
}

/// `formatShortcutKeyParts`: `mod` resolves to Ctrl off the Mac (`Meta` is its own key).
pub fn format_shortcut_parts(shortcut: &Shortcut, mac: bool) -> Vec<String> {
    let mut parts = Vec::new();
    if shortcut.ctrl || (shortcut.mod_key && !mac) {
        parts.push((if mac { "\u{2303}" } else { "Ctrl" }).to_owned());
    }
    if shortcut.alt {
        parts.push((if mac { "\u{2325}" } else { "Alt" }).to_owned());
    }
    if shortcut.shift {
        parts.push((if mac { "\u{21e7}" } else { "Shift" }).to_owned());
    }
    if shortcut.meta || (shortcut.mod_key && mac) {
        parts.push((if mac { "\u{2318}" } else { "Meta" }).to_owned());
    }
    parts.push(key_label(&shortcut.key));
    parts
}

/// `formatShortcutLabel`: `Ctrl+Shift+K`, or a run-together `⌘⇧K` on the Mac.
pub fn format_shortcut_label(shortcut: &Shortcut, mac: bool) -> String {
    let parts = format_shortcut_parts(shortcut, mac);
    if mac { parts.concat() } else { parts.join("+") }
}

/// `titleCaseCommandSegment`.
fn title_case_segment(segment: &str) -> String {
    let mut spaced = String::new();
    let mut previous: Option<char> = None;
    for ch in segment.chars() {
        if ch.is_ascii_uppercase()
            && previous.is_some_and(|p| p.is_ascii_lowercase() || p.is_ascii_digit())
        {
            spaced.push(' ');
        }
        spaced.push(ch);
        previous = Some(ch);
    }
    let mut words = Vec::new();
    for part in spaced.split(['-', '_', ' ']) {
        if part.is_empty() {
            continue;
        }
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            words.push(first.to_uppercase().collect::<String>() + chars.as_str());
        }
    }
    words.join(" ")
}

/// `commandLabel`: the explicit labels, then the generated jump and script labels, then the
/// title-cased command id.
pub fn command_label(command: &str) -> String {
    let label = match command {
        "workspace.focusNext" => Some("Focus Next Workspace Area"),
        "workspace.focusPrevious" => Some("Focus Previous Workspace Area"),
        "composer.sendAlternate" => Some("Composer: Opposite Queue or Steer Action"),
        "composer.sendBackground" => Some("Composer: Start in Background"),
        "composer.sendAndNewThread" => Some("Composer: Send and Start New Thread"),
        "composer.dictation" => Some("Composer: Start or Finish Dictation"),
        "thread.steerQueuedMessage" => Some("Queue: Send First Queued Message"),
        "thread.editQueuedMessage" => Some("Queue: Edit Last Queued Message"),
        "thread.copyReference" => Some("Pull Request: Copy Link or Thread"),
        "sidebar.toggle" => Some("Sidebar: Toggle"),
        "navigation.back" => Some("Navigation: Back"),
        "navigation.forward" => Some("Navigation: Forward"),
        "terminal.toggle" => Some("Terminal: Toggle"),
        "terminal.split" => Some("Terminal: Split"),
        "terminal.splitVertical" => Some("Terminal: Split Vertical"),
        "terminal.new" => Some("Terminal: New"),
        "terminal.close" => Some("Terminal: Close"),
        "terminal.previous" => Some("Terminal: Previous"),
        "terminal.next" => Some("Terminal: Next"),
        "rightPanel.toggle" => Some("Right Panel: Toggle"),
        "rightPanel.new" => Some("Right Panel: New"),
        "threadPanel.toggle" => Some("Thread Panel: Toggle"),
        "rightPanel.toggleMaximized" => Some("Right Panel: Toggle Maximized"),
        "rightPanel.close" => Some("Right Panel: Close"),
        "pullRequest.copyNumber" => Some("Pull Request: Copy Number"),
        "diff.toggle" => Some("Diff: Toggle"),
        "preview.toggle" => Some("Preview: Toggle"),
        "preview.refresh" => Some("Preview: Refresh"),
        "preview.zoomIn" => Some("Preview: Zoom In"),
        "preview.zoomOut" => Some("Preview: Zoom Out"),
        "preview.resetZoom" => Some("Preview: Reset Zoom"),
        "commandPalette.toggle" => Some("Command Palette: Toggle"),
        "filePicker.toggle" => Some("File Picker: Toggle"),
        "projectSearch.toggle" => Some("Project Search: Toggle"),
        "usage.open" => Some("Usage: Toggle"),
        "theme.select" => Some("Theme: Select"),
        "appearance.cycle" => Some("Appearance: Cycle"),
        "themeEditor.toggle" => Some("Theme Editor: Toggle"),
        "composer.stash" => Some("Composer: Stash"),
        "composer.host" => Some("Composer: Host"),
        "composer.cycleHost" => Some("Composer: Cycle Host"),
        "composer.effort" => Some("Composer: Effort"),
        "composer.increaseEffort" => Some("Composer: Increase Effort"),
        "composer.decreaseEffort" => Some("Composer: Decrease Effort"),
        "composer.mode" => Some("Composer: Mode"),
        "composer.workspace" => Some("Composer: Workspace"),
        "composer.previousWorktree" => Some("Composer: Previous Worktree"),
        "composer.branch" => Some("Composer: Branch"),
        "chat.new" => Some("Chat: New"),
        "chat.newLocal" => Some("Chat: New Local"),
        "chat.newWithoutProject" => Some("Chat: New Without Project"),
        "chat.find" => Some("Chat: Find"),
        "editor.openFavorite" => Some("Editor: Open Favorite"),
        "modelPicker.toggle" => Some("Model Picker: Toggle"),
        "modelPicker.previousProvider" => Some("Model Picker: Previous Provider"),
        "modelPicker.nextProvider" => Some("Model Picker: Next Provider"),
        "thread.stop" => Some("Thread: Stop"),
        "thread.previous" => Some("Thread: Previous"),
        "thread.next" => Some("Thread: Next"),
        "thread.settle" => Some("Thread: Settle"),
        "thread.pin" => Some("Thread: Pin"),
        "thread.regenerateTitle" => Some("Thread: Regenerate Title"),
        "thread.undo" => Some("Thread: Undo"),
        // `USAGE_COMMAND_LABELS`.
        "usage.cost" => Some("Usage: Cost"),
        "usage.tokens" => Some("Usage: Tokens"),
        "usage.limits" => Some("Usage: Limits"),
        "usage.period.day" => Some("Usage: Period: Past 24h"),
        "usage.period.week" => Some("Usage: Period: 7 days"),
        "usage.period.month" => Some("Usage: Period: 30 days"),
        "usage.period.quarter" => Some("Usage: Period: 90 days"),
        // `LATE_COMMAND_LABELS`.
        "view.reopenClosed" => Some("Reopen Closed Tab"),
        "preview.focusUrl" => Some("Preview: Focus URL"),
        "preview.find" => Some("Preview: Find on Page"),
        _ => None,
    };
    if let Some(label) = label {
        return label.to_owned();
    }
    if let Some(n) = command.strip_prefix("thread.jump.") {
        return format!("Thread: Jump: {n}");
    }
    if let Some(n) = command.strip_prefix("modelPicker.jump.") {
        return format!("Model Picker: Jump: {n}");
    }
    if let Some(name) = command
        .strip_prefix("script.")
        .and_then(|rest| rest.strip_suffix(".run"))
    {
        return format!("Run Script: {}", title_case_segment(name));
    }
    command
        .split('.')
        .map(title_case_segment)
        .collect::<Vec<_>>()
        .join(": ")
}

#[cfg(test)]
mod tests;
