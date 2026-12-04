//! Cases ported from upstream's `apps/server/src/keybindings.test.ts` (parsing, compiling),
//! `apps/web/src/keybindings.test.ts` (resolution, `when` clauses, precedence) and
//! `packages/shared/src/keybindingMatching.test.ts` (modifiers) at `UPSTREAM`.

use super::*;
use rune::{Key, KeyEvent, KeyPlatform, Mods};

fn shortcut(key: &str, mod_key: bool, shift: bool) -> Shortcut {
    Shortcut {
        key: key.into(),
        mod_key,
        shift,
        ..Shortcut::default()
    }
}

/// A press of `key` with `mods`: a letter, digit or punctuation with the primary modifier
/// arrives as `Key::Command`, as Rune reports it.
fn press(key: char, mods: Mods) -> KeyEvent {
    let key = if mods.cmd || mods.ctrl {
        Key::Command(key)
    } else {
        Key::Text(key.to_string())
    };
    KeyEvent { key, mods }
}

fn primary() -> Mods {
    Mods {
        cmd: true,
        ..Mods::default()
    }
}

fn resolve_on(
    rules: &[Rule],
    ev: &KeyEvent,
    platform: KeyPlatform,
    cx: &Context,
) -> Option<String> {
    resolve(rules, cx, |chord| chord.matches_on(ev, platform)).map(str::to_owned)
}

#[test]
fn parses_shortcuts_including_plus_key() {
    assert_eq!(parse_shortcut("mod+j"), Some(shortcut("j", true, false)));
    assert_eq!(parse_shortcut("mod++"), Some(shortcut("+", true, false)));
    assert_eq!(parse_shortcut(" mod + shift + k "), Some(shortcut("k", true, true)));
    assert_eq!(parse_shortcut("mod+space").map(|s| s.key), Some(" ".into()));
}

#[test]
fn compiles_valid_rule_with_parsed_when_ast() {
    let rule = compile_rule("mod+d", "terminal.split", Some("terminalOpen && !terminalFocus"))
        .expect("compiles");
    assert_eq!(rule.command, "terminal.split");
    assert_eq!(parse_shortcut("mod+d"), Some(shortcut("d", true, false)));
    assert_eq!(
        rule.when,
        Some(When::And(
            Box::new(When::Id("terminalOpen".into())),
            Box::new(When::Not(Box::new(When::Id("terminalFocus".into())))),
        ))
    );
}

#[test]
fn rejects_invalid_rules() {
    assert!(compile_rule("mod+shift+d+o", "terminal.new", None).is_none());
    assert!(compile_rule("mod+d", "terminal.split", Some("terminalFocus && (")).is_none());
    let deep = format!("{}terminalFocus", "!".repeat(300));
    assert!(compile_rule("mod+d", "terminal.split", Some(&deep)).is_none());
}

#[test]
fn every_default_compiles() {
    assert_eq!(defaults().len(), DEFAULT_KEYBINDINGS.len());
}

#[test]
fn treats_unknown_when_identifiers_as_unset() {
    for (when, expected) in [("constructor", None), ("!constructor", Some("terminal.toggle"))] {
        let rules = compile(&[("mod+j", "terminal.toggle", Some(when))]);
        let ev = press('j', primary());
        assert_eq!(
            resolve_on(&rules, &ev, KeyPlatform::Linux, &Context::default()).as_deref(),
            expected,
            "{when}"
        );
    }
}

#[test]
fn maps_mod_to_meta_on_mac_and_ctrl_elsewhere() {
    let rules = compile(&[("mod+k", "commandPalette.toggle", None)]);
    let cx = Context::default();
    let ctrl = Mods {
        ctrl: true,
        ..Mods::default()
    };
    let meta = Mods {
        logo: true,
        ..Mods::default()
    };
    // ⌘K on a Mac, Ctrl+K on Linux; the other modifier does not stand in for it.
    let mac = KeyEvent {
        key: Key::Command('k'),
        mods: meta,
    };
    let linux = KeyEvent {
        key: Key::Command('k'),
        mods: ctrl,
    };
    assert!(resolve_on(&rules, &primary_ev('k'), KeyPlatform::Mac, &cx).is_some());
    assert!(resolve_on(&rules, &linux, KeyPlatform::Linux, &cx).is_some());
    assert!(resolve_on(&rules, &mac, KeyPlatform::Linux, &cx).is_none());
}

fn primary_ev(key: char) -> KeyEvent {
    press(key, primary())
}

#[test]
fn rejects_an_extra_modifier() {
    let rules = compile(&[("mod+k", "commandPalette.toggle", None)]);
    let ev = press(
        'k',
        Mods {
            cmd: true,
            shift: true,
            ..Mods::default()
        },
    );
    assert!(resolve_on(&rules, &ev, KeyPlatform::Linux, &Context::default()).is_none());
}

#[test]
fn a_later_focused_rule_overrides_a_global_rule() {
    let rules = compile(&[
        ("mod+n", "chat.new", None),
        ("mod+n", "terminal.new", Some("terminalFocus")),
    ]);
    let ev = primary_ev('n');
    let focused = Context {
        terminal_focus: true,
        ..Context::default()
    };
    assert_eq!(
        resolve_on(&rules, &ev, KeyPlatform::Mac, &focused).as_deref(),
        Some("terminal.new")
    );
    assert_eq!(
        resolve_on(&rules, &ev, KeyPlatform::Mac, &Context::default()).as_deref(),
        Some("chat.new")
    );
}

#[test]
fn a_later_global_rule_wins_when_both_match() {
    let rules = compile(&[
        ("mod+n", "terminal.new", Some("terminalFocus")),
        ("mod+n", "chat.new", None),
    ]);
    let focused = Context {
        terminal_focus: true,
        ..Context::default()
    };
    assert_eq!(
        resolve_on(&rules, &primary_ev('n'), KeyPlatform::Linux, &focused).as_deref(),
        Some("chat.new")
    );
}

#[test]
fn split_and_new_terminal_shortcuts_follow_when_expressions() {
    let rules = compile(&[
        ("mod+\\", "terminal.split", Some("terminalOpen && !terminalFocus")),
        ("mod+shift+n", "terminal.new", Some("terminalOpen && !terminalFocus")),
        ("mod+j", "terminal.toggle", None),
    ]);
    let open = Context {
        terminal_open: true,
        ..Context::default()
    };
    let split = primary_ev('\\');
    assert_eq!(
        resolve_on(&rules, &split, KeyPlatform::Windows, &open).as_deref(),
        Some("terminal.split")
    );
    assert_eq!(
        resolve_on(&rules, &split, KeyPlatform::Windows, &Context::default()),
        None
    );
    let new = press(
        'n',
        Mods {
            cmd: true,
            shift: true,
            ..Mods::default()
        },
    );
    assert_eq!(
        resolve_on(&rules, &new, KeyPlatform::Windows, &open).as_deref(),
        Some("terminal.new")
    );
}

#[test]
fn routes_mod_w_to_the_terminal_while_focused_and_the_right_panel_otherwise() {
    let ev = primary_ev('w');
    let focused = Context {
        terminal_focus: true,
        ..Context::default()
    };
    assert_eq!(
        resolve_on(defaults(), &ev, KeyPlatform::Mac, &focused).as_deref(),
        Some("terminal.close")
    );
    assert_eq!(
        resolve_on(defaults(), &ev, KeyPlatform::Mac, &Context::default()).as_deref(),
        Some("rightPanel.close")
    );
}

#[test]
fn mod_d_toggles_the_diff_outside_the_terminal() {
    let ev = primary_ev('d');
    let focused = Context {
        terminal_focus: true,
        ..Context::default()
    };
    assert_eq!(
        resolve_on(defaults(), &ev, KeyPlatform::Linux, &Context::default()).as_deref(),
        Some("diff.toggle")
    );
    assert_eq!(
        resolve_on(defaults(), &ev, KeyPlatform::Linux, &focused).as_deref(),
        Some("terminal.split")
    );
}

#[test]
fn uses_the_dictation_chord_outside_the_terminal_and_preserves_terminal_split() {
    let ev = press(
        'd',
        Mods {
            cmd: true,
            shift: true,
            ..Mods::default()
        },
    );
    let focused = Context {
        terminal_focus: true,
        ..Context::default()
    };
    assert_eq!(
        resolve_on(defaults(), &ev, KeyPlatform::Linux, &Context::default()).as_deref(),
        Some("composer.dictation")
    );
    assert_eq!(
        resolve_on(defaults(), &ev, KeyPlatform::Linux, &focused).as_deref(),
        Some("terminal.splitVertical")
    );
}

#[test]
fn settle_thread_shortcut_does_not_intercept_the_terminal() {
    let ev = press(
        's',
        Mods {
            cmd: true,
            shift: true,
            ..Mods::default()
        },
    );
    let focused = Context {
        terminal_focus: true,
        ..Context::default()
    };
    assert_eq!(
        resolve_on(defaults(), &ev, KeyPlatform::Windows, &focused),
        None
    );
}

#[test]
fn thread_undo_leaves_native_undo_alone_inside_text_fields_and_terminals() {
    let ev = primary_ev('z');
    for cx in [
        Context {
            editable_focus: true,
            ..Context::default()
        },
        Context {
            terminal_focus: true,
            ..Context::default()
        },
    ] {
        assert_eq!(resolve_on(defaults(), &ev, KeyPlatform::Windows, &cx), None);
    }
}

#[test]
fn maximizes_the_right_panel_with_mod_alt_e() {
    let ev = press(
        'e',
        Mods {
            cmd: true,
            alt: true,
            ..Mods::default()
        },
    );
    assert_eq!(
        resolve_on(defaults(), &ev, KeyPlatform::Linux, &Context::default()).as_deref(),
        Some("rightPanel.toggleMaximized")
    );
}

#[test]
fn keeps_default_thread_jumps_off_the_web() {
    let ev = primary_ev('1');
    let desktop = Context {
        is_desktop: true,
        ..Context::default()
    };
    assert_eq!(
        resolve_on(defaults(), &ev, KeyPlatform::Mac, &Context::default()),
        None
    );
    assert_eq!(
        resolve_on(defaults(), &ev, KeyPlatform::Mac, &desktop).as_deref(),
        Some("thread.jump.1")
    );
}

#[test]
fn keeps_default_model_jumps_to_the_open_picker() {
    let ev = primary_ev('2');
    let open = Context {
        is_desktop: true,
        model_picker_open: true,
        ..Context::default()
    };
    assert_eq!(
        resolve_on(defaults(), &ev, KeyPlatform::Linux, &open).as_deref(),
        Some("modelPicker.jump.2")
    );
}

#[test]
fn binds_the_commands_rt3c_runs() {
    let cx = Context::default();
    let with = |key: char, shift: bool, alt: bool| {
        press(
            key,
            Mods {
                cmd: true,
                shift,
                alt,
                ..Mods::default()
            },
        )
    };
    for (ev, command) in [
        (with('k', false, false), "commandPalette.toggle"),
        (with('b', false, false), "sidebar.toggle"),
        (with('b', false, true), "rightPanel.toggle"),
        (with('n', false, false), "chat.new"),
        (with('o', true, false), "chat.new"),
        (with('n', true, false), "chat.newLocal"),
        (with('m', true, false), "modelPicker.toggle"),
        (with('a', true, true), "appearance.cycle"),
    ] {
        for platform in [KeyPlatform::Mac, KeyPlatform::Linux, KeyPlatform::Windows] {
            assert_eq!(
                resolve_on(defaults(), &ev, platform, &cx).as_deref(),
                Some(command),
                "{ev:?} on {platform:?}"
            );
        }
    }
}
