//! Search ranking shared by the command palette and the sidebar's thread search, ported from
//! upstream `packages/shared/src/paletteSearch.ts`. This module folds queries, scores command
//! terms and threads, and defines the match shape `rankSearchGroups` sorts by; field folding and
//! token matching live in `fields.rs`.
//!
//! A copy of `features/command-palette/src/search.rs` (features can't share code), so the
//! sidebar can rank with it; the palette should move onto this one.
//!
//! Deliberately left out, because rt3c has no data or surface for them yet: message search,
//! pull-request numbers and references, pick history, CJK word segmentation, and the match
//! hints that explain branch/project matches. The fixture is ASCII, so folding keeps upstream's
//! results on it. Scores are the same formulas, as `f64`.

mod fields;

use fields::*;

/// Filler words a phrase-style query may leave out of a name.
const FILLER_WORDS: &[&str] = &[
    "a", "an", "and", "for", "in", "of", "on", "the", "to", "with",
];
const WHOLE_WORD: f64 = 1.0;
/// The bonus for a field equal to the whole query lifts a whole word to this.
const WHOLE_NAME: f64 = 1.5;
const MID_WORD: f64 = 0.3;
const TYPO: f64 = 0.45;
/// Whole words typed together rank with typos and above mid-word hits.
const JOINED_WORDS: f64 = 0.6;
/// A query shorter than this may only match whole keywords.
const KEYWORD_QUERY_MIN_LENGTH: usize = 4;
/// A keyword match caps its group below a matching name.
const KEYWORD_QUALITY: f64 = 0.65;
/// A token this long may match inside a word (thread titles only).
const MID_WORD_QUERY_MIN_LENGTH: usize = 4;
/// A token shorter than this never earns the whole-word tier.
const PICK_PREFIX_MIN_LENGTH: usize = 3;
/// Both activity recency and open counts halve every two weeks.
const SEARCH_RECENCY_HALF_LIFE_MS: f64 = 14.0 * 24.0 * 60.0 * 60.0 * 1000.0;
const USE_BOOST_LIMIT: f64 = 2.5;
const REFERENCE_PREFIX_MIN: usize = 8;

/// One scored row. `has_ranges` is upstream's `match.primaryRanges.length > 0`: a match in
/// hidden keywords still ranks, but cannot lift its group above a name.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rank {
    pub score: f64,
    pub quality: f64,
    pub group_quality: Option<f64>,
    pub strong: bool,
    pub whole_words: bool,
    pub has_ranges: bool,
}

/// Server-stored open history, as far as usage ranking reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Opens {
    pub opened_at: i64,
    pub scored_at: Option<i64>,
    pub score: f64,
}

/// The searchable shape of a thread (`ThreadSearchSubject` upstream).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThreadSubject {
    pub id: String,
    pub title: String,
    pub branch: Option<String>,
    pub project_title: Option<String>,
    pub environment_label: Option<String>,
    /// Latest user activity, in epoch ms (`latestUserMessageAt ?? updatedAt` upstream).
    pub activity_at: Option<i64>,
    pub opens: Option<Opens>,
}

fn is_filler(token: &str) -> bool {
    FILLER_WORDS.contains(&token)
}

/// Lowercase and collapse whitespace, trimming quotes and spaces around a query.
pub fn fold_search_query(query: &str) -> String {
    let mut start = 0;
    let mut end = query.len();
    let quote_or_space =
        |c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '“' | '”' | '‘' | '’');
    while start < end {
        let c = query[start..].chars().next().expect("index is a boundary");
        if quote_or_space(c) {
            start += c.len_utf8();
        } else {
            break;
        }
    }
    while end > start {
        let c = query[..end]
            .chars()
            .next_back()
            .expect("index is a boundary");
        if quote_or_space(c) {
            end -= c.len_utf8();
        } else {
            break;
        }
    }
    let words: Vec<String> = query[start..end]
        .split_whitespace()
        .map(str::to_lowercase)
        .collect();
    let folded = words.join(" ");
    if folded.is_empty() {
        return folded;
    }
    // An exact query keeps straight double quotes around its words, so scoring sees it.
    let trimmed = query.trim();
    let exact = trimmed.chars().count() > 2 && trimmed.starts_with('"') && trimmed.ends_with('"');
    if exact {
        format!("\"{folded}\"")
    } else {
        folded
    }
}

/// Item names and keywords for a command row (`scoreSearchTerms` upstream).
pub fn score_search_terms(normalized_query: &str, terms: &[&str], typos: bool) -> Option<Rank> {
    let words = exact_phrase(normalized_query).unwrap_or(normalized_query);
    let meaningful: Vec<&str> = words.split(' ').filter(|token| !is_filler(token)).collect();
    let key = if meaningful.is_empty() {
        words.to_owned()
    } else {
        meaningful.join(" ")
    };
    let short = key.chars().count() < KEYWORD_QUERY_MIN_LENGTH;
    let fields: Vec<WeightedField> = terms
        .iter()
        .enumerate()
        .map(|(index, value)| {
            if index == 0 {
                WeightedField::plain(value, 1.0)
            } else {
                WeightedField {
                    value: (*value).to_owned(),
                    weight: if short { 0.8 } else { 0.6 },
                    whole_words: short,
                    keyword: true,
                    context: false,
                    mid_word: false,
                }
            }
        })
        .collect();
    let matched = match_search_fields(normalized_query, &fields, typos)?;
    let group_quality = if matched.has_ranges {
        None
    } else {
        Some(matched.quality.min(KEYWORD_QUALITY))
    };
    Some(Rank {
        score: matched.quality,
        quality: matched.quality,
        group_quality,
        strong: matched.strong,
        whole_words: matched.whole_words,
        has_ranges: matched.has_ranges,
    })
}

fn decay(age_ms: f64) -> f64 {
    2f64.powf(-age_ms.max(0.0) / SEARCH_RECENCY_HALF_LIFE_MS)
}

/// How much use lifts a thread: 1 for a stale, never-opened thread, up to 2.5.
fn thread_usage_boost(thread: &ThreadSubject, now: i64) -> f64 {
    let recency = thread
        .activity_at
        .map_or(0.0, |activity| decay((now - activity) as f64));
    let opens = thread.opens.map_or(0.0, |opens| {
        opens.score * decay((now - opens.scored_at.unwrap_or(opens.opened_at)) as f64)
    });
    (1.0 + recency + 0.5 * (1.0 + opens).log2()).min(USE_BOOST_LIMIT)
}

/// The worktree prefix most branches start with, hidden so "t3" does not match every thread.
fn searchable_branch(branch: &str) -> &str {
    branch
        .strip_prefix("t3code/")
        .or_else(|| branch.strip_prefix("t3/"))
        .unwrap_or(branch)
}

fn match_reference(normalized_query: &str, thread: &ThreadSubject) -> bool {
    if normalized_query.len() < REFERENCE_PREFIX_MIN {
        return false;
    }
    let anywhere = normalized_query.chars().any(|c| c.is_numeric());
    let matches = |reference: &str| {
        let folded = reference.to_lowercase();
        match folded.find(normalized_query) {
            Some(at) => {
                let end = at + normalized_query.len();
                let not_cut = !folded[end..].chars().next().is_some_and(|c| c.is_numeric());
                if anywhere { not_cut } else { at == 0 }
            }
            None => {
                if anywhere {
                    normalized_query.starts_with(&folded)
                        && !normalized_query[folded.len()..]
                            .chars()
                            .next()
                            .is_some_and(|c| c.is_numeric())
                } else {
                    false
                }
            }
        }
    };
    matches(&thread.id)
}

/// Whether a thread's secondary fields (branch, project, environment) explain every query
/// word: upstream keeps such a match and draws a hint saying where it matched.
fn secondary_fields_explain(field_query: &str, fields: &[WeightedField], typos: bool) -> bool {
    let candidates: Vec<&WeightedField> = fields.iter().skip(1).collect();
    if candidates.is_empty() {
        return false;
    }
    let prepared: Vec<SearchField> = candidates
        .iter()
        .map(|f| SearchField::new(&f.value))
        .collect();
    field_query
        .split(' ')
        .filter(|token| !token.is_empty())
        .all(|token| {
            prepared.iter().enumerate().any(|(index, field)| {
                let weighted = candidates[index];
                let Some(matched) =
                    match_token(field, token, typos && !weighted.keyword, false, false)
                else {
                    return false;
                };
                let minimum = if weighted.whole_words {
                    WHOLE_WORD
                } else if weighted.keyword {
                    0.7
                } else {
                    0.0
                };
                matched.score >= minimum
            })
        })
}

/// Scores a thread for a folded query, or null when it does not match (`scoreThreadSearch`).
pub fn score_thread_search(
    normalized_query: &str,
    thread: &ThreadSubject,
    now: i64,
    typos: bool,
) -> Option<Rank> {
    if normalized_query.is_empty() {
        return None;
    }
    let branch = thread
        .branch
        .as_deref()
        .filter(|branch| !branch.is_empty())
        .map(searchable_branch);
    let mut fields = vec![WeightedField {
        value: thread.title.clone(),
        weight: 1.0,
        whole_words: false,
        keyword: false,
        context: false,
        mid_word: true,
    }];
    if let Some(branch) = branch {
        fields.push(WeightedField::plain(branch, 0.6));
    }
    if let Some(project) = &thread.project_title {
        fields.push(WeightedField {
            context: true,
            ..WeightedField::plain(project, 0.25)
        });
    }
    if let Some(environment) = &thread.environment_label {
        fields.push(WeightedField {
            context: true,
            ..WeightedField::plain(environment, 0.25)
        });
    }
    let field_query = normalized_query.replace('#', "");
    let field_query = field_query
        .strip_prefix("pr ")
        .or_else(|| field_query.strip_prefix("pull "))
        .or_else(|| field_query.strip_prefix("pull request "))
        .unwrap_or(&field_query);
    let field_query = field_query.trim_start();
    let (matched, reference) = match match_search_fields(field_query, &fields, typos) {
        Some(matched) => (Some(matched), false),
        None => (
            match_reference(normalized_query, thread).then_some(FieldsMatch {
                quality: 0.6,
                whole_words: false,
                strong: true,
                has_ranges: false,
            }),
            true,
        ),
    };
    let matched = matched?;
    // A row whose title shows no match must say why; with several words, a match spread over
    // unrelated fields is a coincidence and is left out. We do not draw the hint itself yet.
    if !matched.has_ranges
        && !reference
        && field_query.contains(' ')
        && !secondary_fields_explain(field_query, &fields, typos)
    {
        return None;
    }
    let quality = matched.quality;
    Some(Rank {
        score: quality * thread_usage_boost(thread, now),
        quality,
        // A thread's whole title never lifts its group over a command or project of that name.
        group_quality: Some(quality.min(WHOLE_NAME - 0.01)),
        strong: matched.strong,
        whole_words: matched.whole_words,
        has_ranges: matched.has_ranges,
    })
}

/// Whole words and prefixes share a class, so "Compact" does not lift settings over "Compaction".
pub fn match_class(quality: f64) -> i32 {
    if quality >= WHOLE_NAME {
        3
    } else if quality >= 0.7 {
        2
    } else if quality >= 0.4 {
        1
    } else {
        0
    }
}

impl Rank {
    /// The quality its group ranks by: keyword-only and thread matches are capped.
    pub fn ranked_quality(&self) -> f64 {
        self.group_quality.unwrap_or(self.quality)
    }

    pub fn word_match(&self) -> i32 {
        match_class(self.quality).min(2)
    }

    pub fn whole_word(&self) -> i32 {
        i32::from(self.whole_words || self.quality >= WHOLE_WORD)
    }
}

#[cfg(test)]
mod tests;
