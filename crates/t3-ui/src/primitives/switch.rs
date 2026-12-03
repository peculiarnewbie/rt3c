//! Ported from upstream `apps/web/src/components/ui/switch.tsx` (T3 Code 23edd5bf83).
//!
//! A pill track with a round thumb, at the desktop (`sm:`) sizes the web app runs at: a
//! 30 × 18 track (`--thumb-size: --spacing(4)`) with a 14 px thumb 2 px in, or 26 × 16 with a
//! 12 px thumb for `size="sm"`. Checked fills the track `--primary`; unchecked fills it
//! `--input`. The thumb is `--background` (dark unchecked: `--muted-foreground`) and travels
//! `--thumb-size - 4px` (12 px, 10 px small) over 150 ms while the track colour fades over
//! 200 ms, as upstream's `transition-[background-color] duration-200` and
//! `[transition:translate_.15s,…]` do. `mixed` is Base UI's third state: the thumb sits halfway
//! at 70% opacity and the track stays `--input`; `disabled` is 64% opaque and out of the tab
//! order.
//!
//! React plumbing (Base UI's Root/Thumb and `onCheckedChange`) is the caller's: pass `checked`,
//! then add `.on_press(..)` to flip it. Space activates a focused switch like any Rune control.

use crate::{Palette, type_scale};
use rune::{Color, Cursor, Curve, Easing, El, Shadow, Spring, el, row, text};

/// Upstream's `size` prop. The web app runs above Tailwind's `sm:` breakpoint, so these are its
/// `sm:` metrics ([`--thumb-size:--spacing(4)`] / `[--thumb-size:--spacing(3.5)]`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwitchSize {
    #[default]
    Default,
    Sm,
}

impl SwitchSize {
    /// `--thumb-size`: the track is `+2` tall and twice as wide minus 2; the thumb is `-2`.
    fn thumb(self) -> f32 {
        match self {
            SwitchSize::Default => 16.0,
            SwitchSize::Sm => 14.0,
        }
    }
}

/// The switch's non-visual state, mirroring upstream's props.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SwitchOptions {
    pub size: SwitchSize,
    /// Base UI's mixed `aria-checked` state; upstream callers pass `checked = false` with it.
    pub mixed: bool,
    /// `data-disabled`: 64% opacity, the not-allowed cursor and no focus.
    pub disabled: bool,
}

impl SwitchOptions {
    pub const fn sm(self) -> Self {
        SwitchOptions {
            size: SwitchSize::Sm,
            ..self
        }
    }

    pub const fn mixed(self) -> Self {
        SwitchOptions {
            mixed: true,
            ..self
        }
    }

    pub const fn disabled(self) -> Self {
        SwitchOptions {
            disabled: true,
            ..self
        }
    }
}

/// A switch showing `checked` in `options` (upstream `Switch`).
///
/// Colours, sizes and the thumb's shadow follow the web component; the thumb's `translate`
/// is a 150 ms tween on the CSS `ease` curve and the track's fill a 200 ms spring, so a state
/// flip slides the thumb while the track fades. The caller keys the root and supplies a
/// `.label(..)` and `.on_press(..)`; `mixed` and `disabled` map to Base UI's attributes.
pub fn switch(p: &Palette, checked: bool, options: SwitchOptions) -> El {
    let SwitchOptions {
        size,
        mixed,
        disabled,
    } = options;
    let thumb_size = size.thumb();
    let thumb = thumb_size - 2.0;
    let travel = thumb_size - 4.0;
    // `Palette` has no theme flag. Dark is the palette whose `--background` is black (light is
    // zinc-25), which is how upstream's `dark:data-unchecked:bg-muted-foreground` branch is
    // chosen here without adding a field to t3-ui.
    let dark = p.bg == Color::BLACK;
    let track_fill = if checked && !mixed {
        p.primary
    } else {
        p.input
    };
    let thumb_fill = if dark && !checked { p.muted_fg } else { p.bg };
    let thumb_x = if mixed {
        travel / 2.0
    } else if checked {
        travel
    } else {
        0.0
    };

    // `shadow-sm/5`: 0 1px 3px 0 black/5%, 0 1px 2px -1px black/5%.
    // TODO(t3-ui): a `--shadow-sm/5` token; the palette has no shadow colours.
    let shadow = |blur: f32, spread: f32| Shadow {
        y: 1.0,
        blur,
        spread,
        color: Color::BLACK.alpha(0.05),
        ..Shadow::default()
    };
    let mut thumb_el = el()
        .key("thumb")
        .size(thumb, thumb)
        .radius(thumb_size)
        .fill(thumb_fill)
        // Upstream: `origin-left` / checked `origin-right`, pivots for the pressed stretch
        // (not ported: Rune's press scale is uniform, not `scale-x`).
        .origin(if checked { 1.0 } else { 0.0 }, 0.5)
        .offset(thumb_x, 0.0)
        .offset_motion(Curve::tween(0.15, Easing::EASE))
        // The thumb's background is not in upstream's transition list; only its position is.
        .motion(Spring::NONE)
        .box_shadow(shadow(3.0, 0.0))
        .box_shadow(shadow(2.0, -1.0));
    if mixed {
        // `mixed && "… opacity-70"`.
        thumb_el = thumb_el.opacity(0.7);
    }

    let mut root = row()
        .role("switch")
        .focusable(!disabled)
        .size(thumb_size * 2.0 - 2.0, thumb_size + 2.0)
        .padding(2.0)
        .center_y()
        .radius((thumb_size + 2.0) / 2.0)
        .fill(track_fill)
        // `transition-[background-color] duration-200`. The thumb overrides this with NONE.
        .motion(Spring::new(0.2, 0.0))
        .cursor(if disabled {
            Cursor::NotAllowed
        } else {
            Cursor::Pointer
        })
        // `focus-visible:ring-2 ring-inset`: drawn just inside the track's edge, keyboard only.
        .focus_visible_within_ring(2.0, -2.0, p.primary)
        .child(thumb_el);
    root = if mixed {
        root.checked_mixed()
    } else {
        root.checked(checked)
    };
    if disabled {
        root = root.disabled(true).opacity(0.64);
    }
    root
}

/// Every variant side by side, default and small: unchecked, checked, mixed and disabled.
/// The captions are gallery labels, not part of the primitive.
pub fn story(p: &Palette) -> El {
    use rune::col;

    let cell = |caption: &'static str, sw: El| {
        col()
            .gap(6.0)
            .center()
            .child(sw.label(caption))
            .child(text(caption).font(type_scale::XS).color(p.muted_fg))
    };
    let line = |size: SwitchSize| {
        row()
            .gap(16.0)
            .center_y()
            .child(cell(
                "Off",
                switch(
                    p,
                    false,
                    SwitchOptions {
                        size,
                        ..SwitchOptions::default()
                    },
                ),
            ))
            .child(cell(
                "On",
                switch(
                    p,
                    true,
                    SwitchOptions {
                        size,
                        ..SwitchOptions::default()
                    },
                ),
            ))
            .child(cell(
                "Mixed",
                switch(
                    p,
                    false,
                    SwitchOptions {
                        size,
                        ..SwitchOptions::default()
                    }
                    .mixed(),
                ),
            ))
            .child(cell(
                "Disabled",
                switch(
                    p,
                    true,
                    SwitchOptions {
                        size,
                        ..SwitchOptions::default()
                    }
                    .disabled(),
                ),
            ))
    };
    col()
        .gap(16.0)
        .child(line(SwitchSize::Default))
        .child(line(SwitchSize::Sm))
}
