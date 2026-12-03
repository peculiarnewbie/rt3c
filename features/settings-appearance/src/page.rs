//! The Appearance page body. Upstream: `AppearanceSettingsPanel.tsx`'s
//! `SettingsPageContainer` / `SettingsSection` (`Colors & themes`, `variant="plain"`,
//! `hideTitle`) wrapping `ThemeLibrary` from `ThemeSettings.tsx` at `UPSTREAM`.
//!
//! `settingsLayout.tsx` lives in `t3_ui::primitives::settings` so the other settings pages share
//! its paddings, group surface and row grid.

use rune::El;
use t3_kernel::AppState;
use t3_ui::primitives::settings;
use t3_ui::palette;

use crate::theme_library;

pub fn view(s: &AppState) -> El {
    let p = palette(s.dark);
    settings::page(
        "settings-appearance",
        vec![
            settings::section(&p, "settings-appearance/colors", "Colors & themes")
                .plain()
                .hide_title()
                .child(theme_library::view(s))
                .build(),
        ],
    )
}
