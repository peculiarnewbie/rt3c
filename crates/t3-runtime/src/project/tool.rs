//! Tool-call classification over turn-item JSON.
//!
//! Upstream: `packages/shared/src/toolActivity.ts` (`classifyToolActivity`,
//! `collectToolFilePaths`, `formatSearchToolLabel`, `formatReadToolLabel`, `dynamicToolSurface`)
//! and `packages/client-runtime/src/work-log/toolPresentation.ts`
//! (`extractToolActivityPresentation`).

use serde_json::Value;
use t3_kernel::{ToolSource, ToolSourceKind};

use super::json::{str_at, trimmed};

/// Upstream `ToolActivityAction`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Classified {
    Command,
    Read,
    FileChange,
    Search,
    Other,
}

/// Upstream `toolNameToken`: a bare tool name, lowercased without separators.
fn tool_name_token(value: Option<&str>) -> Option<String> {
    let trimmed = value.map(str::trim).filter(|s| !s.is_empty())?;
    if trimmed.contains("__") || trimmed.contains('.') || trimmed.contains('/') {
        return None;
    }
    Some(
        trimmed
            .chars()
            .filter(|c| !matches!(c, '_' | '-') && !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect(),
    )
}

/// Upstream `classifyToolActivity`. `item_type` is the classifier's own item type
/// (`dynamic_tool_call` for a dynamic tool), `data` the tool data record.
pub(crate) fn classify(
    item_type: Option<&str>,
    data: &Value,
    tool_name: Option<&str>,
) -> Classified {
    let kind = trimmed(data, "kind").map(str::to_lowercase);
    let kind = kind.as_deref();
    let name = tool_name_token(tool_name);
    let name = name.as_deref();
    match item_type {
        Some("command_execution") => return Classified::Command,
        Some("image_view") => return Classified::Read,
        Some("file_change") => return Classified::FileChange,
        Some("web_search") => return Classified::Search,
        _ => {}
    }
    if kind == Some("execute") {
        return Classified::Command;
    }
    if matches!(kind, Some("edit" | "move" | "delete" | "write")) {
        return Classified::FileChange;
    }
    if kind == Some("search") || matches!(name, Some("find" | "grep" | "glob" | "rg" | "ls")) {
        return Classified::Search;
    }
    if kind == Some("read") {
        return Classified::Read;
    }
    if matches!(name, Some("terminal" | "bash" | "shell")) {
        return Classified::Command;
    }
    if matches!(name, Some("read" | "readfile")) {
        return Classified::Read;
    }
    Classified::Other
}

const PATH_KEYS: [&str; 8] = [
    "path",
    "filePath",
    "file_path",
    "relativePath",
    "filename",
    "fileName",
    "newPath",
    "oldPath",
];
const NESTED_PATH_KEYS: [&str; 7] = [
    "locations",
    "item",
    "input",
    "result",
    "rawInput",
    "data",
    "changes",
];
const MAX_PATHS: usize = 8;

fn collect_paths(value: &Value, paths: &mut Vec<String>, depth: usize) {
    if depth > 4 || paths.len() >= MAX_PATHS {
        return;
    }
    if let Some(list) = value.as_array() {
        for entry in list {
            collect_paths(entry, paths, depth + 1);
            if paths.len() >= MAX_PATHS {
                return;
            }
        }
        return;
    }
    let Some(record) = value.as_object() else {
        return;
    };
    for key in PATH_KEYS {
        let Some(candidate) = record.get(key).and_then(Value::as_str) else {
            continue;
        };
        if candidate.trim().is_empty() || paths.iter().any(|p| p == candidate) {
            continue;
        }
        paths.push(candidate.to_owned());
        if paths.len() >= MAX_PATHS {
            return;
        }
    }
    for key in NESTED_PATH_KEYS {
        if let Some(nested) = record.get(key) {
            collect_paths(nested, paths, depth + 1);
            if paths.len() >= MAX_PATHS {
                return;
            }
        }
    }
}

/// Upstream `collectToolFilePaths`: up to eight file paths named anywhere in `data`.
pub(crate) fn collect_tool_file_paths(data: &Value) -> Vec<String> {
    let mut paths = Vec::new();
    collect_paths(data, &mut paths, 0);
    paths
}

const SEARCH_QUERY_KEYS: [&str; 6] = ["pattern", "query", "searchTerm", "regex", "grep", "needle"];
const SEARCH_GLOB_KEYS: [&str; 6] = [
    "glob",
    "globPattern",
    "glob_pattern",
    "include",
    "filePattern",
    "file_pattern",
];
const SEARCH_TARGET_KEYS: [&str; 6] = [
    "path",
    "target_directory",
    "targetDirectory",
    "directory",
    "cwd",
    "root",
];

fn first_string<'a>(record: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|key| trimmed(record, key))
}

fn has_keys(value: &Value) -> bool {
    value.as_object().is_some_and(|o| !o.is_empty())
}

/// Upstream `formatSearchToolLabel`: "Searched TODO in src", "Searched files *.rs"...
pub(crate) fn format_search_label(data: &Value) -> Option<String> {
    let input = [
        data.get("rawInput"),
        data.get("input"),
        data.get("item").and_then(|i| i.get("input")),
    ]
    .into_iter()
    .flatten()
    .find(|v| has_keys(v))
    .unwrap_or(data);
    let query = first_string(input, &SEARCH_QUERY_KEYS);
    let glob = first_string(input, &SEARCH_GLOB_KEYS);
    let target = first_string(input, &SEARCH_TARGET_KEYS).and_then(|t| {
        t.split(['/', '\\'])
            .rev()
            .find(|part| !part.is_empty() && *part != ".")
    });
    match (query, glob, target) {
        (Some(q), _, Some(t)) => Some(format!("Searched {q} in {t}")),
        (None, Some(g), Some(t)) => Some(format!("Searched files {g} in {t}")),
        (None, Some(g), None) => Some(format!("Searched files {g}")),
        (Some(q), _, None) => Some(format!("Searched {q}")),
        (None, None, Some(t)) => Some(format!("Searched in {t}")),
        (None, None, None) => None,
    }
}

/// Upstream `formatReadToolLabel`.
pub(crate) fn format_read_label(path: &str, extra: usize) -> String {
    let suffix = if extra > 0 {
        format!(" +{extra} more")
    } else {
        String::new()
    };
    match path.trim() {
        "" => format!("Read file{suffix}"),
        trimmed => format!("Read {trimmed}{suffix}"),
    }
}

/// Upstream `isJavaScriptReplTool`.
pub(crate) fn is_javascript_repl(tool_name: Option<&str>) -> bool {
    matches!(tool_name, Some("js" | "cua_repl.js" | "node_repl.js"))
}

/// `\bsky\s*\.` or a quoted `@oai/sky` in a REPL script: the script drives Computer Use.
fn drives_computer(code: &str) -> bool {
    if code.contains("\"@oai/sky\"") || code.contains("'@oai/sky'") {
        return true;
    }
    code.match_indices("sky").any(|(at, _)| {
        let starts_word = code[..at]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        starts_word && code[at + 3..].trim_start().starts_with('.')
    })
}

/// The surface a tool call drew on (upstream `ToolActivitySurface`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Surface {
    Browser,
    Computer,
}

fn source_kind(kind: Option<&str>) -> Option<&'static str> {
    match kind {
        Some("browser") => Some("browser"),
        Some("computer") => Some("computer"),
        Some("integration") => Some("integration"),
        _ => None,
    }
}

/// Upstream `extractToolActivityPresentation`: the surface and the source a call came through.
pub(crate) fn surface_and_source(item: &Value) -> (Option<Surface>, Option<ToolSource>) {
    let raw = item.get("toolSource").filter(|s| s.is_object());
    let retained = raw.and_then(|s| {
        let key = trimmed(s, "key").filter(|k| k.len() <= 512)?;
        let name = trimmed(s, "name").filter(|n| n.len() <= 160)?;
        let kind = source_kind(str_at(s, "kind"))?;
        Some((key, name, kind))
    });
    let surface = match str_at(item, "toolSurface") {
        Some("browser") => Some(Surface::Browser),
        Some("computer") => Some(Surface::Computer),
        _ => match retained.map(|(_, _, kind)| kind) {
            Some("browser") => Some(Surface::Browser),
            Some("computer") => Some(Surface::Computer),
            _ if str_at(item, "type") == Some("dynamic_tool") => {
                let name = str_at(item, "toolName");
                let code = item
                    .get("input")
                    .and_then(|i| str_at(i, "code"))
                    .unwrap_or("");
                (name == Some("cua_repl.js") || (is_javascript_repl(name) && drives_computer(code)))
                    .then_some(Surface::Computer)
            }
            _ => None,
        },
    };
    let to_source = |key: &str, name: &str, kind: &str| ToolSource {
        key: key.to_owned(),
        name: name.to_owned(),
        // Browser and Computer Use name themselves ("Used Computer Use"); only integrations add
        // the word "integration".
        kind: if kind == "integration" {
            ToolSourceKind::Integration
        } else {
            ToolSourceKind::App
        },
    };
    let source = match retained {
        Some((_, _, kind)) if surface == Some(Surface::Computer) && kind != "computer" => {
            Some(to_source("computer-use", "Computer Use", "computer"))
        }
        None if surface == Some(Surface::Computer) => {
            Some(to_source("computer-use", "Computer Use", "computer"))
        }
        Some((key, name, kind)) => Some(to_source(key, name, kind)),
        None => None,
    };
    (surface, source)
}

/// Upstream `formatWorkspaceRelativePath`: `path` under `root` without the root.
pub(crate) fn relative_path(path: &str, root: Option<&str>) -> String {
    let Some(root) = root
        .map(|r| r.trim_end_matches(['/', '\\']))
        .filter(|r| !r.is_empty())
    else {
        return path.to_owned();
    };
    match path.strip_prefix(root) {
        Some(rest) if rest.starts_with(['/', '\\']) && rest.len() > 1 => rest[1..].to_owned(),
        _ => path.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn classifies_tools_like_upstream() {
        let none = json!({});
        assert_eq!(
            classify(Some("command_execution"), &none, None),
            Classified::Command
        );
        assert_eq!(
            classify(Some("dynamic_tool_call"), &none, Some("Grep")),
            Classified::Search
        );
        assert_eq!(
            classify(Some("dynamic_tool_call"), &none, Some("Read")),
            Classified::Read
        );
        assert_eq!(
            classify(Some("dynamic_tool_call"), &none, Some("Bash")),
            Classified::Command
        );
        assert_eq!(
            classify(Some("dynamic_tool_call"), &none, Some("mcp__linear__read")),
            Classified::Other
        );
        assert_eq!(
            classify(None, &json!({ "kind": "edit" }), None),
            Classified::FileChange
        );
    }

    #[test]
    fn collects_nested_paths_once() {
        let data = json!({
            "input": { "file_path": "/w/src/a.rs", "changes": [{ "path": "/w/src/b.rs" }] },
            "path": "/w/src/a.rs",
        });
        assert_eq!(
            collect_tool_file_paths(&data),
            ["/w/src/a.rs", "/w/src/b.rs"]
        );
    }

    #[test]
    fn formats_search_and_read_labels() {
        assert_eq!(
            format_search_label(&json!({ "input": { "pattern": "TODO", "path": "/w/src" } })),
            Some("Searched TODO in src".into())
        );
        assert_eq!(
            format_search_label(&json!({ "globPattern": "**/*.rs" })),
            Some("Searched files **/*.rs".into())
        );
        assert_eq!(format_search_label(&json!({})), None);
        assert_eq!(format_read_label("src/a.rs", 2), "Read src/a.rs +2 more");
        assert_eq!(format_read_label(" ", 0), "Read file");
    }

    #[test]
    fn strips_the_workspace_root() {
        assert_eq!(relative_path("/w/p/src/a.rs", Some("/w/p/")), "src/a.rs");
        assert_eq!(relative_path("/w/pp/a.rs", Some("/w/p")), "/w/pp/a.rs");
        assert_eq!(relative_path("a.rs", None), "a.rs");
    }

    #[test]
    fn computer_use_scripts_get_the_computer_surface_and_source() {
        let item = json!({ "type": "dynamic_tool", "toolName": "js", "input": { "code": "await sky .click()" } });
        let (surface, source) = surface_and_source(&item);
        assert_eq!(surface, Some(Surface::Computer));
        assert_eq!(source.map(|s| s.name), Some("Computer Use".into()));
        let item =
            json!({ "type": "dynamic_tool", "toolName": "js", "input": { "code": "husky.run()" } });
        assert_eq!(surface_and_source(&item), (None, None));
    }
}
