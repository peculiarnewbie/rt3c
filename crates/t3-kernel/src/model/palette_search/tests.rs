//! The cases from upstream `packages/shared/src/paletteSearch.test.ts` that the command
//! palette relies on, in the same shapes as the Rust port.

use super::fields::{SearchField, match_token};
use super::*;

#[test]
fn folds_case_and_whitespace() {
    assert_eq!(fold_search_query("  New   Thread  "), "new thread");
    assert_eq!(
        fold_search_query("\"Fix the  sidebar\""),
        "\"fix the sidebar\""
    );
}

#[test]
fn finds_whole_words_prefixes_and_mid_word() {
    let field = SearchField::new("Clean up auth tokens");
    assert_eq!(
        match_token(&field, "auth", false, true, false)
            .unwrap()
            .score,
        WHOLE_WORD
    );
    let field = SearchField::new("Compaction prompt timing");
    let matched = match_token(&field, "comp", false, true, false).unwrap();
    assert!(matched.score > 0.7 && matched.score < 1.0);
    let field = SearchField::new("Fix oauth redirect");
    assert_eq!(
        match_token(&field, "auth", false, true, true)
            .unwrap()
            .score,
        MID_WORD
    );
    assert!(match_token(&field, "auth", false, true, false).is_none());
}

#[test]
fn finds_joined_words() {
    let field = SearchField::new("VS Code settings");
    assert_eq!(
        match_token(&field, "vscode", false, true, false)
            .unwrap()
            .score,
        JOINED_WORDS
    );
}

#[test]
fn forgives_one_typo_without_matching_numbers() {
    let field = SearchField::new("Keybindings");
    assert_eq!(
        match_token(&field, "keybindngs", true, true, false)
            .unwrap()
            .score,
        TYPO
    );
    let field = SearchField::new("Pull 12345");
    assert!(match_token(&field, "12346", true, true, false).is_none());
}

#[test]
fn an_exact_title_beats_a_prefix() {
    let exact = score_search_terms("lakebed", &["Lakebed"], false).unwrap();
    let prefix = score_search_terms("lakebed", &["Lakebed performance"], false).unwrap();
    assert!(exact.quality > prefix.quality);
}

#[test]
fn keyword_matches_cap_the_group_below_a_name() {
    let keyword = score_search_terms("pr", &["Open pull requests", "pr"], false).unwrap();
    let name = score_search_terms("pr", &["Project settings"], false).unwrap();
    assert!(keyword.group_quality.unwrap() < name.ranked_quality());
}

#[test]
fn a_thread_id_matches_without_outranking_a_title() {
    let titled = ThreadSubject {
        id: "thread-other-9999".into(),
        title: "Fix thread-alpha-1234 flakes".into(),
        activity_at: Some(1_000),
        ..ThreadSubject::default()
    };
    let by_id = ThreadSubject {
        id: "thread-alpha-1234".into(),
        title: "Unrelated work".into(),
        activity_at: Some(1_000),
        ..ThreadSubject::default()
    };
    let query = fold_search_query("  THREAD-ALPHA-1234  ");
    let titled = score_thread_search(&query, &titled, 1_000, false).unwrap();
    let by_id = score_thread_search(&query, &by_id, 1_000, false).unwrap();
    assert!(titled.quality > by_id.quality);
}
