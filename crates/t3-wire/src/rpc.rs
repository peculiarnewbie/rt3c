//! Hand-written RPC marker types for the T3 Code WebSocket methods rt3c uses.
//!
//! Upstream: `packages/contracts/src/rpc.ts` (`WsRpcGroup`) at `UPSTREAM`.
//!
//! ```
//! use t3_wire::rpc::{OrchestrationSubscribeThread, Rpc, ServerGetConfig};
//!
//! assert_eq!(ServerGetConfig::TAG, "server.getConfig");
//! assert!(!ServerGetConfig::STREAM);
//! let _config: Option<<ServerGetConfig as Rpc>::Success> = None; // t3_wire::types::ServerConfig
//! assert!(OrchestrationSubscribeThread::STREAM);
//! ```
//!
//! Callers bound on [`Unary`] or [`Streaming`], so a stream can't be awaited as one reply.

use std::fmt::Debug;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::support::Empty;
use crate::types;

/// Bounds every wire payload, success and error type meets.
pub trait Wire: Serialize + DeserializeOwned + Clone + Debug + PartialEq + Send + Sync + 'static {}

impl<T: Serialize + DeserializeOwned + Clone + Debug + PartialEq + Send + Sync + 'static> Wire
    for T
{
}

pub trait Rpc: 'static {
    /// The method name on the wire (`Request.tag`).
    const TAG: &'static str;
    /// Replies are `Chunk`s of `Success` items, then an `Exit`; otherwise one `Exit`.
    const STREAM: bool;
    /// `Request.payload`. [`Empty`] (sent as `{}`) when the method takes none.
    type Payload: Wire;
    /// `Exit.Success.value`, or each item of a `Chunk` for a streaming method.
    type Success: Wire;
    /// `Cause.Fail.error`. Kept as [`Value`] so new server error tags never break decoding.
    type Error: Wire;
}

/// A method that answers once.
pub trait Unary: Rpc {}

/// A method that answers with a stream of `Success` items.
pub trait Streaming: Rpc {}

/// A method's tag and kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RpcMeta {
    pub tag: &'static str,
    pub stream: bool,
}

impl RpcMeta {
    pub const fn new(tag: &'static str, stream: bool) -> Self {
        RpcMeta { tag, stream }
    }
}

macro_rules! define_rpc {
    ($name:ident, $tag:literal, unary, $payload:ty, $success:ty) => {
        #[derive(Clone, Copy, Debug)]
        pub struct $name;
        impl Rpc for $name {
            const TAG: &'static str = $tag;
            const STREAM: bool = false;
            type Payload = $payload;
            type Success = $success;
            type Error = Value;
        }
        impl Unary for $name {}
    };
    ($name:ident, $tag:literal, stream, $payload:ty, $success:ty) => {
        #[derive(Clone, Copy, Debug)]
        pub struct $name;
        impl Rpc for $name {
            const TAG: &'static str = $tag;
            const STREAM: bool = true;
            type Payload = $payload;
            type Success = $success;
            type Error = Value;
        }
        impl Streaming for $name {}
    };
}

define_rpc!(ServerGetConfig, "server.getConfig", unary, Empty, types::ServerConfig);
define_rpc!(ServerGetSettings, "server.getSettings", unary, Empty, Value);
define_rpc!(ServerProbe, "server.probe", unary, Empty, types::ServerProbeResult);
define_rpc!(ProjectsEnsureScratch, "projects.ensureScratch", unary, Empty, types::ProjectsEnsureScratchResult);
define_rpc!(
    OrchestrationDispatchCommand,
    "orchestration.dispatchCommand",
    unary,
    types::OrchestrationV2Command,
    types::OrchestrationV2CommandReceipt
);
define_rpc!(
    OrchestrationGetThreadProjection,
    "orchestration.getThreadProjection",
    unary,
    Value,
    Value
);
define_rpc!(
    OrchestrationSearchThreads,
    "orchestration.searchThreads",
    unary,
    types::OrchestrationV2SearchThreadsInput,
    types::OrchestrationV2SearchThreadsResult
);
define_rpc!(
    OrchestrationSubscribeShell,
    "orchestration.subscribeShell",
    stream,
    types::OrchestrationV2SubscribeShellInput,
    types::OrchestrationV2ShellStreamItem
);
define_rpc!(
    OrchestrationSubscribeThread,
    "orchestration.subscribeThread",
    stream,
    types::OrchestrationV2SubscribeThreadInput,
    types::OrchestrationV2ThreadStreamItem
);
define_rpc!(SubscribeServerLifecycle, "subscribeServerLifecycle", stream, Empty, Value);
define_rpc!(
    SubscribeVcsStatus,
    "subscribeVcsStatus",
    stream,
    types::VcsStatusSubscriptionInput,
    types::VcsStatusStreamEvent
);
