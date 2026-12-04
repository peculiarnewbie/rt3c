//! `DialogPopup` / `AlertDialogPopup` options from upstream `dialog.tsx`.

use super::MAX_WIDTH;

/// `DialogPopup`'s `variant`, from `dialog.tsx`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogVariant {
    /// `DIALOG_POPUP_CLASS`: `dialog-glass`, rounded, bordered, at most `max-w-lg`.
    #[default]
    Default,
    /// `DIALOG_MEDIA_POPUP_CLASS`: transparent, borderless, shadowless, sized by content.
    Media,
}

/// Where [`layer`](super::layer) puts the popup in the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogPlacement {
    /// `DialogViewport` (`dialog.tsx`): `p-4`, centred in the window.
    #[default]
    Center,
    /// `CommandDialogViewport` (`command.tsx`) at desktop widths: `px-4`, the popup's top
    /// edge 25% of the window down, and a 10% bottom gap below the command dialog's
    /// 26.25 rem (`max-h-105`) popup. On a window too short for both, the top edge moves
    /// up to keep the 10% gap. The reserved height is [`DialogOptions::max_height`] when
    /// set, otherwise 26.25 rem.
    Top,
}

/// `DialogFooter` / `AlertDialogFooter`'s `variant`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FooterVariant {
    /// `border-t bg-muted/72 py-4`.
    #[default]
    Default,
    /// No border or muted fill. The dialog footer keeps `py-4`; the alert footer `pb-6`.
    Bare,
}

/// Which piece of the dialog CSS `:has()` rules apply: upstream pads the header's
/// bottom and the panel's top/bottom when their siblings are present.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanelSpacing {
    /// A [`header`](super::header) sits above: `pb-3` on the header, `pt-1` on the panel.
    pub below_header: bool,
    /// A borderless [`footer`](super::footer) sits below: `pb-1` on the panel.
    pub above_bare_footer: bool,
}

impl PanelSpacing {
    pub const NONE: Self = Self {
        below_header: false,
        above_bare_footer: false,
    };
    pub const BELOW_HEADER: Self = Self {
        below_header: true,
        above_bare_footer: false,
    };
    pub const BETWEEN_BOTH: Self = Self {
        below_header: true,
        above_bare_footer: true,
    };
}

/// What [`popup`](super::popup), [`layer`](super::layer) and friends need besides the
/// palette: a stable element key (features may mount more than one dialog), the
/// accessible name, and the `DialogPopup` options from `dialog.tsx`.
#[derive(Clone, Debug)]
pub struct DialogOptions {
    /// Root key; child elements use it as a prefix.
    pub key: String,
    /// The popup's accessible name, normally its title.
    pub label: String,
    pub variant: DialogVariant,
    /// Where [`layer`](super::layer) places the popup.
    pub placement: DialogPlacement,
    /// `max-w-lg` by default; `None` sizes to the content (media).
    pub max_width: Option<f32>,
    /// An optional ceiling for the popup. Panels scroll inside it; features with a
    /// bounded window pass its height so a long dialog does not overflow.
    pub max_height: Option<f32>,
    pub show_close_button: bool,
}

impl Default for DialogOptions {
    fn default() -> Self {
        Self {
            key: "dialog".to_owned(),
            label: "Dialog".to_owned(),
            variant: DialogVariant::Default,
            placement: DialogPlacement::Center,
            max_width: Some(MAX_WIDTH),
            max_height: None,
            show_close_button: true,
        }
    }
}

impl DialogOptions {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            ..Self::default()
        }
    }

    pub fn variant(mut self, variant: DialogVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn placement(mut self, placement: DialogPlacement) -> Self {
        self.placement = placement;
        self
    }

    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = Some(width);
        self
    }

    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height);
        self
    }

    pub fn show_close_button(mut self, show: bool) -> Self {
        self.show_close_button = show;
        self
    }
}
