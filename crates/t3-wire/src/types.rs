//! Hand-written, forward-compatible wire types for the T3 Code RPCs rt3c actually calls.
//!
//! Upstream references at `UPSTREAM`:
//! - `packages/contracts/src/server.ts` (`ServerConfig`, `ServerProvider`, `ServerProviderModel`)
//! - `packages/contracts/src/orchestrationV2.ts` (`OrchestrationV2ShellStreamItem`,
//!   `OrchestrationV2ThreadStreamItem`, `OrchestrationV2Command`, `OrchestrationV2SearchThreads*`)
//! - `packages/contracts/src/vcs.ts` (`VcsStatusStreamEvent`, `VcsStatusLocalResult`,
//!   `VcsStatusRemoteResult`)
//!
//! Design rule: decode leniently (default optional fields, ignore extra keys, preserve unknown
//! union tags as `Unknown(Value)`) so newer T3 Code Nightly servers never break decoding.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::support;

// ---------------------------------------------------------------------------------------------
// Server config, probe & scratch project
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerConfig {
    #[serde(default)]
    pub environment: ExecutionEnvironmentDescriptor,
    #[serde(default, deserialize_with = "support::lenient_vec")]
    pub providers: Vec<ServerProvider>,
    #[serde(default, deserialize_with = "support::lenient_vec")]
    pub available_editors: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionEnvironmentDescriptor {
    #[serde(default)]
    pub environment_id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub platform: ExecutionEnvironmentPlatform,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orchestration_protocol_version: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionEnvironmentPlatform {
    #[serde(default)]
    pub os: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServerProviderState {
    #[default]
    Ready,
    Warning,
    Error,
    Disabled,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProvider {
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub driver: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub status: ServerProviderState,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default, deserialize_with = "support::lenient_vec")]
    pub models: Vec<ServerProviderModel>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProviderModel {
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub short_name: Option<String>,
    #[serde(default)]
    pub sub_provider: Option<String>,
    #[serde(default)]
    pub badge: Option<String>,
    #[serde(default)]
    pub is_default: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProbeResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_time: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectsEnsureScratchResult {
    #[serde(default)]
    pub project_id: String,
}

// ---------------------------------------------------------------------------------------------
// Orchestration v2: shell subscription (`orchestration.subscribeShell`)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationV2SubscribeShellInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_sequence: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_completion_marker: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omit_idle_subagents: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum OrchestrationV2ShellStreamItem {
    Synchronized,
    SnapshotRequired,
    Snapshot(OrchestrationV2ShellStreamItemSnapshot),
    ProjectUpdated(OrchestrationV2ShellStreamItemProjectUpdated),
    ProjectRemoved(OrchestrationV2ShellStreamItemProjectRemoved),
    ThreadUpdated(OrchestrationV2ShellStreamItemThreadUpdated),
    ThreadRemoved(OrchestrationV2ShellStreamItemThreadRemoved),
    Unknown(Value),
}

impl<'de> Deserialize<'de> for OrchestrationV2ShellStreamItem {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(d)?;
        match support::tag(&v, "kind") {
            Some("synchronized") => Ok(Self::Synchronized),
            Some("snapshot-required") => Ok(Self::SnapshotRequired),
            Some("snapshot") => support::variant(v, Self::Snapshot),
            Some("project.updated") => support::variant(v, Self::ProjectUpdated),
            Some("project.removed") => support::variant(v, Self::ProjectRemoved),
            Some("thread.updated") => support::variant(v, Self::ThreadUpdated),
            Some("thread.removed") => support::variant(v, Self::ThreadRemoved),
            _ => Ok(Self::Unknown(v)),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationV2ShellStreamItemSnapshot {
    #[serde(default)]
    pub snapshot: OrchestrationV2ShellSnapshot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_repository_identity_roots: Option<Vec<String>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationV2ShellSnapshot {
    #[serde(default)]
    pub schema_version: i64,
    #[serde(default)]
    pub snapshot_sequence: i64,
    #[serde(default, deserialize_with = "support::lenient_vec")]
    pub threads: Vec<OrchestrationV2ThreadShell>,
    #[serde(default, deserialize_with = "support::lenient_vec")]
    pub archived_threads: Vec<OrchestrationV2ThreadShell>,
    #[serde(default, deserialize_with = "support::lenient_vec")]
    pub projects: Vec<OrchestrationProjectShell>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationV2ShellStreamItemProjectUpdated {
    #[serde(default)]
    pub sequence: i64,
    pub project: OrchestrationProjectShell,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationV2ShellStreamItemProjectRemoved {
    #[serde(default)]
    pub sequence: i64,
    #[serde(default)]
    pub project_id: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationV2ShellStreamItemThreadUpdated {
    #[serde(default)]
    pub sequence: i64,
    pub thread: OrchestrationV2ThreadShell,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationV2ShellStreamItemThreadRemoved {
    #[serde(default)]
    pub sequence: i64,
    #[serde(default)]
    pub thread_id: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationProjectShell {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub workspace_root: String,
    #[serde(default, deserialize_with = "support::lenient_vec")]
    pub scripts: Vec<ProjectScript>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectScript {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub icon: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelSelection {
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub model: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrchestrationV2ShellThreadStatus {
    #[default]
    Idle,
    Preparing,
    Queued,
    Starting,
    Running,
    Waiting,
    Completed,
    Interrupted,
    Failed,
    Cancelled,
    RolledBack,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationV2PendingRuntimeRequestSummary {
    #[serde(default)]
    pub kind: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationV2ThreadShell {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub provider_instance_id: String,
    #[serde(default)]
    pub model_selection: ModelSelection,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub worktree_path: Option<String>,
    #[serde(default)]
    pub latest_run_id: Option<String>,
    #[serde(default)]
    pub latest_run_requested_at: Option<String>,
    #[serde(default)]
    pub latest_run_started_at: Option<String>,
    #[serde(default)]
    pub latest_run_completed_at: Option<String>,
    #[serde(default)]
    pub active_run_id: Option<String>,
    #[serde(default)]
    pub activity_run_started_at: Option<String>,
    #[serde(default)]
    pub status: OrchestrationV2ShellThreadStatus,
    #[serde(default)]
    pub pending_runtime_request: Option<OrchestrationV2PendingRuntimeRequestSummary>,
    #[serde(default)]
    pub pending_guest_message_count: Option<i64>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub settled_override: Option<String>,
    #[serde(default)]
    pub settled_at: Option<String>,
    #[serde(default)]
    pub unsettled_at: Option<String>,
    #[serde(default)]
    pub snoozed_until: Option<String>,
    #[serde(default)]
    pub snoozed_at: Option<String>,
    #[serde(default)]
    pub pinned_at: Option<String>,
    #[serde(default)]
    pub pin_order_key: Option<String>,
    #[serde(default)]
    pub active_order_key: Option<String>,
    #[serde(default)]
    pub last_visited_at: Option<String>,
}

// ---------------------------------------------------------------------------------------------
// Orchestration v2: thread subscription (`orchestration.subscribeThread`)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationV2SubscribeThreadInput {
    pub thread_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_sequence: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum OrchestrationV2ThreadStreamItem {
    Synchronized,
    Snapshot(OrchestrationV2ThreadStreamItemSnapshot),
    Event(OrchestrationV2ThreadStreamItemEvent),
    Unknown(Value),
}

impl<'de> Deserialize<'de> for OrchestrationV2ThreadStreamItem {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(d)?;
        match support::tag(&v, "kind") {
            Some("synchronized") => Ok(Self::Synchronized),
            Some("snapshot") => support::variant(v, Self::Snapshot),
            Some("event") => support::variant(v, Self::Event),
            _ => Ok(Self::Unknown(v)),
        }
    }
}

/// Thread snapshot payload. `projection` stays as raw JSON so turn items, runs, runtime requests
/// and checkpoints are read leniently without duplicating huge union enums.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationV2ThreadStreamItemSnapshot {
    #[serde(default)]
    pub snapshot_sequence: i64,
    #[serde(default)]
    pub projection: Value,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationV2ThreadStreamItemEvent {
    #[serde(default)]
    pub sequence: i64,
    #[serde(default)]
    pub event: Value,
}

// ---------------------------------------------------------------------------------------------
// Orchestration v2: commands & search
// ---------------------------------------------------------------------------------------------

/// An `OrchestrationV2Command` payload (`{ type, commandId, ... }`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OrchestrationV2Command(pub Value);

impl OrchestrationV2Command {
    /// Wraps a JSON command object after checking it carries non-empty `type` and `commandId`.
    pub fn from_json(value: Value) -> Option<Self> {
        let obj = value.as_object()?;
        let kind = obj.get("type")?.as_str()?;
        let id = obj.get("commandId")?.as_str()?;
        if kind.is_empty() || id.is_empty() {
            return None;
        }
        Some(Self(value))
    }

    pub fn kind(&self) -> Option<&str> {
        self.0.get("type")?.as_str()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationV2CommandReceipt {
    #[serde(default)]
    pub sequence: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationV2SearchThreadsInput {
    pub query: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationV2SearchThreadsResult {
    #[serde(default, deserialize_with = "support::lenient_vec")]
    pub matches: Vec<OrchestrationV2SearchThreadMatch>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationV2SearchThreadMatch {
    #[serde(default)]
    pub thread_id: String,
}

// ---------------------------------------------------------------------------------------------
// VCS status (`subscribeVcsStatus`)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsStatusSubscriptionInput {
    pub cwd: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_remote: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum VcsStatusStreamEvent {
    Snapshot(VcsStatusStreamEventSnapshot),
    LocalUpdated(VcsStatusStreamEventLocalUpdated),
    RemoteUpdated(VcsStatusStreamEventRemoteUpdated),
    Unknown(Value),
}

impl<'de> Deserialize<'de> for VcsStatusStreamEvent {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(d)?;
        match support::tag(&v, "_tag") {
            Some("snapshot") => support::variant(v, Self::Snapshot),
            Some("localUpdated") => support::variant(v, Self::LocalUpdated),
            Some("remoteUpdated") => support::variant(v, Self::RemoteUpdated),
            _ => Ok(Self::Unknown(v)),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsStatusStreamEventSnapshot {
    pub local: VcsStatusLocalResult,
    #[serde(default)]
    pub remote: Option<VcsStatusRemoteResult>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsStatusStreamEventLocalUpdated {
    pub local: VcsStatusLocalResult,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsStatusStreamEventRemoteUpdated {
    #[serde(default)]
    pub remote: Option<VcsStatusRemoteResult>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsStatusLocalResult {
    #[serde(default)]
    pub is_repo: bool,
    #[serde(default)]
    pub source_control_provider: Option<VcsSourceControlProvider>,
    #[serde(default)]
    pub has_primary_remote: bool,
    #[serde(default)]
    pub is_default_ref: bool,
    #[serde(default)]
    pub ref_name: Option<String>,
    #[serde(default)]
    pub has_working_tree_changes: bool,
    #[serde(default)]
    pub working_tree: VcsStatusWorkingTree,
    #[serde(default)]
    pub branch_changes: Option<VcsStatusBranchChanges>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsSourceControlProvider {
    #[serde(default)]
    pub kind: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsStatusWorkingTree {
    #[serde(default)]
    pub insertions: i64,
    #[serde(default)]
    pub deletions: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsStatusBranchChanges {
    #[serde(default)]
    pub base_ref: Option<String>,
    #[serde(default)]
    pub insertions: i64,
    #[serde(default)]
    pub deletions: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsStatusRemoteResult {
    #[serde(default)]
    pub has_upstream: bool,
    #[serde(default)]
    pub ahead_count: i64,
    #[serde(default)]
    pub behind_count: i64,
    #[serde(default)]
    pub ahead_of_default_count: Option<i64>,
    #[serde(default)]
    pub pr: Option<VcsStatusRemotePr>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsStatusRemotePr {
    #[serde(default)]
    pub state: VcsStatusRemoteResultPrState,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VcsStatusRemoteResultPrState {
    #[default]
    Open,
    Closed,
    Merged,
    #[serde(other)]
    Unknown,
}
