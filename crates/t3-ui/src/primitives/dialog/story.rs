//! The `ui-gallery` story: every dialog variant over a mock window.

use super::GAP;
use super::options::{DialogOptions, DialogPlacement, DialogVariant, FooterVariant, PanelSpacing};
use super::parts::{
    action, alert_description, alert_footer, alert_header, description, footer, header, panel,
    title,
};
use super::surface::{alert_popup, popup, top_viewport};
use crate::primitives::{ButtonVariant, button};
use crate::{Palette, type_scale};
use rune::{El, col, el, row, spacer, text};

/// Every dialog variant over a mock window: the default popup with a panel and the
/// bordered footer, the bare footer, an alert dialog, the media variant, and the
/// command dialog's top-anchored placement. The backdrop is drawn exactly as [`layer`]
/// draws it; the stories deliberately omit the modal so the whole gallery stays
/// scrollable.
pub fn story(p: &Palette) -> El {
    let commit = {
        let body = col()
            .child(
                header("dialog-story/commit/header", true)
                    .child(title(p, "Commit changes"))
                    .child(description(
                        p,
                        "Review the staged changes before committing to main.",
                    )),
            )
            .child(panel(
                "dialog-story/commit/panel",
                PanelSpacing::BELOW_HEADER,
                [
                    text("3 files changed").font(type_scale::SM).color(p.fg),
                    text("src/app.ts, src/styles.css, README.md")
                        .font(type_scale::SM)
                        .color(p.muted_fg)
                        .wrap_anywhere(),
                ],
            ))
            .child(footer(
                "dialog-story/commit/footer",
                p,
                FooterVariant::Default,
                [
                    button(p, "Cancel", ButtonVariant::Secondary).key("dialog-story/commit/cancel"),
                    action(p, "Commit", ButtonVariant::Default).key("dialog-story/commit/confirm"),
                ],
            ));
        popup(
            p,
            &DialogOptions::new("dialog-story/commit", "Commit changes"),
            body,
        )
    };

    let add_project = {
        let body = col()
            .child(
                header("dialog-story/add/header", true)
                    .child(title(p, "Add project"))
                    .child(description(p, "Choose a folder to add to this machine.")),
            )
            .child(panel(
                "dialog-story/add/panel",
                PanelSpacing::BETWEEN_BOTH,
                [
                    text("~/code/t3-code").font(type_scale::SM).color(p.fg),
                    text("The folder is cloned into the selected machine's home directory.")
                        .font(type_scale::SM)
                        .color(p.muted_fg)
                        .wrap_anywhere(),
                ],
            ))
            .child(footer(
                "dialog-story/add/footer",
                p,
                FooterVariant::Bare,
                [
                    button(p, "Cancel", ButtonVariant::Secondary).key("dialog-story/add/cancel"),
                    action(p, "Add project", ButtonVariant::Default)
                        .key("dialog-story/add/confirm"),
                ],
            ));
        popup(
            p,
            &DialogOptions::new("dialog-story/add", "Add project"),
            body,
        )
    };

    let delete_thread = {
        let body = col()
            .child(
                alert_header("dialog-story/delete/header")
                    .child(title(p, "Delete thread?"))
                    .child(alert_description(
                        "dialog-story/delete/description",
                        p,
                        "This thread and its messages will be removed from this device. This cannot be undone.",
                    )),
            )
            .child(
                alert_footer(
                    "dialog-story/delete/footer",
                    p,
                    FooterVariant::Default,
                    [
                        button(p, "Cancel", ButtonVariant::Secondary)
                            .key("dialog-story/delete/cancel"),
                        button(p, "Delete", ButtonVariant::Destructive)
                            .key("dialog-story/delete/confirm"),
                    ],
                ),
            );
        alert_popup(
            p,
            &DialogOptions::new("dialog-story/delete", "Delete thread?"),
            body,
        )
    };

    let media = {
        let content = el()
            .w(400.0)
            .h(220.0)
            .radius(8.0)
            .clip_rounded(8.0)
            // The picture's own surface, so the placeholder reads on black and on white.
            .fill(p.message)
            .center()
            .child(text("Image preview").font(type_scale::SM).color(p.muted_fg));
        let options = DialogOptions::new("dialog-story/media", "Image preview")
            .variant(DialogVariant::Media)
            .show_close_button(false);
        popup(p, &options, content)
    };

    let top_options = DialogOptions::new("dialog-story/top", "Command dialog")
        .placement(DialogPlacement::Top)
        .max_width(576.0)
        .max_height(420.0);
    let top = {
        let body = col()
            .child(
                header("dialog-story/top/header", true)
                    .child(title(p, "Command dialog"))
                    .child(description(
                        p,
                        "Anchored a quarter of the window down, like the command palette.",
                    )),
            )
            .child(panel(
                "dialog-story/top/panel",
                PanelSpacing::BELOW_HEADER,
                [text("The top edge stays put while the list filters.")
                    .font(type_scale::SM)
                    .color(p.muted_fg)
                    .wrap_anywhere()],
            ))
            .child(footer(
                "dialog-story/top/footer",
                p,
                FooterVariant::Bare,
                [action(p, "Close", ButtonVariant::Secondary).key("dialog-story/top/confirm")],
            ));
        popup(p, &top_options, body)
    };

    col()
        .gap(16.0)
        .child(stage(
            p,
            "Default · max-w-lg, panel, bordered footer",
            false,
            commit,
        ))
        .child(stage(p, "Default · bare footer", false, add_project))
        .child(stage(p, "Alert dialog", false, delete_thread))
        .child(stage(p, "Media", true, media))
        .child(top_stage(
            p,
            "Top · command dialog placement",
            &top_options,
            top,
        ))
}

/// A bounded mock window for the gallery: a dimmed app behind the same backdrop the
/// modal uses, with `popup` centred over it.
fn stage(p: &Palette, caption: &str, media: bool, popup: El) -> El {
    let scrim = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(if media {
            p.media_backdrop
        } else {
            p.dialog_backdrop
        });
    let scrim = if media {
        scrim
    } else {
        scrim.backdrop_blur(4.0)
    };
    let viewport = if media {
        col().w_full().px(16.0).pt(24.0).pb(24.0).center()
    } else {
        col().w_full().padding(16.0).center()
    };
    col()
        .gap(GAP)
        .child(text(caption).font(type_scale::XS).color(p.muted_fg))
        .child(
            el().key(format!("dialog-story/stage/{caption}"))
                .w_full()
                .radius(12.0)
                .clip_rounded(12.0)
                .child(mock_app(p))
                .child(scrim)
                .child(viewport.child(popup)),
        )
}

/// A fixed-height mock window showing the command dialog's top placement.
fn top_stage(p: &Palette, caption: &str, options: &DialogOptions, popup: El) -> El {
    let scrim = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(p.dialog_backdrop)
        .backdrop_blur(4.0);
    col()
        .gap(GAP)
        .child(text(caption).font(type_scale::XS).color(p.muted_fg))
        .child(
            el().key(format!("dialog-story/stage/{caption}"))
                .w_full()
                .h(680.0)
                .radius(12.0)
                .clip_rounded(12.0)
                .child(mock_app(p))
                .child(scrim)
                .child(top_viewport(&options.key, options, popup)),
        )
}

/// A quiet chat-shaped backdrop, so the scrim and glass have something to dim and blur.
fn mock_app(p: &Palette) -> El {
    col()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .padding(16.0)
        .gap(12.0)
        .fill(p.bg)
        .child(
            row()
                .gap(GAP)
                .center_y()
                .child(el().size(22.0, 22.0).radius(11.0).fill(p.accent))
                .child(
                    col()
                        .gap(6.0)
                        .child(el().w(120.0).h(8.0).radius(4.0).fill(p.accent))
                        .child(el().w(180.0).h(6.0).radius(3.0).fill(p.muted)),
                ),
        )
        .child(el().w(300.0).h(12.0).radius(6.0).fill(p.muted))
        .child(el().w(220.0).h(12.0).radius(6.0).fill(p.muted))
        .child(spacer())
        .child(
            el().w_full()
                .h(34.0)
                .radius(8.0)
                .fill(p.accent)
                .border(1.0, p.border),
        )
}
