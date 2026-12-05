//! The project mark's text and colour. Upstream: `apps/web/src/components/ProjectFavicon.tsx`
//! (which falls back to `ProjectMonogram.tsx`), `apps/web/src/projectIdentity.ts` and
//! `packages/shared/src/projectMonogram.ts`, at `UPSTREAM`.
//!
//! Shared by every feature that draws a project mark (the sidebar cards, the chat header's
//! breadcrumb), so they always agree. The tile's colours are `Palette::project_colors`.

/// `deriveProjectIdentity`'s colour index: the name (NFKC, trimmed, lowercased; `"project"` when
/// empty) folded with `index * 31 + codePoint` modulo the 18 `PROJECT_ICON_COLORS`. Rust's
/// standard library has no NFKC; names whose only special forms are Latin are unaffected.
pub fn project_color_index(name: &str) -> usize {
    let mut seed = name.trim().to_lowercase();
    if seed.is_empty() {
        seed = "project".into();
    }
    seed.chars().fold(0usize, |index, glyph| {
        (index * 31 + glyph as usize) % 18
    })
}

/// `projectMonogram` for names in Latin letters and digits: the first word's initial, then the
/// first digit after it, else the last word's initial, else the first word's last letter.
/// Upstream also handles grapheme clusters and Brahmic conjuncts; this splits on `char`s.
pub fn project_monogram(name: &str) -> String {
    let words: Vec<Vec<char>> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.chars().collect())
        .collect();
    let Some(first_word) = words.first() else {
        return "PR".into();
    };
    let first = first_word[0];
    let second = first_word[1..]
        .iter()
        .copied()
        .find(|c| c.is_numeric())
        .or_else(|| {
            if words.len() > 1 {
                words.last().map(|w| w[0])
            } else {
                first_word.last().copied()
            }
        })
        .unwrap_or(first);
    let upper = |c: char| c.to_uppercase().next().unwrap_or(c);
    format!("{}{}", upper(first), upper(second))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `projectMonogram.test.ts`: "uses two letters for Latin names" and the fallbacks.
    #[test]
    fn monograms_take_two_initials() {
        assert_eq!(project_monogram("Paseo"), "PO");
        assert_eq!(project_monogram("OpenLess"), "OS");
        assert_eq!(project_monogram("Auto Monogram"), "AM");
        assert_eq!(project_monogram("web2 app"), "W2");
        assert_eq!(project_monogram("Caf\u{e9} \u{dc}n\u{ef}code"), "C\u{dc}");
        assert_eq!(project_monogram("\u{df}2"), "S2");
        assert_eq!(project_monogram("acme-web"), "AW");
        assert_eq!(project_monogram(""), "PR");
        assert_eq!(project_monogram("\u{2014}"), "PR");
    }

    /// `projectIdentity.ts`: the same names as `features/sidebar`'s tests, so both marks pick
    /// the same colour.
    #[test]
    fn project_colors_follow_the_name_hash() {
        assert_eq!(project_color_index("Paseo"), 2);
        assert_eq!(project_color_index("OpenLess"), 15);
        assert_eq!(project_color_index("web2 app"), 7);
        assert_eq!(project_color_index("acme-web"), 1);
        assert_eq!(project_color_index("  "), 15);
    }
}
