//! Ranking models against the picker's search box.
//!
//! Upstream: `packages/client-runtime/src/modelSearch.ts` over `scoreQueryMatch` in
//! `packages/shared/src/searchRanking.ts`. Lower scores rank first; `None` means no match.
//! Positions count chars where upstream counts UTF-16 units; they differ only for astral
//! characters, which model names do not use.

/// What search reads of a model (upstream `ModelPickerSearchableModel`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchableModel<'a> {
    pub driver: &'a str,
    pub provider_name: &'a str,
    pub name: &'a str,
    pub slug: Option<&'a str>,
    pub short_name: Option<&'a str>,
    pub sub_provider: Option<&'a str>,
    pub favorite: bool,
}

const FAVORITE_SCORE_BOOST: i64 = 24;
const EXACT_NAME_SCORE: i64 = -1000;

/// Upstream `normalizeSearchQuery`: trimmed and lowercased.
fn normalize(input: &str) -> String {
    input.trim().to_lowercase()
}

/// Upstream `scoreSubsequenceMatch` with `ignorePosition`.
fn subsequence_score(value: &str, query: &str) -> Option<i64> {
    let query: Vec<char> = query.chars().collect();
    if query.is_empty() {
        return Some(0);
    }
    let mut q = 0;
    let mut first: Option<usize> = None;
    let mut previous: Option<usize> = None;
    let mut gaps = 0i64;
    for (i, c) in value.chars().enumerate() {
        if c != query[q] {
            continue;
        }
        first.get_or_insert(i);
        if let Some(p) = previous {
            gaps += (i - p - 1) as i64;
        }
        previous = Some(i);
        q += 1;
        if q == query.len() {
            let span = (i - first.unwrap_or(i) + 1) as i64 - query.len() as i64;
            return Some(gaps * 3 + span);
        }
    }
    None
}

/// Upstream `scoreQueryMatch` as the model picker calls it: `ignorePosition`, boundaries at
/// space, `-`, `_` and `/`, and a fuzzy match only for tokens of three or more characters.
fn token_score(field: &str, token: &str, base: i64) -> Option<i64> {
    if field.is_empty() || token.is_empty() {
        return None;
    }
    if field == token {
        return Some(base);
    }
    if field.starts_with(token) {
        return Some(base + 2);
    }
    if [" ", "-", "_", "/"]
        .iter()
        .any(|marker| field.contains(&format!("{marker}{token}")))
    {
        return Some(base + 4);
    }
    if field.contains(token) {
        return Some(base + 6);
    }
    if token.chars().count() >= 3 {
        return subsequence_score(field, token).map(|s| base + 100 + s);
    }
    None
}

fn collapse_spaces(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Upstream `scoreModelPickerSearch`.
pub fn score_model_search(model: &SearchableModel, query: &str) -> Option<i64> {
    let normalized = normalize(query);
    let tokens: Vec<&str> = normalized.split_whitespace().collect();
    if tokens.is_empty() {
        return Some(0);
    }
    let joined = tokens.join(" ");
    if joined == collapse_spaces(&normalize(model.name))
        || joined == collapse_spaces(&normalize(model.short_name.unwrap_or("")))
    {
        return Some(EXACT_NAME_SCORE);
    }
    let search_text = normalize(
        &[
            Some(model.name),
            model.short_name,
            model.sub_provider,
            Some(model.driver),
            Some(model.provider_name),
        ]
        .into_iter()
        .flatten()
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join(" "),
    );
    let mut fields = vec![normalize(model.name)];
    fields.extend(model.short_name.map(normalize));
    fields.extend(model.sub_provider.map(normalize));
    fields.push(normalize(model.driver));
    fields.push(normalize(model.provider_name));
    fields.push(search_text);
    fields.extend(model.slug.map(normalize));

    let mut score = 0;
    for token in tokens {
        score += fields
            .iter()
            .enumerate()
            .filter_map(|(i, field)| token_score(field, token, i as i64 * 10))
            .min()?;
    }
    Some(if model.favorite {
        score - FAVORITE_SCORE_BOOST
    } else {
        score
    })
}

/// Upstream `rankModelPickerSearch`: the items that match, best first; ties keep favorites
/// first, then the given order.
pub fn rank_model_search<'s, T>(
    items: impl IntoIterator<Item = T>,
    query: &str,
    searchable: impl Fn(&T) -> SearchableModel<'s>,
) -> Vec<T> {
    let mut ranked: Vec<(i64, bool, usize, T)> = Vec::new();
    for (order, item) in items.into_iter().enumerate() {
        let s = searchable(&item);
        if let Some(score) = score_model_search(&s, query) {
            let favorite = s.favorite;
            ranked.push((score, favorite, order, item));
        }
    }
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
    ranked.into_iter().map(|(_, _, _, item)| item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m<'a>(driver: &'a str, provider: &'a str, name: &'a str) -> SearchableModel<'a> {
        SearchableModel {
            driver,
            provider_name: provider,
            name,
            ..SearchableModel::default()
        }
    }

    #[test]
    fn exact_tokens_rank_ahead_of_fuzzy() {
        let model = SearchableModel {
            sub_provider: Some("GitHub Copilot"),
            ..m("opencode", "opencode", "Claude Opus 4.7")
        };
        let exact = score_model_search(&model, "copilot opus").unwrap();
        let fuzzy = score_model_search(&model, "coplt op").unwrap();
        assert!(exact < fuzzy);
    }

    #[test]
    fn favorite_boost_does_not_beat_better_text() {
        let favorite = SearchableModel {
            favorite: true,
            ..m("claudeAgent", "Claude", "Claude Opus 4.7")
        };
        let exact = m("cursor", "Cursor", "Opus 4.7");
        assert!(
            score_model_search(&exact, "opus 4.7").unwrap()
                < score_model_search(&favorite, "opus 4.7").unwrap()
        );
    }

    fn catalog() -> Vec<SearchableModel<'static>> {
        let family = |driver: &'static str, provider: &'static str, names: &[&'static str]| {
            names
                .iter()
                .map(|&name| m(driver, provider, name))
                .collect::<Vec<_>>()
        };
        let mut all = family(
            "claudeAgent",
            "Claude",
            &[
                "Claude Opus 5.5",
                "Claude Sonnet 5.5",
                "Claude Fable 5.1",
                "Claude Fable 5",
                "Claude Opus 5",
                "Claude Opus 4.8",
                "Claude Opus 4.7",
                "Claude Opus 4.6",
                "Claude Opus 4.5",
                "Claude Sonnet 5",
                "Claude Sonnet 4.6",
                "Claude Haiku 5.5",
                "Claude Haiku 4.5",
            ],
        );
        all.extend(family(
            "codex",
            "Codex",
            &[
                "GPT-6.1 Sol",
                "GPT-6 Astra",
                "GPT-6 Luna",
                "GPT-6 Sol",
                "GPT-5.6 Sol",
                "GPT-5.6 Terra",
                "GPT-5.6 Luna",
                "GPT-5.5",
            ],
        ));
        all.extend(family(
            "grok",
            "Grok",
            &["Grok 4.7", "Grok 4.6", "Grok 4.5"],
        ));
        all.extend(family(
            "antigravity",
            "Antigravity",
            &[
                "Gemini 3.8 Flash (High)",
                "Gemini 3.8 Flash (Medium)",
                "Gemini 3.8 Flash (Low)",
                "Gemini 3.7 Flash (High)",
                "Gemini 3.7 Flash (Medium)",
                "Gemini 3.7 Flash (Low)",
                "Gemini 3.6 Flash (High)",
                "Gemini 3.6 Flash (Medium)",
                "Gemini 3.6 Flash (Low)",
                "Gemini 3.1 Pro (High)",
                "Gemini 3.1 Pro (Low)",
            ],
        ));
        for name in ["Kimi K3", "Kimi K2.5", "Kimi K2"] {
            all.push(SearchableModel {
                sub_provider: Some("Moonshot"),
                ..m("opencode", "OpenCode", name)
            });
        }
        all.push(SearchableModel {
            slug: Some("opencode-go/deepseek-v4.1-flash"),
            sub_provider: Some("OpenCode Go"),
            ..m("opencode", "OpenCode", "DeepSeek V4.1 Flash 1017")
        });
        all
    }

    fn search(query: &str, models: Vec<SearchableModel<'static>>) -> Vec<&'static str> {
        rank_model_search(models, query, |model| model.clone())
            .into_iter()
            .map(|model| model.name)
            .collect()
    }

    #[test]
    fn newest_first_when_a_version_narrows_the_family() {
        assert_eq!(
            search("opus 4", catalog()),
            [
                "Claude Opus 4.8",
                "Claude Opus 4.7",
                "Claude Opus 4.6",
                "Claude Opus 4.5"
            ]
        );
        assert_eq!(
            search("opus 5", catalog()),
            ["Claude Opus 5.5", "Claude Opus 5", "Claude Opus 4.5"]
        );
        assert_eq!(search("opus 5.", catalog()), ["Claude Opus 5.5"]);
    }

    #[test]
    fn exact_name_above_newer_models_that_extend_it() {
        assert_eq!(
            search("gpt-6 sol", catalog())[..2],
            ["GPT-6 Sol", "GPT-6.1 Sol"]
        );
        assert_eq!(
            search("claude opus 5", catalog())[..2],
            ["Claude Opus 5", "Claude Opus 5.5"]
        );
        assert_eq!(search("Grok 4.6", catalog())[0], "Grok 4.6");
    }

    #[test]
    fn matches_the_provider_when_the_name_does_not() {
        assert_eq!(
            search("moonshot", catalog()),
            ["Kimi K3", "Kimi K2.5", "Kimi K2"]
        );
    }

    #[test]
    fn finds_a_model_by_its_full_or_bare_id() {
        assert_eq!(
            search("opencode-go/deepseek-v4.1-flash", catalog()),
            ["DeepSeek V4.1 Flash 1017"]
        );
        assert_eq!(
            search("deepseek-v4.1-flash", catalog()),
            ["DeepSeek V4.1 Flash 1017"]
        );
    }

    #[test]
    fn favorite_above_newer_models_in_the_family() {
        let models = catalog()
            .into_iter()
            .map(|model| SearchableModel {
                favorite: model.name == "Claude Opus 4.5",
                ..model
            })
            .collect();
        assert_eq!(
            search("opus", models)[..3],
            ["Claude Opus 4.5", "Claude Opus 5.5", "Claude Opus 5"]
        );
    }
}
