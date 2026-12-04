//! The modal's keyboard and backdrop behaviour.

use super::*;
use crate::primitives::{ButtonVariant, button};
use crate::type_scale;
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, col, el, text};

struct App {
    open: bool,
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let p = crate::palette(true);
    let mut root = col().key("root").w_full().h_full().fill(p.bg).child(
        el().key("outside")
            .role("button")
            .label("Outside")
            .focusable(true)
            .size(80.0, 32.0)
            .center()
            .child(text("Outside").font(type_scale::SM).color(p.fg)),
    );
    if s.open {
        let body = col()
            .child(
                header("dialog-test/header", false)
                    .child(title(&p, "Delete thread?"))
                    .child(description(&p, "This cannot be undone.")),
            )
            .child(footer(
                "dialog-test/footer",
                &p,
                FooterVariant::Default,
                [
                    button(&p, "Cancel", ButtonVariant::Secondary).key("dialog-test/cancel"),
                    action(&p, "Delete", ButtonVariant::Destructive).key("dialog-test/confirm"),
                ],
            ));
        root = root.child(layer(
            &p,
            &DialogOptions::new("dialog-test", "Delete thread?"),
            |s: &mut App| s.open = false,
            body,
        ));
    }
    root
}

fn settle(rt: &mut Runtime<App>) {
    rt.frame(0.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
}

fn press(rt: &mut Runtime<App>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
}

fn focused(rt: &Runtime<App>) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.focused)
        .and_then(|e| e.key)
}

#[test]
fn modal_traps_focus_and_closes_on_escape() {
    let mut rt = Runtime::new(
        App { open: true },
        view,
        (700.0, 500.0),
        Env::new(true, 1.0),
    );
    settle(&mut rt);
    assert_eq!(focused(&rt).as_deref(), Some("dialog-test/confirm"));

    for _ in 0..4 {
        press(&mut rt, Key::Tab);
        let key = focused(&rt).expect("a dialog control keeps focus");
        assert!(key.starts_with("dialog-test/"), "focus escaped to {key}");
    }

    press(&mut rt, Key::Escape);
    assert!(!rt.state.open, "Escape dismisses the dialog");
}

#[test]
fn backdrop_press_and_close_button_dismiss() {
    let mut rt = Runtime::new(
        App { open: true },
        view,
        (700.0, 500.0),
        Env::new(true, 1.0),
    );
    settle(&mut rt);
    rt.pointer_down(4.0, 4.0);
    rt.pointer_up(4.0, 4.0);
    settle(&mut rt);
    assert!(
        !rt.state.open,
        "a press on the backdrop dismisses the dialog"
    );

    rt.update(|s, _| s.open = true);
    settle(&mut rt);
    let close = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("dialog-test/close"))
        .expect("close button");
    let (x, y) = (
        close.rect[0] + close.rect[2] / 2.0,
        close.rect[1] + close.rect[3] / 2.0,
    );
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(!rt.state.open, "the close button dismisses the dialog");
}
