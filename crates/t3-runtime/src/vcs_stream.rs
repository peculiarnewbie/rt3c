//! The runtime loop's `subscribeVcsStatus` subscription for the selected thread's folder.
//! Upstream's thread details card subscribes with `vcsEnvironment.status({ cwd: gitCwd })`
//! (remote status included) while the thread is open.

use t3_kernel::ThreadId;
use t3_wire::types::VcsStatusSubscriptionInput;
use t3_wire::{RpcSession, RpcStream, rpc};

use crate::project::CwdIndex;

/// The thread and folder the subscription is for, and the stream while it is open. A stream the
/// server ended or refused stays closed (`stream: None`) until the thread or its folder changes,
/// so a failing folder is not asked again on every loop turn.
pub(crate) struct VcsStream {
    thread: ThreadId,
    cwd: String,
    stream: Option<RpcStream<rpc::SubscribeVcsStatus>>,
}

impl VcsStream {
    pub(crate) fn stream_mut(&mut self) -> Option<&mut RpcStream<rpc::SubscribeVcsStatus>> {
        self.stream.as_mut()
    }

    pub(crate) fn thread(&self) -> &ThreadId {
        &self.thread
    }

    pub(crate) fn close(&mut self) {
        self.stream = None;
    }
}

/// Keeps `vcs` on the selected thread's folder: opens a new subscription when the thread or its
/// folder changes, and drops it with no thread selected or no folder known yet.
pub(crate) async fn sync_vcs_stream(
    session: &RpcSession,
    cwds: &CwdIndex,
    selected: Option<&ThreadId>,
    vcs: &mut Option<VcsStream>,
) {
    let Some((thread, cwd)) = selected.and_then(|t| Some((t.clone(), cwds.cwd_for(&t.0)?))) else {
        *vcs = None;
        return;
    };
    if vcs
        .as_ref()
        .is_some_and(|v| v.thread == thread && v.cwd == cwd)
    {
        return;
    }
    let input = VcsStatusSubscriptionInput {
        cwd: cwd.clone(),
        include_remote: None,
    };
    let stream = session.stream::<rpc::SubscribeVcsStatus>(&input).await.ok();
    *vcs = Some(VcsStream {
        thread,
        cwd,
        stream,
    });
}
