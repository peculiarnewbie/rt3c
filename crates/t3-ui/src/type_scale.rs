//! Text styles matching the web app's Tailwind classes, size and line height together:
//! `text-xs` is 12/16, `text-sm` 14/20, `text-base` 16/24, `text-lg` 18/28 and `text-xl` 20/28
//! (`apps/web/src/index.css`). The two dense steps below `text-xs` are app tokens: `text-2xs` is
//! 11/16. Weights are separate constants, as Tailwind's `font-medium` is.

use rune::TextStyle;

/// `text-2xs`: code-block headers, badges and keyboard hints.
pub const TWO_XS: TextStyle = TextStyle::new(11.0, 400.0).lh(16.0);
/// `text-2xs font-medium`.
pub const TWO_XS_MEDIUM: TextStyle = TextStyle::new(11.0, 500.0).lh(16.0);
pub const XS: TextStyle = TextStyle::new(12.0, 400.0).lh(16.0);
pub const XS_MEDIUM: TextStyle = TextStyle::new(12.0, 500.0).lh(16.0);
pub const SM: TextStyle = TextStyle::new(14.0, 400.0).lh(20.0);
pub const SM_MEDIUM: TextStyle = TextStyle::new(14.0, 500.0).lh(20.0);
/// `text-sm font-medium tracking-tight` (`-0.025em`): the wordmark's "Code".
pub const SM_MEDIUM_TIGHT: TextStyle = SM_MEDIUM.tracking(-0.35);
/// `text-[13px] leading-[1.125rem]`: `Empty`'s compact description.
pub const SM_TIGHT: TextStyle = TextStyle::new(13.0, 400.0).lh(18.0);
/// `text-[13px] font-medium`: the thread details rows (`threadDetailsPanelStyles.ts`), on
/// [`SM_TIGHT`]'s line box.
pub const SM_TIGHT_MEDIUM: TextStyle = TextStyle::new(13.0, 500.0).lh(18.0);
pub const BASE: TextStyle = TextStyle::new(16.0, 400.0).lh(24.0);
/// `text-base font-semibold`.
pub const BASE_SEMIBOLD: TextStyle = TextStyle::new(16.0, 600.0).lh(24.0);
pub const LG: TextStyle = TextStyle::new(18.0, 400.0).lh(28.0);
/// `text-lg font-semibold`.
pub const LG_SEMIBOLD: TextStyle = TextStyle::new(18.0, 600.0).lh(28.0);
pub const XL: TextStyle = TextStyle::new(20.0, 400.0).lh(28.0);
/// `text-xl font-semibold`: dialog and empty-state titles.
pub const XL_SEMIBOLD: TextStyle = TextStyle::new(20.0, 600.0).lh(28.0);
/// `text-[1.0625rem] font-semibold leading-6`: `Empty`'s compact title.
pub const TITLE_MD: TextStyle = TextStyle::new(17.0, 600.0).lh(24.0);
/// `text-2xl sm:text-3xl font-semibold`: `Empty`'s hero title at desktop width.
pub const TITLE_HERO: TextStyle = TextStyle::new(30.0, 600.0).lh(36.0);
pub const TITLE: TextStyle = TextStyle::new(14.0, 600.0).lh(20.0);
/// `--font-size-code` (13 px) at `leading-snug` (1.375): chat code blocks.
pub const CODE: TextStyle = TextStyle::new(13.0, 400.0).lh(17.875).mono();
/// `text-[11px] leading-relaxed` in the mono family: tooltip code and dense paths.
pub const MONO_CAPTION: TextStyle = TextStyle::new(11.0, 400.0).lh(17.875).mono();
/// `ProjectMonogram`'s 8.25 px bold monogram on its 16 pt tile.
pub const MONOGRAM: TextStyle = TextStyle::new(8.25, 700.0).lh(10.0).mono();
