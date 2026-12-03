//! The bindings a new user has. Upstream at `UPSTREAM`:
//! `packages/shared/src/keybindings.ts` (`DEFAULT_KEYBINDINGS`, expanded with
//! `THREAD_JUMP_KEYBINDING_COMMANDS` and `MODEL_PICKER_JUMP_KEYBINDING_COMMANDS` from
//! `packages/contracts/src/keybindings.ts`).
//!
//! rt3c has no settings store or `keybindings.json` yet, so these are the only bindings the
//! page lists: every one is a `Default` source row with no edited or unassigned rules.

use std::sync::OnceLock;

/// One `KeybindingRule`. `when` is empty when the rule has no condition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub command: &'static str,
    pub key: &'static str,
    pub when: &'static str,
}

macro_rules! rule {
    ($key:literal, $command:literal) => {
        Rule {
            command: $command,
            key: $key,
            when: "",
        }
    };
    ($key:literal, $command:literal, $when:literal) => {
        Rule {
            command: $command,
            key: $key,
            when: $when,
        }
    };
}

/// `DEFAULT_KEYBINDINGS` before the generated jump commands, in upstream's order.
const BASE: &[Rule] = &[
    rule!("mod+b", "sidebar.toggle"),
    rule!("f6", "workspace.focusNext"),
    rule!("shift+f6", "workspace.focusPrevious"),
    // Some browsers keep plain F6 for their own toolbars; mod+F6 reaches the page in all of them.
    rule!("mod+f6", "workspace.focusNext"),
    rule!("mod+shift+f6", "workspace.focusPrevious"),
    rule!("mod+[", "navigation.back", "!terminalFocus"),
    rule!("mod+]", "navigation.forward", "!terminalFocus"),
    rule!("mod+j", "terminal.toggle"),
    rule!("mod+alt+b", "rightPanel.toggle"),
    rule!("mod+alt+e", "rightPanel.toggleMaximized"),
    rule!("mod+shift+b", "threadPanel.toggle", "!terminalFocus"),
    rule!(
        "mod+t",
        "rightPanel.new",
        "rightPanelOpen && !terminalFocus"
    ),
    rule!("mod+d", "terminal.split", "terminalFocus"),
    rule!("mod+shift+d", "terminal.splitVertical", "terminalFocus"),
    rule!("mod+shift+d", "composer.dictation", "!terminalFocus"),
    rule!("mod+n", "terminal.new", "terminalFocus"),
    rule!("mod+w", "terminal.close", "terminalFocus"),
    rule!("ctrl+alt+[", "terminal.previous", "terminalFocus && !isMac"),
    rule!("ctrl+alt+]", "terminal.next", "terminalFocus && !isMac"),
    rule!("mod+w", "rightPanel.close", "!terminalFocus"),
    rule!("mod+shift+t", "view.reopenClosed"),
    rule!("mod+d", "diff.toggle", "!terminalFocus"),
    rule!("mod+shift+j", "preview.toggle"),
    rule!("mod+r", "preview.refresh", "previewFocus"),
    rule!("mod+l", "preview.focusUrl", "previewFocus"),
    rule!("mod+=", "preview.zoomIn", "previewFocus"),
    rule!("mod++", "preview.zoomIn", "previewFocus"),
    rule!("mod+-", "preview.zoomOut", "previewFocus"),
    rule!("mod+0", "preview.resetZoom", "previewFocus"),
    rule!("mod+f", "preview.find", "previewFocus"),
    rule!("mod+k", "commandPalette.toggle", "!terminalFocus"),
    rule!("mod+p", "filePicker.toggle", "!terminalFocus"),
    rule!("mod+shift+f", "projectSearch.toggle", "!terminalFocus"),
    rule!("mod+u", "usage.open", "!terminalFocus"),
    rule!("mod+alt+a", "theme.select", "!terminalFocus"),
    rule!("mod+alt+shift+a", "appearance.cycle", "!terminalFocus"),
    rule!("mod+alt+shift+t", "themeEditor.toggle"),
    rule!("mod+s", "composer.stash", "!terminalFocus"),
    rule!(
        "mod+shift+enter",
        "thread.steerQueuedMessage",
        "!terminalFocus"
    ),
    rule!("alt+arrowup", "thread.editQueuedMessage", "composerFocus"),
    rule!(
        "mod+enter",
        "composer.sendAlternate",
        "composerFocus && turnRunning"
    ),
    rule!(
        "mod+enter",
        "composer.sendBackground",
        "composerFocus && draftThreadRoute"
    ),
    rule!(
        "mod+alt+enter",
        "composer.sendBackground",
        "composerFocus && draftThreadRoute"
    ),
    rule!(
        "mod+alt+enter",
        "composer.sendAndNewThread",
        "composerFocus && !draftThreadRoute"
    ),
    rule!("mod+n", "chat.new", "!terminalFocus"),
    rule!("mod+shift+o", "chat.new", "!terminalFocus"),
    rule!("mod+shift+n", "chat.newLocal", "!terminalFocus"),
    rule!("mod+alt+n", "chat.newWithoutProject", "!terminalFocus"),
    rule!("mod+f", "chat.find", "!terminalFocus && !previewFocus"),
    rule!("mod+shift+m", "modelPicker.toggle", "!terminalFocus"),
    rule!("mod+shift+h", "composer.host", "!terminalFocus"),
    rule!("mod+shift+e", "composer.effort", "!terminalFocus"),
    rule!("mod+shift+a", "composer.mode", "!terminalFocus"),
    rule!("mod+shift+x", "composer.workspace", "!terminalFocus"),
    rule!("mod+shift+g", "composer.branch", "!terminalFocus"),
    rule!("mod+shift+l", "composer.previousWorktree", "!terminalFocus"),
    rule!("mod+shift+k", "pullRequest.copyNumber", "!terminalFocus"),
    rule!(
        "mod+shift+arrowup",
        "modelPicker.previousProvider",
        "modelPickerOpen"
    ),
    rule!(
        "mod+shift+arrowdown",
        "modelPicker.nextProvider",
        "modelPickerOpen"
    ),
    rule!("mod+o", "editor.openFavorite"),
    rule!("mod+shift+[", "thread.previous"),
    rule!("mod+shift+]", "thread.next"),
    rule!("cmd+shift+[", "terminal.previous", "terminalFocus && isMac"),
    rule!("cmd+shift+]", "terminal.next", "terminalFocus && isMac"),
    rule!("mod+shift+c", "thread.copyReference", "!terminalFocus"),
    rule!("mod+shift+s", "thread.settle", "!terminalFocus"),
    rule!("mod+shift+p", "thread.pin", "!terminalFocus"),
    rule!("mod+z", "thread.undo", "!terminalFocus && !editableFocus"),
];

/// `THREAD_JUMP_KEYBINDING_COMMANDS`, in index order.
const THREAD_JUMPS: [&str; 9] = [
    "thread.jump.1",
    "thread.jump.2",
    "thread.jump.3",
    "thread.jump.4",
    "thread.jump.5",
    "thread.jump.6",
    "thread.jump.7",
    "thread.jump.8",
    "thread.jump.9",
];

/// `MODEL_PICKER_JUMP_KEYBINDING_COMMANDS`, in index order.
const MODEL_PICKER_JUMPS: [&str; 9] = [
    "modelPicker.jump.1",
    "modelPicker.jump.2",
    "modelPicker.jump.3",
    "modelPicker.jump.4",
    "modelPicker.jump.5",
    "modelPicker.jump.6",
    "modelPicker.jump.7",
    "modelPicker.jump.8",
    "modelPicker.jump.9",
];

/// The `mod+1` … `mod+9` keys the generated jump bindings use.
const JUMP_KEYS: [&str; 9] = [
    "mod+1", "mod+2", "mod+3", "mod+4", "mod+5", "mod+6", "mod+7", "mod+8", "mod+9",
];

/// `DEFAULT_KEYBINDINGS` after `compileResolvedKeybindingsConfig`: every rule, with the jump
/// commands expanded where upstream spreads them.
pub fn default_rules() -> &'static [Rule] {
    static RULES: OnceLock<Vec<Rule>> = OnceLock::new();
    RULES.get_or_init(|| {
        let mut rules = BASE.to_vec();
        for (index, command) in THREAD_JUMPS.into_iter().enumerate() {
            rules.push(Rule {
                command,
                key: JUMP_KEYS[index],
                when: "!modelPickerOpen && isDesktop",
            });
        }
        for (index, command) in MODEL_PICKER_JUMPS.into_iter().enumerate() {
            rules.push(Rule {
                command,
                key: JUMP_KEYS[index],
                when: "modelPickerOpen && isDesktop",
            });
        }
        rules.extend([
            rule!("c", "usage.cost", "usagePageOpen"),
            rule!("t", "usage.tokens", "usagePageOpen"),
            rule!("l", "usage.limits", "usagePageOpen"),
            rule!("mod+shift+1", "usage.period.day", "usagePageOpen"),
            rule!("mod+shift+2", "usage.period.week", "usagePageOpen"),
            rule!("mod+shift+3", "usage.period.month", "usagePageOpen"),
            rule!("mod+shift+4", "usage.period.quarter", "usagePageOpen"),
        ]);
        rules
    })
}

/// `STATIC_KEYBINDING_COMMANDS`: every command the Add-keybinding picker can name. The list is
/// data only; the picker itself is out of scope for this card.
#[cfg(test)]
pub const STATIC_COMMANDS: &[&str] = &[
    "workspace.focusNext",
    "workspace.focusPrevious",
    "sidebar.toggle",
    "navigation.back",
    "navigation.forward",
    "terminal.toggle",
    "terminal.split",
    "terminal.splitVertical",
    "terminal.new",
    "terminal.close",
    "terminal.previous",
    "terminal.next",
    "rightPanel.toggle",
    "rightPanel.new",
    "threadPanel.toggle",
    "rightPanel.toggleMaximized",
    "rightPanel.close",
    "view.reopenClosed",
    "pullRequest.copyNumber",
    "diff.toggle",
    "preview.toggle",
    "preview.refresh",
    "preview.focusUrl",
    "preview.zoomIn",
    "preview.zoomOut",
    "preview.resetZoom",
    "preview.find",
    "commandPalette.toggle",
    "filePicker.toggle",
    "projectSearch.toggle",
    "usage.open",
    "theme.select",
    "appearance.cycle",
    "themeEditor.toggle",
    "composer.stash",
    "composer.sendAlternate",
    "composer.sendBackground",
    "composer.sendAndNewThread",
    "composer.dictation",
    "composer.host",
    "composer.cycleHost",
    "composer.effort",
    "composer.increaseEffort",
    "composer.decreaseEffort",
    "composer.mode",
    "composer.workspace",
    "composer.previousWorktree",
    "composer.branch",
    "chat.new",
    "chat.newLocal",
    "chat.newWithoutProject",
    "chat.find",
    "editor.openFavorite",
    "usage.cost",
    "usage.tokens",
    "usage.limits",
    "usage.period.day",
    "usage.period.week",
    "usage.period.month",
    "usage.period.quarter",
    "modelPicker.toggle",
    "modelPicker.previousProvider",
    "modelPicker.nextProvider",
    "modelPicker.jump.1",
    "modelPicker.jump.2",
    "modelPicker.jump.3",
    "modelPicker.jump.4",
    "modelPicker.jump.5",
    "modelPicker.jump.6",
    "modelPicker.jump.7",
    "modelPicker.jump.8",
    "modelPicker.jump.9",
    "thread.stop",
    "thread.steerQueuedMessage",
    "thread.editQueuedMessage",
    "thread.previous",
    "thread.next",
    "thread.copyReference",
    "thread.settle",
    "thread.pin",
    "thread.regenerateTitle",
    "thread.undo",
    "thread.jump.1",
    "thread.jump.2",
    "thread.jump.3",
    "thread.jump.4",
    "thread.jump.5",
    "thread.jump.6",
    "thread.jump.7",
    "thread.jump.8",
    "thread.jump.9",
];
