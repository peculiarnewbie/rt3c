//! The rows the picker shows, built with `t3-kernel`'s `picker_list` so search ranking, the
//! favorites-first order and the Legacy split stay exactly what K-001 provides.
//! Upstream: `filteredModels` and `visibleModels` in
//! `apps/web/src/components/chat/ModelPickerContent.tsx` at `UPSTREAM`, and `ModelListRow`'s
//! props.
//!
//! The upstream picker keeps the Legacy models of a provider under a "Show more" row that trails
//! the list; expanding it reveals the older models above the toggle. Sub-provider headings,
//! multi-select and provider setup notices are not ported (the kernel has no sub-provider
//! sections; the others are out of scope for this card).

use t3_kernel::{
    AppState, ModelRef, ModelSelection, PickerTab, ProviderInstance, ProviderInstanceId, ThreadId,
    picker_list,
};

use super::state::Open;

/// One model row's display data, copied out of the model for the row builder.
#[derive(Clone)]
pub struct ModelItem {
    pub selection: ModelSelection,
    pub driver: String,
    pub provider_name: String,
    /// `ProviderModel::display_name`.
    pub name: String,
    pub sub_provider: Option<String>,
    pub is_new: bool,
    pub unavailable: bool,
    pub favorite: bool,
    pub selected: bool,
    pub show_instance_badge: bool,
}

impl ModelItem {
    pub fn key(&self) -> String {
        format!(
            "composer/model-picker/model/{}/{}",
            self.selection.provider.0, self.selection.model
        )
    }
}

/// A row of the model list: a model, or the "Show more"/"Show less" toggle that trails a
/// provider tab with Legacy models.
#[derive(Clone)]
pub enum Row {
    Model(ModelItem),
    LegacyToggle {
        provider: ProviderInstanceId,
        expanded: bool,
    },
}

impl Row {
    pub fn key(&self) -> String {
        match self {
            Row::Model(item) => item.key(),
            Row::LegacyToggle { provider, .. } => {
                format!("composer/model-picker/legacy/{}", provider.0)
            }
        }
    }
}

/// Every row of the open picker's list. A search returns the ranked results flat, while a
/// provider tab keeps its Legacy models behind the toggle.
pub fn rows(s: &AppState, thread: &ThreadId, open: &Open) -> Vec<Row> {
    let active = s
        .model
        .selected_model(Some(thread))
        .map(|(provider, model)| ModelSelection {
            provider: provider.id.clone(),
            model: model.slug.clone(),
        });
    let list = picker_list(&s.model.providers, &open.tab, open.query_text());
    let mut rows: Vec<Row> = list
        .models
        .iter()
        .filter_map(|r| model_row(&s.model.providers, r, active.as_ref()))
        .map(Row::Model)
        .collect();

    let PickerTab::Provider(provider_id) = &open.tab else {
        return rows;
    };
    if open.legacy_expanded(provider_id) {
        rows.extend(
            list.legacy
                .iter()
                .filter_map(|r| model_row(&s.model.providers, r, active.as_ref()))
                .map(Row::Model),
        );
    }
    if !list.legacy.is_empty() {
        rows.push(Row::LegacyToggle {
            provider: provider_id.clone(),
            expanded: open.legacy_expanded(provider_id),
        });
    }
    rows
}

fn model_row(
    providers: &[ProviderInstance],
    r: &ModelRef,
    active: Option<&ModelSelection>,
) -> Option<ModelItem> {
    let (provider, model) = r.get(providers)?;
    let selection = ModelSelection {
        provider: provider.id.clone(),
        model: model.slug.clone(),
    };
    Some(ModelItem {
        selected: active == Some(&selection),
        selection,
        driver: provider.driver.clone(),
        provider_name: provider.display_name.clone(),
        name: model.display_name(),
        sub_provider: model.sub_provider.clone(),
        is_new: model.is_new,
        unavailable: model.unavailable,
        favorite: model.favorite,
        show_instance_badge: provider.show_instance_badge,
    })
}

/// The row the keyboard highlights: the stored one while it is still in the list, else the
/// first model (upstream's `autoHighlight`).
pub fn highlighted(rows: &[Row], stored: Option<&ModelSelection>) -> Option<ModelSelection> {
    if let Some(stored) = stored
        && rows
            .iter()
            .any(|row| matches!(row, Row::Model(item) if &item.selection == stored))
    {
        return Some(stored.clone());
    }
    rows.iter().find_map(|row| match row {
        Row::Model(item) => Some(item.selection.clone()),
        Row::LegacyToggle { .. } => None,
    })
}

/// Move the highlight `step` model rows, wrapping at both ends.
pub fn move_highlight(
    rows: &[Row],
    current: Option<&ModelSelection>,
    step: i32,
) -> Option<ModelSelection> {
    let models: Vec<&ModelSelection> = rows
        .iter()
        .filter_map(|row| match row {
            Row::Model(item) => Some(&item.selection),
            Row::LegacyToggle { .. } => None,
        })
        .collect();
    if models.is_empty() {
        return None;
    }
    let current = current
        .and_then(|current| models.iter().position(|selection| *selection == current))
        .unwrap_or(0);
    let len = models.len() as i32;
    let next = (current as i32 + step).rem_euclid(len) as usize;
    Some(models[next].clone())
}

/// The tab the picker opens on. Upstream prefers Favorites when it holds a model the picker can
/// pick, unless the thread's provider cannot be used here; a thread on a provider that is not
/// ready keeps that provider so its current model stays visible.
pub fn default_tab(s: &AppState, thread: &ThreadId) -> PickerTab {
    let active = s
        .model
        .selected_model(Some(thread))
        .map(|(provider, _)| provider);
    if let Some(provider) = active
        && !provider.ready
    {
        return PickerTab::Provider(provider.id.clone());
    }
    let has_favorite = s
        .model
        .providers
        .iter()
        .any(|provider| provider.enabled && provider.models.iter().any(|model| model.favorite));
    if has_favorite {
        return PickerTab::Favorites;
    }
    match active {
        Some(provider) => PickerTab::Provider(provider.id.clone()),
        None => PickerTab::Favorites,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(slug: &str) -> Row {
        Row::Model(ModelItem {
            selection: ModelSelection {
                provider: ProviderInstanceId("p".into()),
                model: slug.into(),
            },
            driver: "p".into(),
            provider_name: "P".into(),
            name: slug.into(),
            sub_provider: None,
            is_new: false,
            unavailable: false,
            favorite: false,
            selected: false,
            show_instance_badge: false,
        })
    }

    #[test]
    fn highlight_wraps_and_skips_the_legacy_toggle() {
        let rows = [
            item("a"),
            item("b"),
            Row::LegacyToggle {
                provider: ProviderInstanceId("p".into()),
                expanded: false,
            },
        ];
        let a = match &rows[0] {
            Row::Model(item) => item.selection.clone(),
            _ => unreachable!(),
        };
        assert_eq!(
            move_highlight(&rows, Some(&a), 1),
            Some(item_selection("b"))
        );
        assert_eq!(
            move_highlight(&rows, Some(&item_selection("b")), 1),
            Some(a.clone())
        );
        assert_eq!(
            move_highlight(&rows, Some(&a), -1),
            Some(item_selection("b"))
        );
        assert_eq!(move_highlight(&rows, None, 1), Some(item_selection("b")));
    }

    fn item_selection(slug: &str) -> ModelSelection {
        ModelSelection {
            provider: ProviderInstanceId("p".into()),
            model: slug.into(),
        }
    }
}
