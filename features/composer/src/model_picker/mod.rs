//! The composer's provider and model picker. Upstream at `UPSTREAM`:
//! `apps/web/src/components/chat/ProviderModelPicker.tsx` (the trigger and popover),
//! `ModelPickerContent.tsx` (tabs, search and list), `ModelListRow.tsx` (one row) and
//! `ModelPickerSidebar.tsx` (the provider rail).
//!
//! Provider and model data, the Favorites/Provider tabs and the ranked search come from
//! `t3-kernel` (`Model::providers`, `picker_list`); this module only draws them and keeps the
//! picker's own open/tab/query/highlight state. Picking a model asks the app for
//! [`t3_kernel::Intent::SelectModel`]; starring one asks for
//! [`t3_kernel::Intent::ToggleFavoriteModel`]. The shell treats both as no-ops until the server
//! client lands, which is fine for this card.

mod icons;
mod popup;
mod rows;
mod sidebar;
mod state;
mod trigger;

use rune::{Color, TextEdit};
use t3_kernel::{AppState, PickerTab, ProviderInstanceId, ThreadId};
use t3_ui::Palette;
use t3_ui::palette::over;

pub(crate) use popup::popup;
pub(crate) use state::State;
pub(crate) use trigger::trigger;

/// `bg-muted/<alpha>` flattened onto the popover. In dark `--muted` is white at 3%, and the
/// opaque [`Palette::muted`] is that mix over the black page — diluting it over the lighter
/// popover would darken the panel instead of lifting it. Flatten the token's own white 3%
/// instead.
// TODO(t3-ui): a per-surface `muted/<alpha>` overlay token; this restates the dark token's 3%.
pub(crate) fn muted_over(p: &Palette, alpha: f32) -> Color {
    if p.bg == Color::BLACK {
        over(p.popover, Color::WHITE, 0.03 * alpha)
    } else {
        over(p.popover, p.muted, alpha)
    }
}

/// Open the picker for a scene on `tab` (or the tab a fresh open would choose).
pub(crate) fn show(s: &mut AppState, thread: &ThreadId, tab: Option<PickerTab>) {
    let tab = tab.unwrap_or_else(|| rows::default_tab(s, thread));
    s.slots.get_mut::<State>().show(tab);
}

/// Set the open picker's search text, as typing would.
pub(crate) fn set_query(s: &mut AppState, query: &str) {
    if let Some(open) = s.slots.get_mut::<State>().open_mut() {
        open.query = TextEdit::new(query);
        open.highlighted = None;
    }
}

/// Expand a provider tab's Legacy models.
pub(crate) fn expand_legacy(s: &mut AppState, provider: &str) {
    if let Some(open) = s.slots.get_mut::<State>().open_mut() {
        open.expanded_legacy
            .insert(ProviderInstanceId(provider.into()));
        open.highlighted = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Key, KeyEvent, Mods, Runtime};
    use t3_kernel::{Intent, ModelSelection, Route, fixture};

    fn composer() -> AppState {
        let mut s = composer_closed();
        let id = ThreadId("t-1".into());
        show(&mut s, &id, None);
        s
    }

    fn composer_closed() -> AppState {
        AppState {
            model: fixture::sample_model(),
            route: Route::Thread(ThreadId("t-1".into())),
            dark: true,
            ..AppState::default()
        }
    }

    fn test_view(s: &AppState, cx: &mut rune::Cx<AppState>) -> rune::El {
        crate::view(s, cx).unwrap_or_else(|| rune::col().key("test-root").w_full().h_full())
    }

    fn settle(rt: &mut Runtime<AppState>) {
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
    }

    fn press(rt: &mut Runtime<AppState>, key: Key) {
        rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        settle(rt);
    }

    #[test]
    fn the_trigger_opens_the_picker_with_the_search_focused() {
        let mut rt = Runtime::new(
            composer_closed(),
            test_view,
            (1280.0, 800.0),
            Env::new(true, 1.0),
        );
        settle(&mut rt);
        let (rect, _) = rt
            .presented(super::trigger::ANCHOR)
            .expect("the footer trigger");
        let (x, y) = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(&mut rt);
        assert!(rt.state.slots.get::<State>().expect("state").is_open());
        assert_eq!(
            rt.presented_focus_key(),
            Some("composer/model-picker-search")
        );
    }

    #[test]
    fn typing_filters_and_enter_picks_the_first_match() {
        let mut rt = Runtime::new(composer(), test_view, (1280.0, 800.0), Env::new(true, 1.0));
        settle(&mut rt);
        for letter in "sonnet".chars() {
            press(&mut rt, Key::Text(letter.to_string()));
        }
        assert_eq!(
            rt.state
                .slots
                .get::<State>()
                .expect("picker state")
                .open()
                .expect("popup open")
                .query_text(),
            "sonnet"
        );
        press(&mut rt, Key::Enter);
        assert!(
            rt.state.intents.contains(&Intent::SelectModel {
                thread: Some(ThreadId("t-1".into())),
                selection: ModelSelection {
                    provider: ProviderInstanceId("claudeAgent".into()),
                    model: "claude-sonnet-5-5".into(),
                },
            }),
            "Enter asks for the highlighted model: {:?}",
            rt.state.intents
        );
        assert!(!rt.state.slots.get::<State>().expect("state").is_open());
    }

    #[test]
    fn escape_closes_the_picker() {
        let mut rt = Runtime::new(composer(), test_view, (1280.0, 800.0), Env::new(true, 1.0));
        settle(&mut rt);
        press(&mut rt, Key::Escape);
        assert!(!rt.state.slots.get::<State>().expect("state").is_open());
    }

    #[test]
    fn clicking_a_model_row_picks_it_and_closes() {
        let mut rt = Runtime::new(composer(), test_view, (1280.0, 800.0), Env::new(true, 1.0));
        settle(&mut rt);
        let (rect, _) = rt
            .presented("composer/model-picker/model/claudeAgent/claude-opus-5-5")
            .expect("the selected model's row");
        let (x, y) = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(&mut rt);
        assert!(
            rt.state.intents.contains(&Intent::SelectModel {
                thread: Some(ThreadId("t-1".into())),
                selection: ModelSelection {
                    provider: ProviderInstanceId("claudeAgent".into()),
                    model: "claude-opus-5-5".into(),
                },
            }),
            "the click picks its row's model: {:?}",
            rt.state.intents
        );
        assert!(!rt.state.slots.get::<State>().expect("state").is_open());
    }

    #[test]
    fn the_favorite_star_stars_without_picking_the_model() {
        let mut rt = Runtime::new(composer(), test_view, (1280.0, 800.0), Env::new(true, 1.0));
        settle(&mut rt);
        let (rect, _) = rt
            .presented("composer/model-picker-row-favorite")
            .expect("the highlighted row's star is drawn");
        let (x, y) = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(&mut rt);
        assert!(
            matches!(
                rt.state.intents.as_slice(),
                [Intent::ToggleFavoriteModel(_)]
            ),
            "the star only stars: {:?}",
            rt.state.intents
        );
        assert!(rt.state.slots.get::<State>().expect("state").is_open());
    }
}
