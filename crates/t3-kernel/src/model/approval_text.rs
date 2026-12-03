//! Approval text as it will run: characters a screen would not draw are shown by name, and text
//! too long to show is cut in the middle so its end is always visible.
//!
//! Upstream: `approvalTextParts` in `packages/client-runtime/src/state/threadRequests.ts`, drawn
//! by `apps/web/src/components/chat/ApprovalText.tsx`. Lengths are UTF-16 code units, as there,
//! so the limits and the "N characters are not shown" count match the web app. The Unicode
//! property sets upstream's regular expressions use are written out in `unicode_sets.rs`.

use super::unicode_sets::{is_default_ignorable, is_format, is_picture_emoji, is_skin_tone_base};

/// A run of plain text, or of named characters (`named`), as one element of the box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalTextPart {
    pub text: String,
    /// `text` names characters a screen would not draw ("\r", "U+202E"). Upstream draws it on
    /// a warning-tinted background.
    pub named: bool,
}

/// Upstream `ApprovalTextLimit`; all lengths in UTF-16 units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApprovalTextLimit {
    /// Text shown at most, its beginning and its end together.
    pub length: usize,
    /// Runs of named characters shown at most in the beginning.
    pub named_runs: usize,
    /// The end of a cut text shown at most.
    pub tail_length: usize,
    /// Runs of named characters shown at most in the end.
    pub tail_named_runs: usize,
}

/// Upstream `APPROVAL_TEXT_LIMIT`.
pub const APPROVAL_TEXT_LIMIT: ApprovalTextLimit = ApprovalTextLimit {
    length: 100_000,
    named_runs: 2_000,
    tail_length: 4_000,
    tail_named_runs: 200,
};

/// Upstream `ApprovalTextScan`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ApprovalTextScan {
    /// The text, or its shown beginning when it is cut.
    pub parts: Vec<ApprovalTextPart>,
    /// The shown end of a cut text; empty when the text is whole. Upstream draws it in a second
    /// box under "… N characters in the middle are not shown. The text ends with:".
    pub tail: Vec<ApprovalTextPart>,
    /// UTF-16 units of the text `parts` covers.
    pub shown_length: usize,
    /// UTF-16 units left out between the beginning and the end; 0 when not cut.
    pub hidden_length: usize,
    /// UTF-16 units of the whole text.
    pub length: usize,
}

const JOINER: char = '\u{200D}';
const TEXT_SELECTOR: char = '\u{FE0E}';
const EMOJI_SELECTOR: char = '\u{FE0F}';
const KEYCAP: char = '\u{20E3}';

/// Control, format, separator and ignorable characters; a line feed and a tab draw as themselves.
fn is_undrawn(c: char) -> bool {
    let cp = c as u32;
    matches!(cp, 0x00..=0x08 | 0x0B..=0x1F | 0x7F..=0x9F | 0x2028 | 0x2029)
        || is_format(cp)
        || is_default_ignorable(cp)
}

fn name_of(c: char) -> String {
    match c {
        '\r' => "\\r".into(),
        '\u{8}' => "\\b".into(),
        '\u{1B}' => "\\e".into(),
        _ => format!("U+{:04X}", c as u32),
    }
}

fn is_skin_tone(c: char) -> bool {
    ('\u{1F3FB}'..='\u{1F3FF}').contains(&c)
}

/// An emoji that is not a skin tone, which only colours the emoji before it.
fn is_picture(c: Option<char>) -> bool {
    c.is_some_and(|c| !is_skin_tone(c) && is_picture_emoji(c as u32))
}

/// A digit, `#` or `*`.
fn is_keycap_base(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_digit() || c == '#' || c == '*')
}

/// Whether the undrawn character at `k` is part of an emoji: a joiner directly between two
/// emoji, or a presentation selector directly after an emoji or in a keycap.
fn is_inside_emoji(chars: &[char], k: usize) -> bool {
    let c = chars[k];
    if c != JOINER && c != EMOJI_SELECTOR && c != TEXT_SELECTOR {
        return false;
    }
    let before = k.checked_sub(1).map(|i| chars[i]);
    let after = chars.get(k + 1).copied();
    if c != JOINER {
        return is_picture(before)
            || (c == EMOJI_SELECTOR && is_keycap_base(before) && after == Some(KEYCAP));
    }
    if !is_picture(after) {
        return false;
    }
    if is_picture(before) {
        return true;
    }
    // The emoji before the joiner may end in its emoji selector or its skin tone.
    let base = k.checked_sub(2).map(|i| chars[i]);
    if before == Some(EMOJI_SELECTOR) {
        return is_picture(base);
    }
    before.is_some_and(is_skin_tone) && base.is_some_and(|b| is_skin_tone_base(b as u32))
}

fn units(chars: &[char]) -> usize {
    chars.iter().map(|c| c.len_utf16()).sum()
}

struct Scan {
    parts: Vec<ApprovalTextPart>,
    /// Where each part starts, in UTF-16 units from the start of the scanned text.
    starts: Vec<usize>,
    /// Where the parts stop, in UTF-16 units.
    stop: usize,
}

/// `shown` in parts, each undrawn character replaced by its name, up to `named_runs` runs.
fn scan(shown: &[char], named_runs: usize) -> Scan {
    let mut parts = Vec::new();
    let mut starts = Vec::new();
    let plain = |from: usize, to: usize| ApprovalTextPart {
        text: shown[from..to].iter().collect(),
        named: false,
    };
    // Positions are kept both as char indices (`_k`) and UTF-16 offsets (`_u`).
    let (mut stop_k, mut stop_u) = (shown.len(), units(shown));
    let (mut end_k, mut end_u) = (0, 0);
    let mut names = String::new();
    let mut names_start = 0;
    let mut runs = 0;
    let mut at_u = 0;
    for (k, &c) in shown.iter().enumerate() {
        let here_u = at_u;
        at_u += c.len_utf16();
        if !is_undrawn(c) || is_inside_emoji(shown, k) {
            continue;
        }
        if here_u > end_u || names.is_empty() {
            if runs == named_runs {
                (stop_k, stop_u) = (k, here_u);
                break;
            }
            if !names.is_empty() {
                parts.push(ApprovalTextPart {
                    text: std::mem::take(&mut names),
                    named: true,
                });
                starts.push(names_start);
            }
            if here_u > end_u {
                parts.push(plain(end_k, k));
                starts.push(end_u);
            }
            names_start = here_u;
            runs += 1;
        }
        names.push_str(&name_of(c));
        (end_k, end_u) = (k + 1, at_u);
    }
    if !names.is_empty() {
        parts.push(ApprovalTextPart {
            text: names,
            named: true,
        });
        starts.push(names_start);
    }
    if end_u < stop_u {
        parts.push(plain(end_k, stop_k));
        starts.push(end_u);
    }
    Scan {
        parts,
        starts,
        stop: stop_u,
    }
}

/// The char index at UTF-16 offset `u`, moved back (`floor`) or forward off a split code point.
fn char_index(chars: &[char], u: usize, floor: bool) -> usize {
    let mut at = 0;
    for (k, c) in chars.iter().enumerate() {
        if at == u {
            return k;
        }
        let next = at + c.len_utf16();
        if next > u {
            return if floor { k } else { k + 1 };
        }
        at = next;
    }
    chars.len()
}

/// Approval text in parts with undrawn characters named. Text past `limit` is cut in the middle:
/// `parts` is its beginning and `tail` its end. A cut never falls inside a code point.
pub fn approval_text_parts(text: &str, limit: ApprovalTextLimit) -> ApprovalTextScan {
    let chars: Vec<char> = text.chars().collect();
    let length = units(&chars);
    let tail_length = limit.tail_length.min(limit.length);
    let head_end = if length > limit.length {
        limit.length.saturating_sub(tail_length)
    } else {
        length
    };
    let head_k = char_index(&chars, head_end, true);
    let head = scan(&chars[..head_k], limit.named_runs);
    if head.stop == length {
        return ApprovalTextScan {
            parts: head.parts,
            tail: Vec::new(),
            shown_length: length,
            hidden_length: 0,
            length,
        };
    }

    let tail_k = char_index(&chars, head.stop.max(length - tail_length), false);
    let mut tail_start = units(&chars[..tail_k]);
    let end = scan(&chars[tail_k..], usize::MAX);
    // Past its runs the end keeps the last of them: it starts after the run before those.
    let mut first = 0;
    let mut runs = 0;
    for (index, part) in end.parts.iter().enumerate().rev() {
        if !part.named {
            continue;
        }
        if runs == limit.tail_named_runs {
            first = index + 1;
            break;
        }
        runs += 1;
    }
    tail_start += end.starts.get(first).copied().unwrap_or(end.stop);
    let tail: Vec<ApprovalTextPart> = end.parts.into_iter().skip(first).collect();

    // The end begins where the beginning stopped: nothing is hidden, so the text is whole.
    if tail_start == head.stop {
        let mut parts = head.parts;
        parts.extend(tail);
        return ApprovalTextScan {
            parts,
            tail: Vec::new(),
            shown_length: length,
            hidden_length: 0,
            length,
        };
    }
    ApprovalTextScan {
        parts: head.parts,
        tail,
        shown_length: head.stop,
        hidden_length: tail_start - head.stop,
        length,
    }
}

#[cfg(test)]
#[path = "approval_text_tests.rs"]
mod tests;
