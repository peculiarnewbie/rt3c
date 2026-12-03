//! Marks the composer's model picker draws. Upstream `apps/web/src/components/chat/
//! ProviderInstanceIcon.tsx`, `Icons.tsx` (`OpenAI`, `ClaudeAI`), the provider package icons in
//! `packages/provider-opencode/src/client.ts` and `packages/provider-cursor/src/client.ts`, and
//! lucide's `star`, `check` (as used by `ModelListRow.tsx` and `ModelPickerSidebar.tsx`) at
//! `UPSTREAM`.
//!
//! Provider logos are bundled marks like upstream's (brand fill or the theme's foreground); a
//! driver without one falls back to its instance initials, as upstream's `ProviderInstanceIcon`
//! does. Its instance badge (a second provider of the same driver) is not exercised by the
//! fixture, whose providers carry `show_instance_badge: false`.

use rune::{Color, El, Icon, el, icon, text};
use t3_ui::{Palette, type_scale};

/// Draw `driver`'s mark at `size`, or its instance initials when no logo is bundled. `ink` is
/// the surrounding control's foreground, which a monochrome mark and the initials inherit.
pub fn provider_icon(driver: &str, display_name: &str, size: f32, ink: Color, p: &Palette) -> El {
    match driver {
        "codex" => icon(&OPENAI, size).color(ink),
        // Claude's brand colour is `#d97757`; the palette has no token for it.
        // TODO(t3-ui): Claude's brand fill (`#d97757` light and dark).
        "claudeAgent" => icon(&CLAUDE, size).color(p.destructive),
        "opencode" => icon(&OPENCODE, size).color(p.fg),
        "cursor" => icon(&CURSOR, size).color(p.fg),
        _ => el().size(size, size).center().child(
            text(initials(display_name))
                .font(type_scale::XS_MEDIUM)
                .color(ink),
        ),
    }
}

/// [`provider_icon`] with the small instance-initials badge upstream overlays when another
/// provider shares the driver. `indicator_background` is the surface the badge's ring hides
/// against (upstream's `indicatorBackground`).
pub fn provider_mark(
    driver: &str,
    display_name: &str,
    size: f32,
    show_badge: bool,
    indicator_background: Color,
    ink: Color,
    p: &Palette,
) -> El {
    let mut mark = el()
        .size(size, size)
        .child(provider_icon(driver, display_name, size, ink, p));
    if show_badge {
        // `h-3 min-w-3 px-0.5 text-5xs`: a 12 pt badge. t3-ui has no 7 pt type token.
        // TODO(t3-ui): the `text-5xs` (7 pt) caption size.
        mark = mark.child(
            el().size(12.0, 12.0)
                .min_w(12.0)
                .center()
                .radius(6.0)
                .fill(p.card)
                .border(1.0, indicator_background)
                .border_layout()
                .pin(None, None, Some(-2.0), Some(-2.0))
                .child(
                    text(initials(display_name))
                        .font(type_scale::XS)
                        .color(p.muted_fg),
                ),
        );
    }
    mark
}

/// Upstream `providerInstanceInitials`: punctuation separates words (so "Codex (hub)" is CH),
/// a single camel-case word splits at its humps ("OpenCode" is OC), then the first letter of the
/// first two words, or a single word's first two letters, uppercased.
pub fn initials(label: &str) -> String {
    let mut words: Vec<String> = label
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '\'' || c == '’' {
                c
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .map(|word| word.trim_matches(['\'', '’']).to_owned())
        .filter(|word| !word.is_empty())
        .collect();
    if words.len() == 1 {
        // `(\p{Ll})(\p{Lu})` → `$1 $2`: "OpenCode" reads as "Open Code".
        let word = words.remove(0);
        let mut split = String::new();
        let mut previous_lower = false;
        for c in word.chars() {
            if previous_lower && c.is_uppercase() {
                split.push(' ');
            }
            previous_lower = c.is_lowercase();
            split.push(c);
        }
        words = split.split_whitespace().map(str::to_owned).collect();
    }
    match words.as_slice() {
        [] => String::new(),
        [word] => word.chars().take(2).collect::<String>().to_uppercase(),
        _ => words
            .iter()
            .take(2)
            .filter_map(|word| word.chars().next())
            .collect::<String>()
            .to_uppercase(),
    }
}

/// A selection check at `size`, in the row's ink.
pub fn check(p: &Palette, size: f32) -> El {
    icon(&CHECK, size).color(p.fg)
}

/// The rail's Favorites mark: a filled star in the row's ink, not the warning colour a starred
/// model row uses.
pub fn rail_star(p: &Palette, size: f32) -> El {
    icon(&STAR_FILLED, size).color(p.fg)
}

/// Lucide `star`: an outline when the model is not a favorite, filled when it is.
pub fn star(p: &Palette, filled: bool, size: f32) -> El {
    // `fill-current text-warning` for a favorite. The palette has no `--warning` token.
    // TODO(t3-ui): a `--warning` palette token (amber-500).
    let mut star = icon(if filled { &STAR_FILLED } else { &STAR_OUTLINE }, size);
    if filled {
        star = star.color(p.destructive);
    } else {
        star = star.color(p.muted_fg);
    }
    star
}

/// `OpenAI` in `Icons.tsx` (`fill-current`): the `codex` driver.
static OPENAI: Icon = Icon::svg(
    "composer-openai",
    r#"<svg viewBox="100 100 411 411"><path fill="currentColor" fill-rule="evenodd" clip-rule="evenodd" d="M252.794 108.802C289.191 99.0484 326.265 110.305 351.148 135.135C385.113 126.072 422.85 134.862 449.492 161.505C476.136 188.149 484.925 225.888 475.862 259.85V259.854C500.696 284.735 511.95 321.81 502.198 358.207C492.447 394.602 464.161 421.084 430.215 430.217C421.083 464.162 394.603 492.448 358.206 502.199C321.812 511.951 284.734 500.693 259.852 475.864C225.887 484.927 188.15 476.137 161.507 449.495C134.864 422.851 126.073 385.111 135.136 351.149C110.304 326.266 99.0496 289.192 108.801 252.795C118.552 216.4 146.84 189.918 180.784 180.785C189.917 146.841 216.396 118.553 252.794 108.802ZM374.292 407.145C374.292 411.271 372.092 415.086 368.517 417.148L283.723 466.102C302.487 480.585 327.555 486.459 352.217 479.852C386.997 470.532 410.068 439.312 410.555 405.006V317.717C410.555 315.08 409.125 312.621 406.843 311.303L374.292 292.509V407.145ZM251.868 415.897C248.296 417.959 243.893 417.959 240.317 415.897L155.526 366.942C152.366 390.436 159.811 415.08 177.866 433.136H177.863C203.325 458.594 241.896 462.962 271.85 446.232L347.449 402.586C349.735 401.268 351.148 398.8 351.148 396.163V358.579L251.868 415.897ZM368.602 220.628C366.319 219.309 363.474 219.318 361.191 220.637L328.641 239.431L427.921 296.749C431.496 298.811 433.697 302.627 433.697 306.752V404.661C455.622 395.654 473.244 376.881 479.851 352.218C489.169 317.442 473.668 281.85 444.201 264.274L368.602 220.628ZM177.303 206.34C155.377 215.348 137.756 234.122 131.148 258.783C121.832 293.561 137.331 329.153 166.799 346.727L242.398 390.373C244.68 391.692 247.525 391.684 249.807 390.366L282.357 371.572L183.078 314.253C179.504 312.189 177.303 308.375 177.303 304.251V206.34ZM259.849 279.145V331.858L305.5 358.213L351.15 331.858V279.145L305.5 252.789L259.849 279.145ZM327.276 144.9C308.512 130.418 283.445 124.543 258.782 131.15C224.002 140.471 200.931 171.691 200.445 205.995V293.286C200.445 295.923 201.875 298.381 204.158 299.7L236.707 318.493V203.856C236.707 199.731 238.909 195.916 242.483 193.853L327.276 144.9ZM433.137 177.867C407.675 152.407 369.103 148.038 339.149 164.769L263.55 208.415C261.265 209.734 259.852 212.202 259.852 214.838V252.423L359.132 195.105C362.703 193.041 367.108 193.041 370.682 195.105L455.473 244.06C458.635 220.567 451.189 195.922 433.135 177.867H433.137Z"/></svg>"#,
);

/// `ClaudeAI` in `Icons.tsx`: the `claudeAgent` driver.
static CLAUDE: Icon = Icon::svg(
    "composer-claude",
    r#"<svg viewBox="0 0 256 257"><path fill="currentColor" d="m50.228 170.321 50.357-28.257.843-2.463-.843-1.361h-2.462l-8.426-.518-28.775-.778-24.952-1.037-24.175-1.296-6.092-1.297L0 125.796l.583-3.759 5.12-3.434 7.324.648 16.202 1.101 24.304 1.685 17.629 1.037 26.118 2.722h4.148l.583-1.685-1.426-1.037-1.101-1.037-25.147-17.045-27.22-18.017-14.258-10.37-7.713-5.25-3.888-4.925-1.685-10.758 7-7.713 9.397.649 2.398.648 9.527 7.323 20.35 15.75L94.817 91.9l3.889 3.24 1.555-1.102.195-.777-1.75-2.917-14.453-26.118-15.425-26.572-6.87-11.018-1.814-6.61c-.648-2.723-1.102-4.991-1.102-7.778l7.972-10.823L71.42 0 82.05 1.426l4.472 3.888 6.61 15.101 10.694 23.786 16.591 32.34 4.861 9.592 2.592 8.879.973 2.722h1.685v-1.556l1.36-18.211 2.528-22.36 2.463-28.776.843-8.1 4.018-9.722 7.971-5.25 6.222 2.981 5.12 7.324-.713 4.73-3.046 19.768-5.962 30.98-3.889 20.739h2.268l2.593-2.593 10.499-13.934 17.628-22.036 7.778-8.749 9.073-9.657 5.833-4.601h11.018l8.1 12.055-3.628 12.443-11.342 14.388-9.398 12.184-13.48 18.147-8.426 14.518.778 1.166 2.01-.194 30.46-6.481 16.462-2.982 19.637-3.37 8.88 4.148.971 4.213-3.5 8.62-20.998 5.184-24.628 4.926-36.682 8.685-.454.324.519.648 16.526 1.555 7.065.389h17.304l32.21 2.398 8.426 5.574 5.055 6.805-.843 5.184-12.962 6.611-17.498-4.148-40.83-9.721-14-3.5h-1.944v1.167l11.666 11.406 21.387 19.314 26.767 24.887 1.36 6.157-3.434 4.86-3.63-.518-23.526-17.693-9.073-7.972-20.545-17.304h-1.36v1.814l4.73 6.935 25.017 37.59 1.296 11.536-1.814 3.76-6.481 2.268-7.13-1.297-14.647-20.544-15.1-23.138-12.185-20.739-1.49.843-7.194 77.448-3.37 3.953-7.778 2.981-6.48-4.925-3.436-7.972 3.435-15.749 4.148-20.544 3.37-16.333 3.046-20.285 1.815-6.74-.13-.454-1.49.194-15.295 20.999-23.267 31.433-18.406 19.702-4.407 1.75-7.648-3.954.713-7.064 4.277-6.286 25.47-32.405 15.36-20.092 9.917-11.6-.065-1.686h-.583L44.07 198.125l-12.055 1.555-5.185-4.86.648-7.972 2.463-2.593 20.35-13.999-.064.065Z"/></svg>"#,
);

/// The `opencode` package icon (`packages/provider-opencode/src/client.ts`), outer frame only:
/// the inner grey face is a second fill the palette has no token for.
static OPENCODE: Icon = Icon::svg(
    "composer-opencode",
    r#"<svg viewBox="0 0 32 40"><path fill="currentColor" d="M24 8H8V32H24V8ZM32 40H0V0H32V40Z"/></svg>"#,
);

/// The `cursor` package icon (`packages/provider-cursor/src/client.ts`): the cube mark.
static CURSOR: Icon = Icon::svg(
    "composer-cursor",
    r#"<svg viewBox="0 0 466.73 532.09"><path fill="currentColor" d="M457.43,125.94L244.42,2.96c-6.84-3.95-15.28-3.95-22.12,0L9.3,125.94c-5.75,3.32-9.3,9.46-9.3,16.11v247.99c0,6.65,3.55,12.79,9.3,16.11l213.01,122.98c6.84,3.95,15.28,3.95,22.12,0l213.01-122.98c5.75-3.32,9.3-9.46,9.3-16.11v-247.99c0-6.65-3.55-12.79-9.3-16.11h-.01ZM444.05,151.99l-205.63,356.16c-1.39,2.4-5.06,1.42-5.06-1.36v-233.21c0-4.66-2.49-8.97-6.53-11.31L24.87,145.67c-2.4-1.39-1.42-5.06,1.36-5.06h411.26c5.84,0,9.49,6.33,6.57,11.39h-.01Z"/></svg>"#,
);

/// Lucide `check` (`CheckIcon` in `ModelListRow`).
static CHECK: Icon = Icon {
    name: "composer-picker-check",
    view: 24.0,
    body: r#"<path d="M20 6 9 17l-5-5" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Lucide `star`, outline.
static STAR_OUTLINE: Icon = Icon {
    name: "composer-picker-star",
    view: 24.0,
    body: r#"<path d="M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Lucide `star`, `fill-current`.
static STAR_FILLED: Icon = Icon {
    name: "composer-picker-star-filled",
    view: 24.0,
    body: r#"<path d="M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z" stroke="currentColor" stroke-width="2" fill="currentColor" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_initials_follow_upstreams_words_rule() {
        assert_eq!(initials("Codex"), "CO");
        assert_eq!(initials("Theo's Codex"), "TC");
        assert_eq!(initials("Codex (hub)"), "CH");
        assert_eq!(initials("OpenCode"), "OC");
        assert_eq!(initials("ClaudeProx"), "CP");
        assert_eq!(initials("ClaudeProx Work"), "CW");
        assert_eq!(initials(""), "");
    }
}
