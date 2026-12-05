//! Projects `t3_wire::types` (server config, shell stream, thread stream) into `t3_kernel::Model`.
//!
//! Upstream references at `UPSTREAM`:
//! - `packages/client-runtime/src/state/threads.ts`
//! - `apps/web/src/components/Sidebar.logic.ts` (`resolveSidebarThreadStatus`)
//! - `apps/web/src/providerInstances.ts`
//!
//! The selected thread's detail (messages, work log, approvals, turn diffs) is in [`thread`].

use std::collections::{HashMap, HashSet};

use t3_kernel::{
    Model, ModelSelection, Project, ProjectId, ProjectScript, ProviderInstance, ProviderInstanceId, ProviderModel,
    ProviderStatus, Thread, ThreadId, ThreadStatus,
};
use t3_wire::types::{
    OrchestrationProjectShell, OrchestrationV2ShellStreamItem, OrchestrationV2ShellThreadStatus,
    OrchestrationV2ThreadShell, OrchestrationV2ThreadShellSettledOverride, ServerConfig,
    ServerProviderState,
};

mod checkpoints;
mod json;
mod requests;
mod thread;
#[cfg(test)]
mod thread_tests;
mod tool;
mod vcs;
mod turn;
mod work;

pub use thread::apply_thread_item;
pub use vcs::{CwdIndex, apply_vcs_event};

/// Metadata extracted from `ServerConfig` and shell items that the runtime needs alongside `Model`.
#[derive(Clone, Debug, Default)]
pub struct ProjectionMeta {
    pub environment_id: String,
    pub environment_label: String,
    pub environment_machine: String,
    /// Maps `thread_id` -> `active_run_id` (falling back to `latest_run_id`) for `StopTurn`.
    pub active_runs: HashMap<String, String>,
    /// Threads whose turn runs ([`Thread::turn_running`]): the open one's "Working for …" timer
    /// ticks while it is here.
    pub turn_running: HashSet<String>,
    /// Maps `provider_instance_id` -> `driver` kind for thread icons.
    pub provider_drivers: HashMap<String, String>,
}

/// Applies a `ServerConfig` snapshot to `model` and updates `meta`.
pub fn apply_server_config(model: &mut Model, meta: &mut ProjectionMeta, config: &ServerConfig) {
    meta.environment_id = config.environment.environment_id.clone();
    meta.environment_label = config.environment.label.clone();
    meta.environment_machine = config
        .environment
        .platform
        .machine
        .as_ref()
        .map(|m| m.as_str().to_owned())
        .unwrap_or_else(|| config.environment.platform.os.as_str().to_owned());

    let mut driver_counts: HashMap<&str, usize> = HashMap::new();
    for p in &config.providers {
        *driver_counts.entry(p.driver.as_str()).or_default() += 1;
    }

    model.available_editors = config
        .available_editors
        .iter()
        .map(|e| e.as_str().to_owned())
        .collect();

    meta.provider_drivers.clear();
    model.providers = config
        .providers
        .iter()
        .map(|p| {
            meta.provider_drivers
                .insert(p.instance_id.clone(), p.driver.clone());
            let status = match p.status {
                ServerProviderState::Ready => ProviderStatus::Ready,
                ServerProviderState::Warning => ProviderStatus::Warning,
                ServerProviderState::Error => ProviderStatus::Error,
                ServerProviderState::Disabled => ProviderStatus::Disabled,
            };
            let display_name = p
                .display_name
                .as_ref()
                .and_then(|o| o.as_deref())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&p.instance_id)
                .to_owned();
            let status_message = p.message.as_ref().and_then(|o| o.clone());
            let ready = p.enabled
                && matches!(status, ProviderStatus::Ready | ProviderStatus::Warning)
                && !p.models.is_empty();
            let show_instance_badge =
                driver_counts.get(p.driver.as_str()).copied().unwrap_or(0) > 1;
            let models = p
                .models
                .iter()
                .map(|m| ProviderModel {
                    slug: m.slug.clone(),
                    name: m.name.clone(),
                    short_name: m.short_name.as_ref().and_then(|o| o.clone()),
                    sub_provider: m.sub_provider.as_ref().and_then(|o| o.clone()),
                    is_new: m.badge.as_ref().and_then(|o| o.as_ref()).is_some(),
                    legacy: false,
                    unavailable: false,
                    default: m.is_default.and_then(|o| o).unwrap_or(false),
                    favorite: false,
                })
                .collect();
            ProviderInstance {
                id: ProviderInstanceId(p.instance_id.clone()),
                driver: p.driver.clone(),
                display_name,
                status,
                status_message,
                enabled: p.enabled,
                ready,
                show_instance_badge,
                models,
            }
        })
        .collect();
}

/// Applies one `OrchestrationV2ShellStreamItem` into `model` and `meta`.
pub fn apply_shell_item(
    model: &mut Model,
    meta: &mut ProjectionMeta,
    item: &OrchestrationV2ShellStreamItem,
) {
    match item {
        OrchestrationV2ShellStreamItem::Snapshot(snap) => {
            if snap.resolved_repository_identity_roots.is_some() {
                // Enrichment snapshot carries updated project metadata (and empty threads); merge.
                for p in &snap.snapshot.projects {
                    set_project_scripts(model, p);
                    let proj = project_from_shell(p);
                    if let Some(slot) = model.projects.iter_mut().find(|x| x.id == proj.id) {
                        *slot = proj;
                    } else {
                        model.projects.push(proj);
                    }
                }
                for t in &snap.snapshot.threads {
                    record_active_run(meta, t);
                    let thread = thread_from_shell(t, meta);
                    if let Some(slot) = model.threads.iter_mut().find(|x| x.id == thread.id) {
                        *slot = thread;
                    } else {
                        model.threads.push(thread);
                    }
                }
            } else {
                model.project_scripts.clear();
                for p in &snap.snapshot.projects {
                    set_project_scripts(model, p);
                }
                model.projects = snap
                    .snapshot
                    .projects
                    .iter()
                    .map(project_from_shell)
                    .collect();
                meta.active_runs.clear();
                meta.turn_running.clear();
                model.threads = snap
                    .snapshot
                    .threads
                    .iter()
                    .map(|t| {
                        record_active_run(meta, t);
                        thread_from_shell(t, meta)
                    })
                    .collect();
            }
        }
        OrchestrationV2ShellStreamItem::ProjectUpdated(ev) => {
            set_project_scripts(model, &ev.project);
            let proj = project_from_shell(&ev.project);
            if let Some(slot) = model.projects.iter_mut().find(|p| p.id == proj.id) {
                *slot = proj;
            } else {
                model.projects.push(proj);
            }
        }
        OrchestrationV2ShellStreamItem::ProjectRemoved(ev) => {
            let id = ProjectId(ev.project_id.clone());
            model.project_scripts.retain(|(p, _)| *p != id);
            model.projects.retain(|p| p.id != id);
        }
        OrchestrationV2ShellStreamItem::ThreadUpdated(ev) => {
            record_active_run(meta, &ev.thread);
            let thread = thread_from_shell(&ev.thread, meta);
            if let Some(slot) = model.threads.iter_mut().find(|t| t.id == thread.id) {
                *slot = thread;
            } else {
                model.threads.push(thread);
            }
        }
        OrchestrationV2ShellStreamItem::ThreadRemoved(ev) => {
            let id = ThreadId(ev.thread_id.clone());
            meta.active_runs.remove(&ev.thread_id);
            meta.turn_running.remove(&ev.thread_id);
            model.threads.retain(|t| t.id != id);
        }
        OrchestrationV2ShellStreamItem::Synchronized(_)
        | OrchestrationV2ShellStreamItem::SnapshotRequired(_) => {}
    }
}

fn project_from_shell(p: &OrchestrationProjectShell) -> Project {
    Project {
        id: ProjectId(p.id.clone()),
        name: p.title.clone(),
        path: p.workspace_root.clone(),
    }
}

/// The project's scripts (`OrchestrationProjectShell.scripts`) into `model.project_scripts`.
fn set_project_scripts(model: &mut Model, p: &OrchestrationProjectShell) {
    let id = ProjectId(p.id.clone());
    let scripts: Vec<ProjectScript> = p
        .scripts
        .iter()
        .map(|s| ProjectScript {
            id: s.id.clone(),
            name: s.name.clone(),
            icon: s.icon.as_str().to_owned(),
        })
        .collect();
    match model.project_scripts.iter_mut().find(|(k, _)| *k == id) {
        Some(slot) => slot.1 = scripts,
        None => model.project_scripts.push((id, scripts)),
    }
}

fn record_active_run(meta: &mut ProjectionMeta, t: &OrchestrationV2ThreadShell) {
    if let Some(run_id) = t.active_run_id.as_ref().or(t.latest_run_id.as_ref()) {
        meta.active_runs.insert(t.id.clone(), run_id.clone());
    } else {
        meta.active_runs.remove(&t.id);
    }
    let summary = Thread {
        status: resolve_thread_status(t),
        turn_started_at_ms: turn::shell_turn_started_at_ms(t),
        ..Thread::default()
    };
    if summary.turn_running() {
        meta.turn_running.insert(t.id.clone());
    } else {
        meta.turn_running.remove(&t.id);
    }
}

fn thread_from_shell(t: &OrchestrationV2ThreadShell, meta: &ProjectionMeta) -> Thread {
    let status = resolve_thread_status(t);
    let updated_at_ms = parse_iso_ms(&t.updated_at).unwrap_or(0);
    let completed_at_ms = t
        .latest_run_completed_at
        .as_ref()
        .and_then(|o| o.as_deref())
        .and_then(parse_iso_ms);
    let pinned_at_ms = t
        .pinned_at
        .as_ref()
        .and_then(|o| o.as_deref())
        .and_then(parse_iso_ms);
    let snoozed_until_ms = t
        .snoozed_until
        .as_ref()
        .and_then(|o| o.as_deref())
        .and_then(parse_iso_ms);
    let settled = matches!(
        t.settled_override,
        Some(OrchestrationV2ThreadShellSettledOverride::Settled)
    );
    let settled_at_ms = t.settled_at.as_deref().and_then(parse_iso_ms);
    let nested_ms = |v: &Option<Option<String>>| v.as_ref().and_then(|o| o.as_deref()).and_then(parse_iso_ms);
    let nested_str = |v: &Option<Option<String>>| v.as_ref().and_then(|o| o.clone());
    let driver = meta
        .provider_drivers
        .get(&t.provider_instance_id)
        .cloned()
        .unwrap_or_else(|| t.provider_instance_id.clone());

    Thread {
        id: ThreadId(t.id.clone()),
        project: ProjectId(t.project_id.clone()),
        title: t.title.clone(),
        status,
        updated_at_ms,
        branch: t.branch.clone(),
        completed_at_ms,
        last_visited_at_ms: nested_ms(&t.last_visited_at),
        pinned_at_ms,
        snoozed_until_ms,
        settled,
        settled_at_ms,
        unsettled_at_ms: nested_ms(&t.unsettled_at),
        created_at_ms: parse_iso_ms(&t.created_at).unwrap_or(0),
        snoozed_at_ms: nested_ms(&t.snoozed_at),
        pin_order_key: nested_str(&t.pin_order_key),
        active_order_key: nested_str(&t.active_order_key),
        // `canMarkLatestRunUnread`: the latest run's status is the shell's.
        latest_run_stopped: matches!(
            t.status,
            OrchestrationV2ShellThreadStatus::Interrupted | OrchestrationV2ShellThreadStatus::Cancelled
        ),
        environment_id: meta.environment_id.clone(),
        environment_label: if meta.environment_label.is_empty() {
            "Local".to_owned()
        } else {
            meta.environment_label.clone()
        },
        environment_machine: if meta.environment_machine.is_empty() {
            "linux".to_owned()
        } else {
            meta.environment_machine.clone()
        },
        provider: driver,
        model: Some(ModelSelection {
            provider: ProviderInstanceId(t.model_selection.instance_id.clone()),
            model: t.model_selection.model.clone(),
        }),
        worktree_path: t.worktree_path.clone(),
        turn_started_at_ms: turn::shell_turn_started_at_ms(t),
    }
}

fn resolve_thread_status(t: &OrchestrationV2ThreadShell) -> ThreadStatus {
    if let Some(req) = &t.pending_runtime_request {
        return match req.kind.as_str() {
            "user-input" | "question" => ThreadStatus::NeedsInput,
            _ => ThreadStatus::Approval,
        };
    }
    if t.pending_guest_message_count
        .as_ref()
        .and_then(|o| o.as_ref())
        .is_some_and(|n| *n > 0)
    {
        return ThreadStatus::Request;
    }
    match t.status {
        OrchestrationV2ShellThreadStatus::Preparing => ThreadStatus::Preparing,
        OrchestrationV2ShellThreadStatus::Queued
        | OrchestrationV2ShellThreadStatus::Starting
        | OrchestrationV2ShellThreadStatus::Running => ThreadStatus::Running,
        OrchestrationV2ShellThreadStatus::Waiting => ThreadStatus::Waiting,
        OrchestrationV2ShellThreadStatus::Failed => ThreadStatus::Failed,
        OrchestrationV2ShellThreadStatus::Idle
        | OrchestrationV2ShellThreadStatus::Completed
        | OrchestrationV2ShellThreadStatus::Interrupted
        | OrchestrationV2ShellThreadStatus::Cancelled
        | OrchestrationV2ShellThreadStatus::RolledBack => ThreadStatus::Idle,
    }
}

/// Parses an ISO-8601 UTC timestamp (`YYYY-MM-DDTHH:MM:SS[.sss]Z`) into Unix milliseconds.
pub fn parse_iso_ms(s: &str) -> Option<i64> {
    let bytes = s.as_bytes();
    if bytes.len() < 19 {
        return None;
    }
    let year: i64 = s.get(0..4)?.parse().ok()?;
    let month: i64 = s.get(5..7)?.parse().ok()?;
    let day: i64 = s.get(8..10)?.parse().ok()?;
    let hour: i64 = s.get(11..13)?.parse().ok()?;
    let minute: i64 = s.get(14..16)?.parse().ok()?;
    let second: i64 = s.get(17..19)?.parse().ok()?;

    let mut ms: i64 = 0;
    if let Some(dot) = s.get(19..)
        && let Some(frac) = dot.strip_prefix('.')
    {
        let digits: String = frac.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            let padded = format!("{digits:0<3}");
            ms = padded[..3].parse().ok()?;
        }
    }

    let days = days_from_civil(year, month, day)?;
    let secs = days * 86_400 + hour * 3_600 + minute * 60 + second;
    Some(secs * 1_000 + ms)
}

/// Howard Hinnant's civil-from-days inverse: days since 1970-01-01.
fn days_from_civil(year: i64, month: i64, day: i64) -> Option<i64> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * m + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_iso_timestamps_to_unix_ms() {
        assert_eq!(parse_iso_ms("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(parse_iso_ms("1970-01-01T00:00:01.250Z"), Some(1_250));
        assert_eq!(
            parse_iso_ms("2026-12-04T00:00:00.000Z"),
            Some(1_796_342_400_000)
        );
    }

    #[test]
    fn projects_recorded_server_config_and_shell_fixtures_into_model() {
        let base = concat!(env!("CARGO_MANIFEST_DIR"), "/../t3-wire/tests/fixtures");
        let mut model = Model::default();
        let mut meta = ProjectionMeta::default();

        let cfg_raw = std::fs::read_to_string(format!("{base}/server.getConfig.json")).unwrap();
        let cfg_file: serde_json::Value = serde_json::from_str(&cfg_raw).unwrap();
        let cfg_val = &cfg_file["frames"][0]["exit"]["value"];
        let config: ServerConfig = serde_json::from_value(cfg_val.clone()).unwrap();
        apply_server_config(&mut model, &mut meta, &config);
        assert!(!model.providers.is_empty());

        let shell_raw =
            std::fs::read_to_string(format!("{base}/orchestration.subscribeShell.json")).unwrap();
        let shell_file: serde_json::Value = serde_json::from_str(&shell_raw).unwrap();
        for frame in shell_file["frames"].as_array().unwrap() {
            if let Some(values) = frame.get("values").and_then(|v| v.as_array()) {
                for v in values {
                    let item: OrchestrationV2ShellStreamItem =
                        serde_json::from_value(v.clone()).unwrap();
                    apply_shell_item(&mut model, &mut meta, &item);
                }
            }
        }
        assert!(!model.projects.is_empty());
        assert!(!model.threads.is_empty());
    }
}
