//! The one line a live reasoning row shows while the agent thinks.
//!
//! Upstream: `liveThoughtLine` in `packages/client-runtime/src/work-log/presentation.ts`, a chain
//! of regular expressions ported here step by step, each step named after the expression it
//! replaces. `\w` is ASCII and `\s` is Unicode white space, as in JavaScript.

/// The reasoning's bold heading if it starts with one, else its first sentence, with Markdown
/// flattened to plain text: "**Checking the tests**\n..." → "Checking the tests".
pub fn live_thought_line(markdown: &str) -> String {
    let heading = leading_heading(markdown);
    let text = heading.unwrap_or(markdown);
    let text = strip_links(text);
    let text = strip_line_markers(&text);
    let text = strip_code_and_strike(&text);
    let text = strip_emphasis(&text);
    let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if heading.is_some() {
        return text;
    }
    match first_sentence_end(&text) {
        Some(end) => text[..end].to_string(),
        None => text,
    }
}

/// `/^\s*\*\*([^*\r\n]+)\*\*[ \t]*\r?(?:\n|$)/`
fn leading_heading(text: &str) -> Option<&str> {
    let rest = text.trim_start().strip_prefix("**")?;
    let inner_len = rest.find(['*', '\r', '\n']).unwrap_or(rest.len());
    if inner_len == 0 {
        return None;
    }
    let (inner, after) = rest.split_at(inner_len);
    let after = after.strip_prefix("**")?;
    let after = after.trim_start_matches([' ', '\t']);
    let after = after.strip_prefix('\r').unwrap_or(after);
    (after.is_empty() || after.starts_with('\n')).then_some(inner)
}

/// `/!?\[([^\]]*)\]\([^)]*\)/g` → `$1`
fn strip_links(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let start = if rest.starts_with("![") { 1 } else { 0 };
        if rest[start..].starts_with('[')
            && let Some((label, used)) = link_at(&rest[start + 1..])
        {
            out.push_str(label);
            rest = &rest[start + 1 + used..];
            continue;
        }
        let c = rest.chars().next().unwrap_or_default();
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// After a `[`: the label and how many bytes `label](target)` takes.
fn link_at(text: &str) -> Option<(&str, usize)> {
    let close = text.find(']')?;
    let after = text[close + 1..].strip_prefix('(')?;
    let target_end = after.find(')')?;
    Some((&text[..close], close + 2 + target_end + 1))
}

/// `/^[ \t]*(?:#{1,6}|[-*+]|\d+\.)[ \t]+/gm` → `""`
fn strip_line_markers(text: &str) -> String {
    text.split_inclusive(['\n', '\r', '\u{2028}', '\u{2029}'])
        .map(strip_marker)
        .collect()
}

fn strip_marker(line: &str) -> &str {
    let body = line.trim_start_matches([' ', '\t']);
    let hashes = body.len() - body.trim_start_matches('#').len();
    let after_marker = if (1..=6).contains(&hashes) {
        Some(&body[hashes..])
    } else if body.starts_with(['-', '*', '+']) {
        Some(&body[1..])
    } else {
        let digits = body.len() - body.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        (digits > 0)
            .then(|| body[digits..].strip_prefix('.'))
            .flatten()
    };
    match after_marker {
        Some(rest) if rest.starts_with([' ', '\t']) => rest.trim_start_matches([' ', '\t']),
        _ => line,
    }
}

/// `/`+|\*\*|~~/g` → `""`
fn strip_code_and_strike(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == '`' {
            rest = rest.trim_start_matches('`');
        } else if rest.starts_with("**") || rest.starts_with("~~") {
            rest = &rest[2..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// `/(^|[^\w*])[*_]([^*_\n]+)[*_](?![\w*])/g` → `$1$2`
fn strip_emphasis(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let marker = |i: usize| chars.get(i).is_some_and(|c| matches!(c, '*' | '_'));
    // At `open` (a marker): the end of the inner text and of the match, if it closes.
    let closes = |open: usize| -> Option<(usize, usize)> {
        let mut end = open + 1;
        while chars
            .get(end)
            .is_some_and(|c| !matches!(c, '*' | '_' | '\n'))
        {
            end += 1;
        }
        if end == open + 1 || !marker(end) {
            return None;
        }
        let next = chars.get(end + 1);
        (!next.is_some_and(|&c| is_word(c) || c == '*')).then_some((end, end + 1))
    };
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if i == 0
            && marker(0)
            && let Some((inner_end, end)) = closes(0)
        {
            out.extend(&chars[1..inner_end]);
            i = end;
            continue;
        }
        let c = chars[i];
        if !is_word(c)
            && c != '*'
            && marker(i + 1)
            && let Some((inner_end, end)) = closes(i + 1)
        {
            out.push(c);
            out.extend(&chars[i + 2..inner_end]);
            i = end;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

/// `/[.?!]["'”’)]?(?=\s)|[。！？]["'”’）」』]?/`: the byte index just past the first sentence end.
fn first_sentence_end(text: &str) -> Option<usize> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let end_of = |k: usize| chars.get(k).map_or(text.len(), |&(at, _)| at);
    let space_at = |k: usize| chars.get(k).is_some_and(|&(_, c)| c.is_whitespace());
    for (k, &(_, c)) in chars.iter().enumerate() {
        let closer = chars.get(k + 1).map(|&(_, c)| c);
        if matches!(c, '.' | '?' | '!') {
            if closer.is_some_and(|c| matches!(c, '"' | '\'' | '”' | '’' | ')')) && space_at(k + 2)
            {
                return Some(end_of(k + 2));
            }
            if space_at(k + 1) {
                return Some(end_of(k + 1));
            }
        } else if matches!(c, '。' | '！' | '？') {
            let closed =
                closer.is_some_and(|c| matches!(c, '"' | '\'' | '”' | '’' | '）' | '」' | '』'));
            return Some(end_of(if closed { k + 2 } else { k + 1 }));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::live_thought_line as line;

    #[test]
    fn bold_heading_wins() {
        assert_eq!(
            line("**Checking the login test**\n\nThe form hydrates late. More."),
            "Checking the login test"
        );
        assert_eq!(line("  **Plan**  \r\n rest"), "Plan");
    }

    #[test]
    fn first_sentence_otherwise() {
        assert_eq!(
            line("The test clicks too early. I'll wait for the marker."),
            "The test clicks too early."
        );
        assert_eq!(line("Is it flaky?\" Maybe. "), "Is it flaky?\"");
        assert_eq!(line("No sentence end here"), "No sentence end here");
        assert_eq!(line("v1.2 is out"), "v1.2 is out");
        assert_eq!(line("先看测试。然后修复。"), "先看测试。");
    }

    #[test]
    fn flattens_markdown() {
        assert_eq!(
            line("- Read [the docs](https://x.test) and `npm test`"),
            "Read the docs and npm test"
        );
        assert_eq!(
            line("1. *First* then _second_ step"),
            "First then second step"
        );
        assert_eq!(line("## Plan\nthen ~~not~~ this"), "Plan then not this");
        assert_eq!(
            line("![shot](a.png) shows **bold** text"),
            "shot shows bold text"
        );
        assert_eq!(line("snake_case_name stays"), "snake_case_name stays");
    }
}
