//! The providers (Codex, Claude, OpenCode...) the server can run, their models, and which model
//! a thread uses: what the composer's model picker shows.
//!
//! Upstream: `ProviderInstanceEntry` in `apps/web/src/providerInstances.ts` (built from the
//! server's `ServerProvider` snapshots), `ServerProviderModel` in
//! `packages/contracts/src/server.ts`, and the picker in `apps/web/src/components/chat/`
//! (`ProviderModelPicker.tsx`, `ModelPickerContent.tsx`, `ModelListRow.tsx`,
//! `ModelPickerSidebar.tsx`). Not modelled yet: sub-provider sections (fx's backends), model
//! traits (reasoning effort...), and the lock to the thread's provider once a thread has run.

use super::model_search::{SearchableModel, rank_model_search};

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProviderInstanceId(pub String);

/// A provider's health (`ServerProviderState`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProviderStatus {
    #[default]
    Ready,
    /// Usable with a problem (a late catalog, one backend signed out).
    Warning,
    Error,
    Disabled,
}

/// One model a provider offers (`ServerProviderModel`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderModel {
    /// Sent back in [`ModelSelection::model`].
    pub slug: String,
    pub name: String,
    /// The composer trigger prefers it ("Opus 5.5" for "Claude Opus 5.5").
    pub short_name: Option<String>,
    /// The backend it runs on, shown muted after the name (OpenCode's "Moonshot").
    pub sub_provider: Option<String>,
    /// `badge === "new"`: a "New" badge after the name.
    pub is_new: bool,
    /// An older model, listed under a collapsed "Legacy models" heading unless a favorite.
    pub legacy: bool,
    /// Can't be selected now: an "Unavailable" badge.
    pub unavailable: bool,
    /// The provider's default model, used when nothing is selected.
    pub default: bool,
    /// Starred by the user (the `favoriteModels` client setting).
    pub favorite: bool,
}

impl ProviderModel {
    /// The name a picker row shows (upstream `getDisplayModelName`): the name without a leading
    /// sub-provider qualifier ("Moonshot: Kimi K3" → "Kimi K3").
    pub fn display_name(&self) -> String {
        strip_leading_qualifier(&self.name, self.sub_provider.as_deref())
    }

    /// The name the composer trigger shows: the short name when there is one.
    pub fn trigger_name(&self) -> String {
        strip_leading_qualifier(
            self.short_name.as_deref().unwrap_or(&self.name),
            self.sub_provider.as_deref(),
        )
    }
}

/// Upstream `stripLeadingQualifier`: drops `qualifier` and a following `.`, `:`, `/`, `-` or
/// spaces from the start of `value`, ignoring case; keeps `value` if nothing would remain.
pub fn strip_leading_qualifier(value: &str, qualifier: Option<&str>) -> String {
    let Some(qualifier) = qualifier.map(str::trim).filter(|q| !q.is_empty()) else {
        return value.to_string();
    };
    let Some(head) = value.get(..qualifier.len()) else {
        return value.to_string();
    };
    if head.to_lowercase() != qualifier.to_lowercase() {
        return value.to_string();
    }
    let rest = &value[qualifier.len()..];
    let trimmed = rest.trim_start();
    let after = match trimmed.strip_prefix(['.', ':', '/', '-']) {
        Some(after) => after.trim_start(),
        // Without a separator, at least one space must follow the qualifier.
        None if trimmed.len() < rest.len() => trimmed,
        None => return value.to_string(),
    };
    let stripped = after.trim();
    if stripped.is_empty() {
        value.to_string()
    } else {
        stripped.to_string()
    }
}

/// One provider the server can run (upstream `ProviderInstanceEntry`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProviderInstance {
    pub id: ProviderInstanceId,
    /// The driver (`ProviderDriverKind`): `codex`, `claudeAgent`, `opencode`, `cursor`...
    /// Picks the provider's logo.
    pub driver: String,
    /// "Codex", "Claude", or the name the user gave a second instance.
    pub display_name: String,
    pub status: ProviderStatus,
    /// The server's note on its status (`snapshot.message`), for the unavailable tooltip.
    pub status_message: Option<String>,
    /// Turned on in settings. Disabled providers are not listed in the picker.
    pub enabled: bool,
    /// Its models can be picked now (upstream `isProviderInstancePickerReady`). The picker
    /// greys out a provider that is not, with [`ProviderInstance::unavailable_reason`] as its
    /// tooltip.
    pub ready: bool,
    /// Another instance shares its driver, so its logo carries a badge to tell them apart
    /// (upstream `shouldShowInstanceBadge`).
    pub show_instance_badge: bool,
    pub models: Vec<ProviderModel>,
}

impl ProviderInstance {
    pub fn model(&self, slug: &str) -> Option<&ProviderModel> {
        self.models.iter().find(|m| m.slug == slug)
    }

    /// The picker sidebar's tooltip for a provider that is not ready (upstream
    /// `describeUnavailableInstance`), or just its name when it is.
    pub fn unavailable_reason(&self) -> String {
        let label = &self.display_name;
        if self.status == ProviderStatus::Disabled || !self.enabled {
            return format!("{label}: Disabled in settings.");
        }
        if self.ready {
            return label.clone();
        }
        let state = match self.status {
            ProviderStatus::Error => "Unavailable.",
            ProviderStatus::Warning => "Limited.",
            _ => "Not ready.",
        };
        match self.status_message.as_deref().map(str::trim) {
            Some(message) if !message.is_empty() => format!("{label}: {state} {message}"),
            _ => format!("{label}: {state}"),
        }
    }
}

/// The model a thread runs (`ModelSelection`): a provider instance and one of its models.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ModelSelection {
    pub provider: ProviderInstanceId,
    /// [`ProviderModel::slug`].
    pub model: String,
}

/// A model in a picker list: `providers[provider].models[model]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ModelRef {
    pub provider: usize,
    pub model: usize,
}

impl ModelRef {
    pub fn get<'a>(
        &self,
        providers: &'a [ProviderInstance],
    ) -> Option<(&'a ProviderInstance, &'a ProviderModel)> {
        let provider = providers.get(self.provider)?;
        Some((provider, provider.models.get(self.model)?))
    }
}

/// Which list the picker shows: the starred models, or one provider's (the picker sidebar).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickerTab {
    Favorites,
    Provider(ProviderInstanceId),
}

/// The rows of the picker's model list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PickerList {
    pub models: Vec<ModelRef>,
    /// Legacy models of the provider tab, under a collapsed "Legacy models" heading. Empty for
    /// Favorites and while searching.
    pub legacy: Vec<ModelRef>,
}

/// The picker's list for `tab`, or, when `query` is not blank, every enabled provider's
/// models ranked against it (upstream `filteredModels` and `legacySection` in
/// `ModelPickerContent.tsx`). A provider tab lists its favorites first; Favorites lists the
/// starred models in provider order.
pub fn picker_list(providers: &[ProviderInstance], tab: &PickerTab, query: &str) -> PickerList {
    let all = providers
        .iter()
        .enumerate()
        .filter(|(_, p)| p.enabled)
        .flat_map(|(pi, p)| {
            (0..p.models.len()).map(move |mi| ModelRef {
                provider: pi,
                model: mi,
            })
        });
    let get = |r: &ModelRef| r.get(providers).expect("ref from these providers");
    if !query.trim().is_empty() {
        let models = rank_model_search(all, query, |r: &ModelRef| {
            let (p, m) = r.get(providers).expect("ref from these providers");
            SearchableModel {
                driver: &p.driver,
                provider_name: &p.display_name,
                name: &m.name,
                slug: Some(&m.slug),
                short_name: m.short_name.as_deref(),
                sub_provider: m.sub_provider.as_deref(),
                favorite: m.favorite,
            }
        });
        return PickerList {
            models,
            legacy: Vec::new(),
        };
    }
    match tab {
        PickerTab::Favorites => PickerList {
            models: all.filter(|r| get(r).1.favorite).collect(),
            legacy: Vec::new(),
        },
        PickerTab::Provider(id) => {
            let mut models: Vec<ModelRef> = all.filter(|r| &get(r).0.id == id).collect();
            // Favorites first, otherwise the provider's order (upstream `groupFavorites`).
            models.sort_by_key(|r| !get(r).1.favorite);
            let (legacy, models) = models
                .into_iter()
                .partition(|r| get(r).1.legacy && !get(r).1.favorite);
            PickerList { models, legacy }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_a_leading_qualifier() {
        let s = |v, q| strip_leading_qualifier(v, Some(q));
        assert_eq!(s("Moonshot: Kimi K3", "Moonshot"), "Kimi K3");
        assert_eq!(s("moonshot/kimi-k3", "Moonshot"), "kimi-k3");
        assert_eq!(s("Moonshot Kimi", "Moonshot"), "Kimi");
        assert_eq!(s("MoonshotKimi", "Moonshot"), "MoonshotKimi");
        assert_eq!(s("Moonshot", "Moonshot"), "Moonshot");
        assert_eq!(strip_leading_qualifier("Kimi", None), "Kimi");
    }

    fn model(slug: &str, favorite: bool, legacy: bool) -> ProviderModel {
        ProviderModel {
            slug: slug.into(),
            name: slug.into(),
            favorite,
            legacy,
            ..ProviderModel::default()
        }
    }

    fn providers() -> Vec<ProviderInstance> {
        let p = |id: &str, models| ProviderInstance {
            id: ProviderInstanceId(id.into()),
            driver: id.into(),
            display_name: id.into(),
            enabled: true,
            ready: true,
            models,
            ..ProviderInstance::default()
        };
        vec![
            p(
                "codex",
                vec![
                    model("a", false, false),
                    model("b", true, false),
                    model("old", false, true),
                    model("old-fav", true, true),
                ],
            ),
            p(
                "claude",
                vec![model("c", true, false), model("d", false, false)],
            ),
        ]
    }

    fn slugs(providers: &[ProviderInstance], refs: &[ModelRef]) -> Vec<String> {
        refs.iter()
            .map(|r| r.get(providers).unwrap().1.slug.clone())
            .collect()
    }

    #[test]
    fn provider_tab_lists_favorites_first_and_legacy_apart() {
        let ps = providers();
        let list = picker_list(
            &ps,
            &PickerTab::Provider(ProviderInstanceId("codex".into())),
            "",
        );
        assert_eq!(slugs(&ps, &list.models), ["b", "old-fav", "a"]);
        assert_eq!(slugs(&ps, &list.legacy), ["old"]);
    }

    #[test]
    fn favorites_tab_and_search() {
        let ps = providers();
        let list = picker_list(&ps, &PickerTab::Favorites, "");
        assert_eq!(slugs(&ps, &list.models), ["b", "old-fav", "c"]);
        let found = picker_list(&ps, &PickerTab::Favorites, "claude");
        assert_eq!(slugs(&ps, &found.models), ["c", "d"]);
    }

    #[test]
    fn unavailable_reason() {
        let mut p = providers().remove(0);
        assert_eq!(p.unavailable_reason(), "codex");
        p.ready = false;
        p.status = ProviderStatus::Error;
        p.status_message = Some("Sign in with `codex login`.".into());
        assert_eq!(
            p.unavailable_reason(),
            "codex: Unavailable. Sign in with `codex login`."
        );
    }
}
