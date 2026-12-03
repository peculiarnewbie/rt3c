//! Rust names from JSON names: types, fields, enum variants, literals.

use std::collections::BTreeSet;

/// Words a JSON key may spell that Rust reserves. `r#` works for all but these four.
const NOT_RAW: &[&str] = &["self", "Self", "super", "crate"];

const KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate",
    "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl",
    "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "return", "self", "Self", "static", "struct", "super", "trait", "true", "try", "type",
    "typeof", "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// Splits `snapshotSequence`, `mac-mini`, `SCRIPT_RUN`, `_meta`, `fast-forward` into words.
fn words(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut cur = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_ascii_alphanumeric() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            continue;
        }
        let prev = i.checked_sub(1).map(|j| chars[j]);
        let next = chars.get(i + 1).copied();
        let boundary = match prev {
            Some(p) if c.is_ascii_uppercase() => {
                p.is_ascii_lowercase()
                    || p.is_ascii_digit()
                    || (p.is_ascii_uppercase() && next.is_some_and(|n| n.is_ascii_lowercase()))
            }
            _ => false,
        };
        if boundary && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        cur.push(c);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// `fast-forward` -> `FastForward`, `SCRIPT_RUN_PATTERN` -> `ScriptRunPattern`. Names that are
/// already PascalCase identifiers (`OrchestrationV2ThreadItem`) are kept as they are.
pub fn pascal(s: &str) -> String {
    let is_ident = s.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && s.chars().all(|c| c.is_ascii_alphanumeric())
        && s.chars().any(|c| c.is_ascii_lowercase());
    if is_ident {
        return s.to_string();
    }
    let mut out = String::new();
    for w in words(s) {
        let mut cs = w.chars();
        if let Some(first) = cs.next() {
            out.push(first.to_ascii_uppercase());
            let rest: String = cs.collect();
            // Keep `V2` style mixed words; lowercase shouting (`SCRIPT` -> `Script`).
            if rest.chars().all(|c| !c.is_ascii_lowercase()) {
                out.push_str(&rest.to_ascii_lowercase());
            } else {
                out.push_str(&rest);
            }
        }
    }
    if out.is_empty() {
        out.push_str("Empty");
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, 'V');
    }
    // The one PascalCase keyword (`"self"` is a `PeerLinkErrorReason`).
    if out == "Self" {
        out.push_str("Value");
    }
    out
}

/// `snapshotSequence` -> `snapshot_sequence`, `_tag` -> `tag`, `type` -> `r#type`.
pub fn snake(s: &str) -> String {
    let mut out = words(s)
        .iter()
        .map(|w| w.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join("_");
    if out.is_empty() {
        out.push_str("field");
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, 'n');
    }
    if NOT_RAW.contains(&out.as_str()) {
        out.push('_');
    } else if KEYWORDS.contains(&out.as_str()) {
        out.insert_str(0, "r#");
    }
    out
}

/// The name serde would use for a Rust field: `r#type` serializes as `type`.
pub fn serde_name(rust: &str) -> &str {
    rust.strip_prefix("r#").unwrap_or(rust)
}

/// Hands out unique names in one namespace: the second `Foo` becomes `Foo2`.
#[derive(Default)]
pub struct Unique {
    taken: BTreeSet<String>,
}

impl Unique {
    pub fn reserve(&mut self, name: &str) -> bool {
        self.taken.insert(name.to_string())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.taken.contains(name)
    }

    pub fn fresh(&mut self, base: &str) -> String {
        if self.taken.insert(base.to_string()) {
            return base.to_string();
        }
        (2..)
            .map(|n| {
                // `r#type` -> `type_2`, not `r#type2`.
                let stem = base.strip_prefix("r#").map_or(base.to_string(), |b| format!("{b}_"));
                format!("{stem}{n}")
            })
            .find(|candidate| self.taken.insert(candidate.clone()))
            .expect("unbounded range")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases() {
        assert_eq!(pascal("fast-forward"), "FastForward");
        assert_eq!(pascal("SCRIPT_RUN_COMMAND_PATTERN"), "ScriptRunCommandPattern");
        assert_eq!(pascal("OrchestrationV2ThreadItem"), "OrchestrationV2ThreadItem");
        assert_eq!(pascal("mac-mini"), "MacMini");
        assert_eq!(pascal("environment:maintain"), "EnvironmentMaintain");
        assert_eq!(pascal("x64"), "X64");
        assert_eq!(pascal("1d"), "V1d");
        assert_eq!(pascal(""), "Empty");
        assert_eq!(pascal("server.getConfig"), "ServerGetConfig");
        assert_eq!(pascal("provider.chatgpt.reconnect-profile"), "ProviderChatgptReconnectProfile");
        assert_eq!(snake("snapshotSequence"), "snapshot_sequence");
        assert_eq!(snake("_tag"), "tag");
        assert_eq!(snake("type"), "r#type");
        assert_eq!(snake("self"), "self_");
        assert_eq!(snake("maxUploadBytes"), "max_upload_bytes");
        assert_eq!(snake("orchestrationV2Id"), "orchestration_v2_id");
        let mut u = Unique::default();
        assert_eq!(u.fresh("Foo"), "Foo");
        assert_eq!(u.fresh("Foo"), "Foo2");
        assert_eq!(u.fresh("r#type"), "r#type");
        assert_eq!(u.fresh("r#type"), "type_2");
    }
}
