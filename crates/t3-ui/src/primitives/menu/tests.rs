//! Keyboard behaviour of `apps/web/src/components/ui/menu.tsx` (T3 Code 23edd5bf83): the real
//! popup driven with Rune key events. The pure transitions are in `super::state`; these tests
//! check that the built menu wires them to the rows, disabled rows and separators.

use super::*;
use crate::type_scale;
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, col, row, text};

struct App {
    open: bool,
    picked: Option<&'static str>,
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let p = crate::palette(true);
    let menu = Menu::new("menu-test")
        .trigger(
            row().key("menu-test-trigger").role("button").label("Open").focusable(true)
                .size(100.0, 28.0).center()
                .child(text("Open").font(type_scale::SM).color(p.fg)),
        )
        .open(s.open)
        .on_close(|s: &mut App| s.open = false)
        .item(
            MenuItem::new("First").key("menu-test/first")
                .on_select(|s: &mut App| s.picked = Some("first")),
        )
        .item(MenuItem::new("Disabled").key("menu-test/disabled").disabled(true))
        .separator()
        .item(
            MenuItem::new("Third").key("menu-test/third")
                .on_select(|s: &mut App| s.picked = Some("third")),
        )
        .group_label("Group")
        .item(
            MenuItem::new("Last").key("menu-test/last")
                .on_select(|s: &mut App| s.picked = Some("last")),
        );
    col().key("root").w(400.0).h(300.0).fill(p.bg).child(menu.build(&p))
}

fn settle(rt: &mut Runtime<App>) {
    rt.frame(0.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
}

fn press(rt: &mut Runtime<App>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    rt.frame(1.0 / 60.0);
}

fn focused(rt: &Runtime<App>) -> Option<String> {
    rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key)
}

fn open_menu() -> Runtime<App> {
    let mut rt = Runtime::new(App { open: true, picked: None }, view, (400.0, 300.0), Env::new(true, 1.0));
    settle(&mut rt);
    rt
}

#[test]
fn arrows_move_the_highlight_skipping_disabled_rows_and_separators_and_wrap() {
    let mut rt = open_menu();
    // Opening highlights the first enabled row.
    assert_eq!(focused(&rt).as_deref(), Some("menu-test/first"));

    // Up at the start wraps past the separator and group label to the last enabled row.
    press(&mut rt, Key::Up);
    assert_eq!(focused(&rt).as_deref(), Some("menu-test/last"));
    // Down at the end wraps back to the first.
    press(&mut rt, Key::Down);
    assert_eq!(focused(&rt).as_deref(), Some("menu-test/first"));
    // Down skips the disabled row and separator on the way to Third.
    press(&mut rt, Key::Down);
    assert_eq!(focused(&rt).as_deref(), Some("menu-test/third"));
    // Down skips the group label on the way to Last.
    press(&mut rt, Key::Down);
    assert_eq!(focused(&rt).as_deref(), Some("menu-test/last"));
    // Up walks back down the same enabled rows.
    press(&mut rt, Key::Up);
    assert_eq!(focused(&rt).as_deref(), Some("menu-test/third"));
    press(&mut rt, Key::Up);
    assert_eq!(focused(&rt).as_deref(), Some("menu-test/first"));
}

#[test]
fn enter_activates_the_highlighted_row_and_closes() {
    let mut rt = open_menu();
    press(&mut rt, Key::Up);
    assert_eq!(focused(&rt).as_deref(), Some("menu-test/last"));

    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.picked, Some("last"), "Enter presses the highlighted row");
    assert!(!rt.state.open, "a plain row closes the menu when picked");
    assert_eq!(focused(&rt).as_deref(), Some("menu-test-trigger"), "focus returns to the trigger");
}

#[test]
fn escape_closes_the_menu_and_returns_focus_to_the_trigger() {
    let mut rt = open_menu();
    assert!(rt.state.open);

    press(&mut rt, Key::Escape);
    assert!(!rt.state.open, "Escape dismisses the menu");
    assert_eq!(focused(&rt).as_deref(), Some("menu-test-trigger"), "focus returns to the trigger");
}
