//! An approval the agent waits on: what it asks to do and how the user may answer.
//!
//! Upstream: `ThreadPendingApproval` in `packages/client-runtime/src/state/threadRequests.ts`,
//! drawn by `apps/web/src/components/chat/TimelinePendingApprovalRow.tsx` (in the timeline) and
//! `ComposerPendingApprovalActions.tsx` (its buttons, in the timeline and above the composer).
//! Push-hooks approvals (`pushHooks`) and decline feedback are not modelled yet.

use super::RequestId;
use super::work_log::WorkIcon;

/// What the agent asks for (`ProviderRequestKind`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ApprovalKind {
    /// `command`: run a shell command.
    #[default]
    Command,
    /// `file-read`.
    FileRead,
    /// `file-change`.
    FileChange,
    /// `permission`: an app permission.
    Permission,
    /// `mcp-elicitation`: access for an app (MCP server).
    AppAccess,
}

impl ApprovalKind {
    /// The row's icon (upstream `APPROVAL_PRESENTATION[kind].icon`).
    pub fn icon(self) -> WorkIcon {
        match self {
            Self::Command => WorkIcon::Terminal,
            Self::FileChange => WorkIcon::SquarePen,
            Self::FileRead => WorkIcon::Eye,
            Self::Permission => WorkIcon::Wrench,
            Self::AppAccess => WorkIcon::Hammer,
        }
    }

    /// The row's accessible name, and its text when the request has no detail.
    pub fn label(self) -> &'static str {
        match self {
            Self::Command => "Command approval",
            Self::FileChange => "File change approval",
            Self::FileRead => "File read approval",
            Self::Permission => "App permission approval",
            Self::AppAccess => "App access approval",
        }
    }

    /// The accessible name of the detail box ("Command", "File to read"...).
    pub fn detail_label(self) -> &'static str {
        match self {
            Self::Command => "Command",
            Self::FileChange => "File change",
            Self::FileRead => "File to read",
            Self::Permission => "Permission request",
            Self::AppAccess => "App access request",
        }
    }
}

/// An answer to an approval (`ProviderApprovalDecision`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ApprovalDecision {
    /// `accept`: approve this once.
    Accept,
    /// `acceptForSession`.
    AcceptForSession,
    /// `acceptAlways`.
    AcceptAlways,
    /// `decline`.
    Decline,
    /// `cancel`: decline and stop the run.
    Cancel,
}

impl ApprovalDecision {
    /// Accept and decline are buttons; the others go in the "More" menu.
    pub fn is_primary(self) -> bool {
        matches!(self, Self::Accept | Self::Decline)
    }
}

/// One way to answer (`ProviderApprovalOption`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalOption {
    pub decision: ApprovalDecision,
    /// The button or menu item text.
    pub label: String,
    /// Shown with a warning icon and as the button's tooltip.
    pub warning: Option<String>,
}

/// The options when the provider offers none (upstream `DEFAULT_APPROVAL_OPTIONS`), in order.
pub fn default_approval_options() -> Vec<ApprovalOption> {
    [
        (ApprovalDecision::Cancel, "Cancel"),
        (ApprovalDecision::Decline, "Decline"),
        (
            ApprovalDecision::AcceptForSession,
            "Always allow this session",
        ),
        (ApprovalDecision::Accept, "Approve"),
    ]
    .into_iter()
    .map(|(decision, label)| ApprovalOption {
        decision,
        label: label.into(),
        warning: None,
    })
    .collect()
}

/// Why a thread with full access still asks (`ProviderApprovalFullAccessOverride`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FullAccessOverride {
    /// `ask_rule`: the user's own ask rule matched.
    AskRule,
    /// `provider_check`: a check the provider always makes.
    ProviderCheck,
}

impl FullAccessOverride {
    /// The link text that opens [`FullAccessOverride::explanation`] (upstream
    /// `FULL_ACCESS_OVERRIDE_QUESTION`).
    pub const QUESTION: &'static str = "Why am I being asked this?";

    /// Upstream `fullAccessOverrideExplanation`.
    pub fn explanation(self) -> &'static str {
        match self {
            Self::AskRule => {
                "Full access skips approvals, but an ask rule in the agent's own settings matches \
                 this action, so it still asks. Remove or narrow that rule to stop these prompts."
            }
            Self::ProviderCheck => {
                "Full access skips approvals, but the agent still stops for a few safety checks \
                 of its own that no setting can skip, such as a delete whose path it can't \
                 verify. T3 Code can't turn these off, so check the request and approve it if \
                 it's what you expect."
            }
        }
    }
}

/// An approval the selected thread waits on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PendingApproval {
    /// Send it back in [`crate::Intent::RespondToApproval`].
    pub request: RequestId,
    pub kind: ApprovalKind,
    pub created_at_ms: i64,
    /// What it asks to run or touch: the command, the file path... Draw it with
    /// [`super::approval_text_parts`] so characters a screen would not draw are named.
    pub detail: Option<String>,
    /// The agent's reason, shown muted under the detail.
    pub reason: Option<String>,
    /// The app asking, for app permission and access requests.
    pub app_name: Option<String>,
    /// The answers, in order: the provider's own, or [`default_approval_options`].
    pub options: Vec<ApprovalOption>,
    /// The provider can still take an answer (`responseCapability === "live"`). When false the
    /// row says "Provider process is gone. Interrupt or restart the run to respond." instead of
    /// showing buttons.
    pub can_respond: bool,
    pub full_access_override: Option<FullAccessOverride>,
}

impl PendingApproval {
    /// The text in the row's detail box: the detail, or the kind's label without one.
    pub fn text(&self) -> &str {
        self.detail
            .as_deref()
            .filter(|d| !d.is_empty())
            .unwrap_or(self.kind.label())
    }

    /// Decline and accept, drawn as buttons, in option order.
    pub fn primary_options(&self) -> impl Iterator<Item = &ApprovalOption> {
        self.options.iter().filter(|o| o.decision.is_primary())
    }

    /// Every other option, behind a "More" menu; empty means no menu.
    pub fn more_options(&self) -> impl Iterator<Item = &ApprovalOption> {
        self.options.iter().filter(|o| !o.decision.is_primary())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_options_split_into_buttons_and_more() {
        let approval = PendingApproval {
            options: default_approval_options(),
            ..PendingApproval::default()
        };
        let primary: Vec<_> = approval
            .primary_options()
            .map(|o| o.label.as_str())
            .collect();
        let more: Vec<_> = approval.more_options().map(|o| o.label.as_str()).collect();
        assert_eq!(primary, ["Decline", "Approve"]);
        assert_eq!(more, ["Cancel", "Always allow this session"]);
        assert_eq!(approval.text(), "Command approval");
    }
}
