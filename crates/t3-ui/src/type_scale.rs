//! Text styles matching the web app's Tailwind classes (`text-xs` is 12 px, `text-sm` 14 px).

use rune::TextStyle;

pub const XS: TextStyle = TextStyle::new(12.0, 400.0);
pub const XS_MEDIUM: TextStyle = TextStyle::new(12.0, 500.0);
pub const SM: TextStyle = TextStyle::new(14.0, 400.0);
pub const SM_MEDIUM: TextStyle = TextStyle::new(14.0, 500.0);
pub const BASE: TextStyle = TextStyle::new(16.0, 400.0);
pub const TITLE: TextStyle = TextStyle::new(14.0, 600.0);
