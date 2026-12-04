//! One turn item (as JSON) to one [`WorkEntry`], classified.
//!
//! Upstream: `projectedWorkEntry`, `projectedWorkEntryStatus`, `projectedWorkEntryTone` and
//! `providerErrorPresentation` in `apps/web/src/session-logic.ts`; `workEntryDisplayLabel` in
//! `apps/web/src/components/chat/MessagesTimeline.logic.ts`; `workEntryIconName` in
//! `TimelineWorkEntryRow.logic.ts`; `toolGroupAction` in
//! `packages/client-runtime/src/work-log/presentation.ts`.
//!
//! Not ported: T3 Code's own MCP tool sentences (`resolveT3McpToolPresentation`), dynamic tool
//! titles for skills and JavaScript REPL cells (`dynamicToolTitle`), shell-wrapper stripping in
//! command labels (`commandDisplayText`) and the output text scan `toolOutputIndicatesFailure`.

use serde_json::Value;
use t3_kernel::{
    GroupKind, RequestId, ToolAction, WorkEntry, WorkIcon, WorkItemKind, WorkStatus, WorkTone,
};

use super::json::{arr_at, bool_at, i64_at, ms_at, owned, str_at, trimmed};
use super::tool::{
    Classified, Surface, classify, collect_tool_file_paths, format_read_label, format_search_label,
    is_javascript_repl, relative_path, surface_and_source,
};

/// The rt3c kind of a turn item that draws as work; `None` for messages, plans, checkpoints and
/// the request cards upstream draws as their own rows.
fn item_kind(ty: &str) -> Option<WorkItemKind> {
    Some(match ty {
        "command_execution" => WorkItemKind::Command,
        "file_change" => WorkItemKind::FileChange,
        "file_search" => WorkItemKind::FileSearch,
        "web_search" => WorkItemKind::WebSearch,
        "dynamic_tool" => WorkItemKind::DynamicTool,
        "reasoning" => WorkItemKind::Reasoning,
        "approval_request" => WorkItemKind::ApprovalRequest,
        "user_input_request" => WorkItemKind::UserInputRequest,
        "subagent" => WorkItemKind::Subagent,
        "thread_created" => WorkItemKind::ThreadCreated,
        "todo_list" => WorkItemKind::TodoList,
        "notification" => WorkItemKind::Notification,
        // Upstream draws compaction as a divider; the closest rt3c row is a notice.
        "system_notice" | "compaction" => WorkItemKind::SystemNotice,
        "error" => WorkItemKind::Error,
        _ => return None,
    })
}

/// Upstream `projectedWorkEntryStatus`.
fn item_status(item: &Value) -> WorkStatus {
    match str_at(item, "status") {
        Some("pending" | "running" | "waiting") => WorkStatus::Running,
        Some("idle") => WorkStatus::Idle,
        Some("failed") => WorkStatus::Failed,
        Some("cancelled" | "interrupted") => {
            if str_at(item, "toolNonExecutionKind") == Some("declined") {
                WorkStatus::Declined
            } else {
                WorkStatus::Stopped
            }
        }
        _ => WorkStatus::Completed,
    }
}

/// Upstream `projectedWorkEntryTone`.
fn item_tone(kind: WorkItemKind) -> WorkTone {
    match kind {
        WorkItemKind::Reasoning => WorkTone::Thinking,
        WorkItemKind::Command
        | WorkItemKind::FileChange
        | WorkItemKind::FileSearch
        | WorkItemKind::WebSearch
        | WorkItemKind::DynamicTool
        | WorkItemKind::Subagent
        | WorkItemKind::ThreadCreated
        | WorkItemKind::UserInputRequest
        | WorkItemKind::ApprovalRequest => WorkTone::Tool,
        _ => WorkTone::Info,
    }
}

/// Upstream `providerErrorPresentation`: the row's label and detail for an `error` item.
fn error_presentation(item: &Value) -> (String, String) {
    let failure = item.get("failure").unwrap_or(&Value::Null);
    let message = str_at(failure, "message").unwrap_or("").to_owned();
    let usage_limit = str_at(failure, "class") == Some("usage_limit");
    let Some(retry) = item.get("retry").filter(|r| r.is_object()) else {
        let label = if usage_limit {
            "Usage limit reached".to_owned()
        } else {
            trimmed(item, "title")
                .unwrap_or("Provider error")
                .to_owned()
        };
        return (label, message);
    };
    let attempt = i64_at(retry, "attempt").unwrap_or(0);
    let progress = match i64_at(retry, "maxAttempts") {
        Some(max) => format!("{attempt}/{max}"),
        None => attempt.to_string(),
    };
    let status = str_at(item, "status");
    let label = match status {
        Some("running") => format!("Retrying provider ({progress})"),
        Some("completed") => format!("Provider recovered ({progress} retries)"),
        Some("failed") if usage_limit => format!("Usage limit reached after {progress} retries"),
        Some("failed") => format!("Provider error after {progress} retries"),
        _ => format!("Provider retry stopped ({progress})"),
    };
    let delay = match i64_at(retry, "retryDelayMs") {
        Some(ms) if status == Some("running") && ms > 0 && ms < 1_000 => {
            format!(" Retrying in {ms}ms.")
        }
        Some(ms) if status == Some("running") && ms >= 1_000 => {
            let secs = format!("{:.1}", ms as f64 / 1_000.0);
            format!(" Retrying in {}s.", secs.trim_end_matches(".0"))
        }
        _ => String::new(),
    };
    (label, format!("{message}{delay}"))
}

/// Upstream `contextCompactionLabel`, without the token counts' compact formatting.
fn compaction_label(item: &Value) -> String {
    match (
        i64_at(item, "beforeTokenCount"),
        i64_at(item, "afterTokenCount"),
    ) {
        (Some(before), Some(after)) if before > after => {
            format!("Context compacted {before} → {after} tokens")
        }
        _ => "Context compacted".to_owned(),
    }
}

fn todo_label(item: &Value) -> String {
    let steps = arr_at(item, "steps");
    let done = steps
        .iter()
        .filter(|s| str_at(s, "status") == Some("completed"))
        .count();
    let current = steps
        .iter()
        .find(|s| str_at(s, "status") == Some("running"))
        .or_else(|| {
            steps
                .iter()
                .find(|s| str_at(s, "status") == Some("pending"))
        })
        .and_then(|s| str_at(s, "text"));
    match current {
        Some(text) => format!("Tasks {done}/{} · {text}", steps.len()),
        None => format!("Tasks {done}/{}", steps.len()),
    }
}

/// A tool's output as text: strings as they are, anything else as JSON.
fn output_text(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::Null => None,
        Value::String(s) if s.trim().is_empty() => None,
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    }
}

/// Upstream `withVisibleControlCharacters`: control characters as Unicode control pictures.
fn visible_controls(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\u{7f}' => '␡',
            '\u{0}'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' => {
                char::from_u32(0x2400 + c as u32).unwrap_or(c)
            }
            c => c,
        })
        .collect()
}

const GENERIC_COMMAND_TITLES: [&str; 3] = ["Ran command", "Run command", "Command"];

/// Upstream `genericCommandStatusLabel`.
fn generic_command_label(status: WorkStatus) -> &'static str {
    match status {
        WorkStatus::Running => "Running command",
        WorkStatus::Failed => "Failed command",
        WorkStatus::Declined => "Declined command",
        WorkStatus::Stopped => "Stopped command",
        _ => "Ran command",
    }
}

/// What upstream's `projectedWorkEntry` puts in an entry that rt3c does not keep as a field.
struct Upstream {
    /// `entry.label`.
    label: String,
    /// `entry.detail`: what upstream labels from. rt3c's own [`WorkEntry::detail`] also carries
    /// tool output, which upstream reads from the structured payload instead.
    detail: Option<String>,
    /// `entry.toolTitle`.
    tool_title: Option<String>,
    /// `entry.toolData`, for labels and file paths.
    tool_data: Value,
}

/// Projects one turn item into a work entry; `None` for items that are not work.
/// `root` is the workspace folder that paths are shown relative to.
pub(crate) fn work_entry(item: &Value, root: Option<&str>) -> Option<WorkEntry> {
    let ty = str_at(item, "type")?;
    let kind = item_kind(ty)?;
    let title = trimmed(item, "title").map(str::to_owned);
    let status = item_status(item);
    let mut entry = WorkEntry {
        id: owned(item, "id")?,
        run_id: owned(item, "runId"),
        created_at_ms: ms_at(item, "startedAt")
            .or_else(|| ms_at(item, "updatedAt"))
            .unwrap_or(0),
        kind,
        tone: item_tone(kind),
        status,
        ..WorkEntry::default()
    };
    let up = fill_by_type(&mut entry, ty, item, title, root);
    let (surface, source) = surface_and_source(item);
    entry.source = source;
    entry.action = tool_action(&entry, ty, item, &up);
    if entry.action == ToolAction::Read {
        let data = if ty == "dynamic_tool" {
            serde_json::json!({ "input": item.get("input") })
        } else {
            up.tool_data.clone()
        };
        entry.read_files = collect_tool_file_paths(&data)
            .iter()
            .map(|p| relative_path(p, root))
            .collect();
    }
    if ty == "error" && entry.tone == WorkTone::Error {
        entry.icon = WorkIcon::CircleAlert;
    } else {
        entry.icon = icon(&entry, ty, item, surface);
    }
    entry.label = display_label(&entry, ty, item, &up);
    Some(entry)
}

/// The per-type fields of `projectedWorkEntry`.
fn fill_by_type(
    entry: &mut WorkEntry,
    ty: &str,
    item: &Value,
    title: Option<String>,
    root: Option<&str>,
) -> Upstream {
    let mut up = Upstream {
        label: String::new(),
        detail: None,
        tool_title: None,
        tool_data: Value::Null,
    };
    match ty {
        "thread_created" => up.label = "Created thread".into(),
        "compaction" => {
            up.label = compaction_label(item);
            up.detail = owned(item, "summary").filter(|s| !s.is_empty());
            entry.detail = up.detail.clone();
        }
        "reasoning" => {
            up.label = title.unwrap_or_else(|| "Thinking".into());
            up.detail = owned(item, "text").filter(|s| !s.is_empty());
            entry.detail = up.detail.clone();
        }
        "command_execution" => {
            up.label = title.clone().unwrap_or_else(|| "Ran command".into());
            up.tool_title = Some(title.unwrap_or_else(|| "Command".into()));
            up.tool_data = item.clone();
            entry.command = owned(item, "input");
            entry.detail = output_text(item.get("output"));
            entry.output_failed = match i64_at(item, "exitCode") {
                Some(code) => code != 0,
                None => bool_at(item, "outputIndicatesFailure"),
            };
        }
        "file_change" => {
            let changes = arr_at(item, "changes");
            up.label = title.clone().unwrap_or_else(|| {
                if changes.len() > 1 {
                    format!("Changed {} files", changes.len())
                } else {
                    format!("Changed {}", str_at(item, "fileName").unwrap_or(""))
                }
            });
            let files: Vec<&str> = if changes.is_empty() {
                str_at(item, "fileName").into_iter().collect()
            } else {
                changes.iter().filter_map(|c| str_at(c, "path")).collect()
            };
            entry.changed_files = files.iter().map(|p| relative_path(p, root)).collect();
            up.tool_title = Some(title.unwrap_or_else(|| "File change".into()));
            up.tool_data = item.clone();
            entry.detail = owned(item, "diffStr").filter(|s| !s.is_empty());
        }
        "file_search" => {
            up.label = title
                .clone()
                .or_else(|| format_search_label(item))
                .unwrap_or_else(|| "Searched files".into());
            up.detail = owned(item, "pattern").filter(|s| !s.is_empty());
            up.tool_title = Some(title.unwrap_or_else(|| "File search".into()));
            up.tool_data = item.clone();
            let results: Vec<String> = arr_at(item, "results")
                .iter()
                .filter_map(|r| str_at(r, "fileName"))
                .map(|p| relative_path(p, root))
                .collect();
            entry.detail = if results.is_empty() {
                up.detail.clone()
            } else {
                Some(results.join("\n"))
            };
        }
        "web_search" => {
            up.label = title.clone().unwrap_or_else(|| "Searched the web".into());
            let patterns: Vec<&str> = arr_at(item, "patterns")
                .iter()
                .filter_map(Value::as_str)
                .collect();
            up.detail = (!patterns.is_empty()).then(|| patterns.join(", "));
            up.tool_title = Some(title.unwrap_or_else(|| "Web search".into()));
            up.tool_data = item.clone();
            entry.detail = up.detail.clone();
        }
        "system_notice" => {
            up.label = str_at(item, "message").unwrap_or("").to_owned();
        }
        "notification" => {
            up.label = str_at(item, "summary").unwrap_or("").to_owned();
            entry.detail = owned(item, "detail").filter(|s| !s.is_empty());
        }
        "error" => {
            let (label, detail) = error_presentation(item);
            up.label = label;
            up.detail = Some(detail.clone()).filter(|d| !d.is_empty());
            up.tool_data = item.clone();
            entry.detail = up.detail.clone();
            // Upstream keeps the tone "info" and marks a final provider error with
            // `sourceActivityKind: "runtime.error"`, which draws it alone and as a failure. rt3c
            // has no activity kind; the error tone is how its timeline says the same.
            let usage_limit =
                item.get("failure").and_then(|f| str_at(f, "class")) == Some("usage_limit");
            let runtime_error = !(usage_limit && str_at(item, "status") != Some("completed"))
                && item.get("retry").is_none_or(Value::is_null);
            if runtime_error {
                entry.tone = WorkTone::Error;
            }
        }
        "dynamic_tool" => {
            let tool_name = trimmed(item, "toolName");
            let input = item.get("input").cloned().unwrap_or(Value::Null);
            let classified = classify(Some("dynamic_tool_call"), &Value::Null, tool_name);
            up.label = title.clone().unwrap_or_else(|| match classified {
                Classified::Read => {
                    let paths = collect_tool_file_paths(&serde_json::json!({ "input": input }));
                    format_read_label(paths.first().map(String::as_str).unwrap_or(""), 0)
                }
                Classified::Search => format_search_label(&serde_json::json!({ "input": input }))
                    .or_else(|| tool_name.map(str::to_owned))
                    .unwrap_or_else(|| "Tool call".into()),
                _ => tool_name.unwrap_or("Tool call").to_owned(),
            });
            up.tool_title = Some(
                title
                    .or(tool_name.map(str::to_owned))
                    .unwrap_or_else(|| "Tool".into()),
            );
            up.tool_data = serde_json::json!({ "input": input, "output": item.get("output") });
            entry.detail = output_text(item.get("output"));
        }
        "todo_list" => up.label = todo_label(item),
        "approval_request" => {
            up.label = title.unwrap_or_else(|| "Approval requested".into());
            up.detail = owned(item, "prompt").or_else(|| owned(item, "requestKind"));
            up.tool_data = item.clone();
            entry.detail = up.detail.clone();
            entry.request = owned(item, "requestId").map(RequestId);
        }
        "user_input_request" => {
            let answered = item.get("questionAnswer").is_some_and(|a| !a.is_null());
            up.label = title.unwrap_or_else(|| {
                if answered {
                    "Answered questions"
                } else {
                    "Input requested"
                }
                .into()
            });
            up.tool_data = item.clone();
        }
        "subagent" => {
            up.label = title.unwrap_or_else(|| "Subagent".into());
            up.tool_data = item.clone();
            entry.detail = owned(item, "result")
                .or_else(|| owned(item, "progress"))
                .filter(|s| !s.trim().is_empty());
        }
        _ => {
            up.label = title.unwrap_or_else(|| ty.replace('_', " "));
            up.tool_data = item.clone();
        }
    }
    up
}

/// Upstream `workLogEntryIsLocalCodeSearch`.
fn is_local_code_search(ty: &str, up: &Upstream) -> bool {
    ty == "file_search"
        || (ty == "web_search" && {
            let label = up.tool_title.as_deref().unwrap_or(&up.label);
            label
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .any(|word| word.eq_ignore_ascii_case("grep"))
        })
}

/// Upstream `computeToolGroupAction`, without T3 Code's own MCP tools.
fn tool_action(entry: &WorkEntry, ty: &str, item: &Value, up: &Upstream) -> ToolAction {
    if ty == "thread_created" {
        return ToolAction::ThreadCreate;
    }
    if trimmed(item, "viewedImagePath").is_some() {
        return ToolAction::Read;
    }
    if matches!(ty, "approval_request" | "user_input_request") {
        return if entry.is_tool_like() {
            ToolAction::Other
        } else {
            ToolAction::Update
        };
    }
    if ty == "file_search"
        && let (Some(title), Some(pattern)) = (trimmed(item, "title"), trimmed(item, "pattern"))
    {
        // File globs and content searches share the wire item type.
        let glob = format!("Searched files {pattern}");
        if title == glob || title.starts_with(&format!("{glob} in ")) {
            return ToolAction::FileSearch;
        }
    }
    let class_type = match ty {
        "command_execution" | "file_change" | "web_search" => Some(ty),
        "dynamic_tool" => Some("dynamic_tool_call"),
        _ => None,
    };
    let tool_name = if ty == "dynamic_tool" {
        trimmed(item, "toolName")
    } else {
        up.tool_data
            .get("toolName")
            .and_then(Value::as_str)
            .or(up.tool_title.as_deref())
    };
    let classified = classify(class_type, &up.tool_data, tool_name);
    let has_command = entry
        .command
        .as_deref()
        .is_some_and(|c| !c.trim().is_empty());
    match classified {
        Classified::Read => return ToolAction::Read,
        Classified::FileChange => return ToolAction::Edit,
        _ if ty == "file_change" => return ToolAction::Edit,
        Classified::Command => return ToolAction::Command,
        _ if ty == "command_execution" || has_command => return ToolAction::Command,
        Classified::Search => {
            return if ty == "web_search" && !is_local_code_search(ty, up) {
                ToolAction::Search
            } else {
                ToolAction::CodeSearch
            };
        }
        Classified::Other => {}
    }
    if is_local_code_search(ty, up) {
        ToolAction::CodeSearch
    } else if ty == "web_search" {
        ToolAction::Search
    } else if !entry.changed_files.is_empty() {
        ToolAction::Edit
    } else if entry.is_tool_like() {
        ToolAction::Other
    } else {
        ToolAction::Update
    }
}

/// Upstream `workEntryIconName`.
fn icon(entry: &WorkEntry, ty: &str, item: &Value, surface: Option<Surface>) -> WorkIcon {
    match ty {
        "notification" => {
            if str_at(item, "outcome") == Some("failed") {
                return WorkIcon::CircleAlert;
            }
            let source = item.get("source").and_then(|s| str_at(s, "kind"));
            return match source {
                Some("subagent" | "delegated_task") => WorkIcon::Bot,
                Some("command") => WorkIcon::Terminal,
                Some("monitor") => WorkIcon::Eye,
                Some("system") => WorkIcon::T3Code,
                _ => WorkIcon::Zap,
            };
        }
        "system_notice" => {
            return if str_at(item, "level") == Some("info") {
                WorkIcon::Zap
            } else {
                WorkIcon::CircleAlert
            };
        }
        "compaction" => return WorkIcon::Zap,
        "user_input_request" | "approval_request" => return WorkIcon::MessageCircle,
        "todo_list" => return WorkIcon::ListTodo,
        _ => {}
    }
    if surface.is_some() {
        return WorkIcon::Browser;
    }
    if ty == "dynamic_tool" && is_javascript_repl(str_at(item, "toolName")) {
        return WorkIcon::Code;
    }
    if entry.action != ToolAction::Other {
        return GroupKind::Action(entry.action).icon();
    }
    match ty {
        "dynamic_tool" => WorkIcon::Wrench,
        "subagent" => WorkIcon::Bot,
        _ => WorkIcon::for_tone(entry.tone),
    }
}

/// Upstream `workEntryDisplayLabel`: the row's text. Paths are already workspace-relative.
fn display_label(entry: &WorkEntry, ty: &str, item: &Value, up: &Upstream) -> String {
    if ty == "system_notice" || ty == "reasoning" {
        return up.label.clone();
    }
    if let Some(command) = entry.command.as_deref().filter(|c| !c.trim().is_empty()) {
        return visible_controls(command);
    }
    if ty == "command_execution" {
        let generic = trimmed(item, "title").is_none_or(|t| GENERIC_COMMAND_TITLES.contains(&t));
        if generic {
            return generic_command_label(entry.status).to_owned();
        }
    }
    let action = entry.action;
    let is_search = matches!(
        action,
        ToolAction::FileSearch | ToolAction::CodeSearch | ToolAction::Search
    );
    if is_search {
        let label = if ty == "file_search" {
            Some(up.label.clone())
        } else {
            format_search_label(&up.tool_data)
        };
        if let Some(label) = label.filter(|l| !l.is_empty()) {
            return label;
        }
    }
    if action == ToolAction::Read {
        let paths = if entry.changed_files.is_empty() {
            &entry.read_files
        } else {
            &entry.changed_files
        };
        if let Some(first) = paths.first() {
            return format_read_label(first, paths.len() - 1);
        }
    }
    if ty == "dynamic_tool"
        && let Some(title) = trimmed(item, "title")
    {
        return title.to_owned();
    }
    let provider_retry = ty == "error" && item.get("retry").is_some_and(|r| !r.is_null());
    let compact = up
        .detail
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty());
    let search_output = is_search && compact.is_some_and(|d| d.contains(['\r', '\n']));
    if let Some(detail) = compact
        && !provider_retry
        && action != ToolAction::Read
        && !search_output
    {
        return detail.to_owned();
    }
    match entry.changed_files.as_slice() {
        [] => up.label.clone(),
        [only] => only.clone(),
        [first, rest @ ..] => format!("{first} +{} more", rest.len()),
    }
}
