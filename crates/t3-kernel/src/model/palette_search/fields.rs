//! Field folding and token matching for the palette search, ported from upstream
//! `packages/shared/src/paletteSearch.ts` (`SearchField`, `matchToken`, `matchJoinedWords`,
//! `matchSearchFields`). Constants and the query folding live in the parent module.

use super::*;

pub(super) fn exact_phrase(query: &str) -> Option<&str> {
    if query.chars().count() > 2 && query.starts_with('"') && query.ends_with('"') {
        Some(&query[1..query.len() - 1])
    } else {
        None
    }
}

fn fold_in_place(text: &str) -> String {
    text.to_lowercase()
}

fn is_word_start(before_previous: char, previous: char, character: char, next: char) -> bool {
    let after_apostrophe = matches!(previous, '\'' | '’') && before_previous.is_alphanumeric();
    character.is_alphanumeric()
        && !after_apostrophe
        && (previous == '\0'
            || !previous.is_alphanumeric()
            || (previous.is_lowercase() && character.is_uppercase())
            // The last capital of an acronym starts the next word: "JSONSchema".
            || (previous.is_uppercase() && character.is_uppercase() && next.is_lowercase())
            || previous.is_numeric() != character.is_numeric())
}

/// Case-folded text with a flag at every word start, aligned to byte offsets.
pub(super) struct SearchField {
    text: String,
    word_starts: Vec<bool>,
}

impl SearchField {
    pub(super) fn new(source: &str) -> Self {
        let text = fold_in_place(source);
        let mut word_starts = vec![false; text.len()];
        let mut before_previous = '\0';
        let mut previous = '\0';
        for (index, character) in text.char_indices() {
            let next = text[index + character.len_utf8()..]
                .chars()
                .next()
                .unwrap_or('\0');
            if is_word_start(before_previous, previous, character, next) {
                word_starts[index] = true;
            }
            before_previous = previous;
            previous = character;
        }
        Self { text, word_starts }
    }

    fn word_end(&self, index: usize) -> usize {
        let mut end = index + 1;
        while end < self.text.len() && !self.word_starts[end] {
            match self.text[end..].chars().next() {
                Some(character) if character.is_alphanumeric() => end += character.len_utf8(),
                _ => break,
            }
        }
        end
    }

    fn first_word_start(&self) -> Option<usize> {
        self.word_starts.iter().position(|&start| start)
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct TokenMatch {
    pub(super) score: f64,
}

fn char_count(text: &str) -> usize {
    text.chars().count()
}

fn tail(chars: &[char], from: usize) -> &[char] {
    chars.get(from..).unwrap_or(&[])
}

/// One substitution, insertion, deletion, or swap of neighbours; with `swap_only`, only a swap.
fn within_one_edit(left: &str, right: &str, swap_only: bool) -> bool {
    let left: Vec<char> = left.chars().collect();
    let right: Vec<char> = right.chars().collect();
    let longest = left.len().max(right.len());
    let shortest = left.len().min(right.len());
    if longest - shortest > usize::from(!swap_only) {
        return false;
    }
    let mut index = 0;
    while index < left.len() && index < right.len() && left[index] == right[index] {
        index += 1;
    }
    let rest_left = &left[index..];
    let rest_right = &right[index..];
    let swapped = rest_left.len() > 1
        && rest_right.len() > 1
        && rest_left[0] == rest_right[1]
        && rest_left[1] == rest_right[0]
        && tail(rest_left, 2) == tail(rest_right, 2);
    if swap_only {
        return swapped;
    }
    swapped
        || rest_left == rest_right
        || tail(rest_left, 1) == tail(rest_right, 1)
        || tail(rest_left, 1) == rest_right
        || rest_left == tail(rest_right, 1)
}

fn starts_alphanumeric(text: &str) -> bool {
    text.chars().next().is_some_and(char::is_alphanumeric)
}

pub(super) fn match_token(
    field: &SearchField,
    token: &str,
    typos: bool,
    is_primary: bool,
    mid_word: bool,
) -> Option<TokenMatch> {
    if token.is_empty() {
        return None;
    }
    let mut best: Option<TokenMatch> = None;
    let mut own_boundary: Option<bool> = None;
    for (index, _) in field.text.match_indices(token) {
        let own = *own_boundary.get_or_insert_with(|| !starts_alphanumeric(token));
        if field.word_starts[index] || own {
            let end = index + token.len();
            let whole = end >= field.text.len()
                || field.word_starts[end]
                || !field.text[end..]
                    .chars()
                    .next()
                    .is_some_and(char::is_alphanumeric);
            let mut run_end = end;
            while run_end < field.text.len() {
                match field.text[run_end..].chars().next() {
                    Some(character) if character.is_alphanumeric() => {
                        run_end += character.len_utf8()
                    }
                    _ => break,
                }
            }
            let score = if whole {
                WHOLE_WORD
            } else {
                0.7 + (0.2 * char_count(token) as f64) / (run_end - index) as f64
            };
            if best.is_none_or(|best| score > best.score) {
                best = Some(TokenMatch { score });
            }
            if score == WHOLE_WORD {
                return best;
            }
        } else if mid_word && char_count(token) >= MID_WORD_QUERY_MIN_LENGTH && best.is_none() {
            best = Some(TokenMatch { score: MID_WORD });
        }
    }
    if (best.is_none() || best.is_some_and(|best| best.score <= MID_WORD)) && is_primary {
        if let Some(joined) = match_joined_words(field, token) {
            return Some(joined);
        }
    }
    if best.is_some_and(|best| best.score > MID_WORD) || !typos || char_count(token) < 3 {
        return best;
    }
    // Numbers skip typos to keep pull requests distinct. Words with digits ("t3code") do not.
    if token.chars().any(char::is_alphabetic) {
        for (index, &starts) in field.word_starts.iter().enumerate() {
            if !starts {
                continue;
            }
            let first = field.text[index..]
                .chars()
                .next()
                .expect("index is a boundary");
            let token_first = token.chars().next().expect("token is not empty");
            let token_second = token.chars().nth(1);
            let first_letter_kept = first == token_first
                || (char_count(token) > 3
                    && Some(first) == token_second
                    && field.text[index + first.len_utf8()..].starts_with(token_first));
            if !first_letter_kept {
                continue;
            }
            let run_end = field.word_end(index);
            let word = &field.text[index..run_end];
            let short = char_count(token) <= 4;
            let lengths: [Option<usize>; 3] = if short {
                [Some(char_count(token)), Some(char_count(token) + 1), None]
            } else {
                [
                    Some(char_count(token)),
                    char_count(token).checked_sub(1),
                    Some(char_count(token) + 1),
                ]
            };
            for length in lengths.into_iter().flatten() {
                let prefix: String = word.chars().take(length).collect();
                if prefix.is_empty() {
                    continue;
                }
                if within_one_edit(token, &prefix, short && length == char_count(token)) {
                    return Some(TokenMatch { score: TYPO });
                }
            }
        }
    }
    best
}

/// Short words followed by a short prefix are noise inside a title ("inth" in "in thread").
/// Allow them at its start ("t3co"), before three letters ("gomod"), or a whole word.
fn match_joined_words(field: &SearchField, token: &str) -> Option<TokenMatch> {
    let first = token.chars().next()?;
    let mut search_from = 0;
    while let Some(offset) = field.text[search_from..].find(first) {
        let start = search_from + offset;
        search_from = start + first.len_utf8();
        if !field.word_starts[start] {
            continue;
        }
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut at = start;
        let mut rest = token;
        while !rest.is_empty() && at < field.text.len() {
            let end = field.word_end(at);
            if char_count(rest) <= end - at && field.text[at..].starts_with(rest) {
                runs.push((at, at + rest.len()));
                rest = "";
            } else if rest.starts_with(&field.text[at..end]) {
                runs.push((at, end));
                rest = &rest[end - at..];
                at = end;
                while at < field.text.len() && !field.word_starts[at] {
                    at += field.text[at..].chars().next().map_or(1, char::len_utf8);
                }
            } else {
                break;
            }
        }
        let Some(&(last_start, last_end)) = runs.last() else {
            continue;
        };
        if !rest.is_empty() || runs.len() < 2 {
            continue;
        }
        let allowed = last_end == field.word_end(last_start)
            || last_end - last_start >= 3
            || field.first_word_start() == Some(start)
            || runs[..runs.len() - 1]
                .iter()
                .all(|(run_start, run_end)| run_end - run_start >= 3);
        if allowed {
            return Some(TokenMatch {
                score: JOINED_WORDS,
            });
        }
    }
    None
}

#[derive(Clone, Debug)]
pub(super) struct WeightedField {
    pub(super) value: String,
    pub(super) weight: f64,
    pub(super) whole_words: bool,
    pub(super) keyword: bool,
    pub(super) context: bool,
    pub(super) mid_word: bool,
}

impl WeightedField {
    pub(super) fn plain(value: &str, weight: f64) -> Self {
        Self {
            value: value.to_owned(),
            weight,
            whole_words: false,
            keyword: false,
            context: false,
            mid_word: false,
        }
    }
}

/// What a field set matched: quality, tiers, and whether the first field showed it.
pub(super) struct FieldsMatch {
    pub(super) quality: f64,
    pub(super) whole_words: bool,
    pub(super) strong: bool,
    pub(super) has_ranges: bool,
}

fn query_tokens(normalized_query: &str) -> (Vec<&str>, bool) {
    let tokens: Vec<&str> = normalized_query
        .split(' ')
        .filter(|token| !token.is_empty())
        .collect();
    let filler_optional = tokens.iter().any(|token| !is_filler(token));
    (tokens, filler_optional)
}

/// `words` side by side in `field` as whole words, whatever whitespace is between them.
fn find_whole_phrase(field: &SearchField, words: &[&str]) -> Option<(usize, usize)> {
    if words.is_empty() {
        return None;
    }
    let phrase = words.join(" ");
    let own_boundary = !starts_alphanumeric(words[0]);
    for (start, _) in field.text.match_indices(&phrase) {
        if !field.word_starts[start] && !own_boundary {
            continue;
        }
        let end = start + phrase.len();
        let ends_word = end >= field.text.len()
            || field.word_starts[end]
            || !field.text[end..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric);
        if ends_word {
            return Some((start, end));
        }
    }
    None
}

fn match_exact_phrase(phrase: &str, fields: &[WeightedField]) -> Option<FieldsMatch> {
    let words: Vec<&str> = phrase.split(' ').filter(|word| !word.is_empty()).collect();
    if words.is_empty() {
        return None;
    }
    let mut best = 0.0_f64;
    let mut primary_range = None;
    for (position, weighted) in fields.iter().enumerate() {
        if weighted.value.is_empty() {
            continue;
        }
        let field = SearchField::new(&weighted.value);
        if let Some(range) = find_whole_phrase(&field, &words) {
            best = best.max(weighted.weight);
            if position == 0 {
                primary_range = Some(range);
            }
        }
    }
    if best == 0.0 {
        return None;
    }
    let whole_name = primary_range
        .is_some_and(|(start, end)| start == 0 && end == fold_in_place(&fields[0].value).len());
    let bonus = if whole_name {
        WHOLE_NAME - WHOLE_WORD
    } else if primary_range.is_some() && words.len() > 1 {
        0.25
    } else {
        0.0
    };
    Some(FieldsMatch {
        quality: best + bonus,
        whole_words: best >= WHOLE_WORD,
        strong: true,
        has_ranges: primary_range.is_some(),
    })
}

pub(super) fn match_search_fields(
    normalized_query: &str,
    fields: &[WeightedField],
    typos: bool,
) -> Option<FieldsMatch> {
    if normalized_query.is_empty() {
        return None;
    }
    if let Some(phrase) = exact_phrase(normalized_query) {
        return match_exact_phrase(phrase, fields);
    }
    let prepared: Vec<SearchField> = fields.iter().map(|f| SearchField::new(&f.value)).collect();
    let primary = fields
        .first()
        .filter(|field| !field.value.is_empty())
        .map(|_| 0usize);
    let (tokens, filler_optional) = query_tokens(normalized_query);
    if tokens.is_empty() {
        return None;
    }
    let mut has_ranges = false;
    let mut total = 0.0;
    let mut counted = 0usize;
    let mut not_whole = false;
    let mut strong = true;
    for token in tokens {
        let mut best = 0.0_f64;
        let mut best_primary = false;
        let mut at_word_start = false;
        for (index, weighted) in fields.iter().enumerate() {
            if weighted.value.is_empty() {
                continue;
            }
            let field = &prepared[index];
            if best >= weighted.weight && Some(index) != primary && at_word_start {
                continue;
            }
            let allow_typos = typos && !weighted.keyword;
            let Some(matched) = match_token(
                field,
                token,
                allow_typos,
                Some(index) == primary,
                weighted.mid_word,
            ) else {
                continue;
            };
            let minimum = if weighted.whole_words {
                WHOLE_WORD
            } else if weighted.keyword {
                0.7
            } else {
                0.0
            };
            if matched.score < minimum {
                continue;
            }
            if Some(index) == primary {
                best_primary = true;
            }
            if matched.score >= 0.7 && !weighted.context {
                at_word_start = true;
            }
            if matched.score * weighted.weight > best {
                best = matched.score * weighted.weight;
            }
        }
        if best == 0.0 {
            if filler_optional && is_filler(token) {
                continue;
            }
            return None;
        }
        strong &= at_word_start;
        if best_primary {
            has_ranges = true;
        }
        total += best;
        counted += 1;
        if is_filler(token) {
            not_whole |= !filler_optional;
        } else {
            not_whole |= char_count(token) < PICK_PREFIX_MIN_LENGTH || best < WHOLE_WORD;
        }
    }
    if counted == 0 {
        return None;
    }
    let mut quality = total / counted as f64;
    if let Some(index) = primary {
        let text = &prepared[index].text;
        if text == normalized_query {
            quality += WHOLE_NAME - WHOLE_WORD;
        } else if query_tokens(normalized_query).0.len() > 1 && text.contains(normalized_query) {
            quality += 0.25;
        }
    }
    Some(FieldsMatch {
        quality,
        whole_words: !not_whole,
        strong,
        has_ranges,
    })
}
