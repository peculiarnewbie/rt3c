//! The picker's own UI state. Upstream `apps/web/src/components/chat/ProviderModelPicker.tsx`
//! (open state) and `ModelPickerContent.tsx` (`searchQuery`, `selectedInstanceId`,
//! `expandedLegacyInstances`) at `UPSTREAM`.
//!
//! Upstream unmounts `ModelPickerContent` when the popover closes, so a reopen starts from an
//! empty search and the default tab. [`State::open`] does the same by replacing the whole open
//! record; closing drops it.

use std::collections::HashSet;

use rune::TextEdit;
use t3_kernel::{ModelSelection, PickerTab, ProviderInstanceId};

/// What the composer's model picker is doing: closed, or open on one tab with a search query.
#[derive(Default)]
pub struct State {
    open: Option<Open>,
}

/// The open popup: the tab whose models it lists (or Favorites), the search field, the keyboard
/// highlight, and which provider tabs have their Legacy models expanded.
pub struct Open {
    pub tab: PickerTab,
    pub query: TextEdit,
    pub highlighted: Option<ModelSelection>,
    pub expanded_legacy: HashSet<ProviderInstanceId>,
}

impl State {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn open(&self) -> Option<&Open> {
        self.open.as_ref()
    }

    pub fn open_mut(&mut self) -> Option<&mut Open> {
        self.open.as_mut()
    }

    /// Show the popup on `tab`, resetting the search and highlight as a fresh mount would.
    pub fn show(&mut self, tab: PickerTab) {
        self.open = Some(Open {
            tab,
            query: TextEdit::default(),
            highlighted: None,
            expanded_legacy: HashSet::new(),
        });
    }

    pub fn close(&mut self) {
        self.open = None;
    }
}

impl Open {
    pub fn query_text(&self) -> &str {
        &self.query.text
    }

    pub fn is_searching(&self) -> bool {
        !self.query_text().trim().is_empty()
    }

    pub fn legacy_expanded(&self, provider: &ProviderInstanceId) -> bool {
        self.expanded_legacy.contains(provider)
    }

    pub fn toggle_legacy(&mut self, provider: &ProviderInstanceId) {
        if !self.expanded_legacy.remove(provider) {
            self.expanded_legacy.insert(provider.clone());
        }
    }
}
