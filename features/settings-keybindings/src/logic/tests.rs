//! The `KeybindingsSettings.logic.test.ts` cases the read-only list can use. Upstream at
//! `UPSTREAM`: `apps/web/src/components/settings/KeybindingsSettings.logic.test.ts`; tests for
//! recording chords, conflicts, preview labels and default resets cover editing this page does
//! not build.

use super::*;

fn rule(command: &'static str, key: &'static str, when: &'static str) -> Rule {
    Rule { command, key, when }
}

fn commands(rows: &[&Row]) -> Vec<&'static str> {
    rows.iter().map(|row| row.command).collect()
}

#[test]
fn the_default_catalog_has_upstreams_rows_in_upstreams_groups() {
    let rows = catalog();
    assert_eq!(rows.len(), 93, "every DEFAULT_KEYBINDINGS rule is one row");
    let groups = group_rows(rows);
    let ids: Vec<&str> = groups.iter().map(|group| group.id).collect();
    assert_eq!(
        ids,
        [
            "navigation",
            "threads",
            "composer",
            "terminal",
            "preview",
            "appearance",
            "other",
        ],
        "the empty Project scripts group is omitted"
    );
    let counts: Vec<usize> = groups.iter().map(|group| group.rows.len()).collect();
    assert_eq!(counts, [11, 23, 24, 9, 9, 3, 14]);
}

#[test]
fn the_default_rows_show_ctrl_for_mod() {
    let rows = catalog();
    let palette = rows
        .iter()
        .find(|row| row.command == "commandPalette.toggle")
        .expect("palette row");
    assert_eq!(palette.key, "mod+k");
    assert_eq!(format_shortcut_label(&palette.shortcut, false), "Ctrl+K");
    let z = rows
        .iter()
        .find(|row| row.command == "thread.undo")
        .expect("undo row");
    assert_eq!(format_shortcut_label(&z.shortcut, false), "Ctrl+Z");
    // The Mac-only alternate shows its own Meta chord off the Mac.
    let terminal_next = rows
        .iter()
        .find(|row| row.command == "terminal.next" && row.key == "meta+shift+]")
        .expect("mac terminal next row");
    assert_eq!(
        format_shortcut_label(&terminal_next.shortcut, false),
        "Shift+Meta+]"
    );
}

#[test]
fn finds_a_shortcut_by_the_label_its_row_shows() {
    let rows = build_rows(&[
        rule("commandPalette.toggle", "mod+k", ""),
        rule("chat.new", "mod+shift+o", ""),
    ]);
    assert_eq!(
        commands(&filter_rows(&rows, "Ctrl+K")),
        ["commandPalette.toggle"]
    );
    assert_eq!(commands(&filter_rows(&rows, "ctrl+shift+o")), ["chat.new"]);
}

#[test]
fn finds_a_shortcut_by_its_source_badge() {
    let rows = build_rows(&[
        rule("chat.new", "mod+alt+n", ""),
        rule("script.build.run", "mod+alt+b", ""),
    ]);
    assert_eq!(commands(&filter_rows(&rows, "Custom")), ["chat.new"]);
    assert_eq!(
        commands(&filter_rows(&rows, "project")),
        ["script.build.run"]
    );
}

#[test]
fn sorts_rows_by_raw_command_id_and_usage_rank() {
    let rows = build_rows(&[
        rule("thread.copyReference", "mod+shift+c", "!terminalFocus"),
        rule("pullRequest.copyNumber", "mod+shift+k", "!terminalFocus"),
    ]);
    assert_eq!(
        rows.iter().map(|row| row.command).collect::<Vec<_>>(),
        ["pullRequest.copyNumber", "thread.copyReference"]
    );

    let usage = build_rows(&[
        rule("view.reopenClosed", "mod+shift+t", ""),
        rule("usage.period.week", "mod+shift+2", "usagePageOpen"),
        rule("usage.cost", "c", "usagePageOpen"),
    ]);
    assert_eq!(
        usage.iter().map(|row| row.command).collect::<Vec<_>>(),
        ["usage.cost", "usage.period.week", "view.reopenClosed"]
    );
}

#[test]
fn lists_back_and_forward_under_navigation() {
    let rows = build_rows(&[
        rule("navigation.back", "mod+[", ""),
        rule("navigation.forward", "mod+]", ""),
    ]);
    let groups = group_rows(&rows);
    let ids: Vec<&str> = groups.iter().map(|group| group.id).collect();
    assert_eq!(ids, ["navigation"]);
}

#[test]
fn keeps_sibling_row_identities_when_a_saved_binding_moves_to_the_end() {
    let bindings = [
        rule("chat.new", "mod+n", ""),
        rule("terminal.toggle", "mod+j", ""),
        rule("terminal.toggle", "mod+k", "terminalFocus"),
    ];
    let before = build_rows(&bindings);
    let after = build_rows(&[
        bindings[1],
        bindings[2],
        rule("chat.new", "mod+shift+n", ""),
    ]);
    let ids = |rows: &[Row]| -> Vec<String> {
        rows.iter()
            .filter(|row| row.command == "terminal.toggle")
            .map(|row| row.id.clone())
            .collect()
    };
    assert_eq!(ids(&after), ids(&before));
    let chat_id = |rows: &[Row]| {
        rows.iter()
            .find(|row| row.command == "chat.new")
            .map(|row| row.id.clone())
    };
    assert_ne!(chat_id(&after), chat_id(&before));
}

#[test]
fn shares_a_stable_row_for_resolved_duplicates_but_separates_commands_shortcuts_and_conditions() {
    let bindings = [
        rule("terminal.toggle", "mod+esc", "terminalFocus"),
        rule("terminal.toggle", "mod+escape", "(terminalFocus)"),
        rule("terminal.toggle", "mod+esc", "!terminalFocus"),
        rule("terminal.toggle", "mod+j", "terminalFocus"),
        rule("chat.new", "mod+esc", "terminalFocus"),
    ];
    let rows = build_rows(&bindings);
    let shown: Vec<(&str, &str, &str)> = rows
        .iter()
        .map(|row| (row.command, row.key.as_str(), row.when.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            ("chat.new", "mod+esc", "terminalFocus"),
            ("terminal.toggle", "mod+esc", "terminalFocus"),
            ("terminal.toggle", "mod+esc", "!terminalFocus"),
            ("terminal.toggle", "mod+j", "terminalFocus"),
        ]
    );
    assert_eq!(
        rows.iter()
            .map(|row| row.id.clone())
            .collect::<std::collections::HashSet<_>>()
            .len(),
        4
    );
    assert_eq!(
        build_rows(&bindings[1..])
            .iter()
            .map(|row| row.id.clone())
            .collect::<Vec<_>>(),
        rows.iter().map(|row| row.id.clone()).collect::<Vec<_>>()
    );
}

#[test]
fn keeps_a_literal_plus_key_as_its_own_part() {
    assert_eq!(
        shortcut_to_parts(&parse_shortcut("mod++").expect("plus")),
        ["mod", "+"]
    );
    assert_eq!(
        shortcut_to_parts(&parse_shortcut("mod+shift++").expect("shift plus")),
        ["mod", "shift", "+"]
    );
    let plus = parse_shortcut("mod++").expect("plus");
    assert_eq!(format_shortcut_label(&plus, false), "Ctrl++");
}

#[test]
fn serializes_shortcuts_and_when_expressions() {
    let space = Shortcut {
        key: " ".to_owned(),
        mod_key: true,
        alt: true,
        ..Shortcut::default()
    };
    assert_eq!(shortcut_to_input(&space), "mod+alt+space");

    let when = WhenNode::And(
        Box::new(WhenNode::Identifier("editorFocus".to_owned())),
        Box::new(WhenNode::Not(Box::new(WhenNode::Identifier(
            "terminalFocus".to_owned(),
        )))),
    );
    assert_eq!(
        when_to_expression(Some(&when)),
        "editorFocus && !terminalFocus"
    );

    let parsed =
        parse_when("editorFocus && (!terminalFocus || modelPickerOpen)").expect("valid expression");
    assert_eq!(
        when_to_expression(Some(&parsed)),
        "editorFocus && (!terminalFocus || modelPickerOpen)"
    );
    let grouped = parse_when("!(terminalFocus || modelPickerOpen)").expect("negated group");
    assert_eq!(
        when_to_expression(Some(&grouped)),
        "!(terminalFocus || modelPickerOpen)"
    );
    assert_eq!(parse_when("editorFocus &&"), None);
}

#[test]
fn labels_built_in_jump_script_and_usage_commands() {
    assert_eq!(command_label("sidebar.toggle"), "Sidebar: Toggle");
    assert_eq!(command_label("thread.jump.3"), "Thread: Jump: 3");
    assert_eq!(
        command_label("modelPicker.jump.12"),
        "Model Picker: Jump: 12"
    );
    assert_eq!(command_label("script.build.run"), "Run Script: Build");
    assert_eq!(
        command_label("script.my-script.run"),
        "Run Script: My Script"
    );
    assert_eq!(command_label("usage.period.week"), "Usage: Period: 7 days");
    assert_eq!(command_label("view.reopenClosed"), "Reopen Closed Tab");
    assert_eq!(command_label("preview.focusUrl"), "Preview: Focus URL");
    assert_eq!(command_label("preview.find"), "Preview: Find on Page");
    // Every static command has a generated label when it has no explicit one.
    for command in crate::data::STATIC_COMMANDS {
        assert!(!command_label(command).is_empty(), "{command} has a label");
    }
}

#[test]
fn formatting_has_the_upstream_key_names() {
    let labels = |key: &str| {
        let shortcut = parse_shortcut(key).expect("parses");
        format_shortcut_label(&shortcut, false)
    };
    assert_eq!(labels("mod+alt+space"), "Ctrl+Alt+Space");
    assert_eq!(labels("alt+arrowup"), "Alt+Up");
    assert_eq!(labels("mod+shift+pageup"), "Ctrl+Shift+PageUp");
    assert_eq!(labels("mod+escape"), "Ctrl+Esc");
    assert_eq!(labels("f6"), "F6");
    assert_eq!(labels("shift+f6"), "Shift+F6");
}

#[test]
fn mac_uses_symbols_and_no_plus_separators() {
    let shortcut = parse_shortcut("mod+shift+k").expect("parses");
    assert_eq!(
        format_shortcut_parts(&shortcut, true),
        ["\u{21e7}", "\u{2318}", "K"]
    );
    assert_eq!(format_shortcut_label(&shortcut, true), "\u{21e7}\u{2318}K");
}
