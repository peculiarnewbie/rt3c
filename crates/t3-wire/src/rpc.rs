//! The RPC methods of upstream's `WsRpcGroup`, one marker type per tag.
//!
//! The marker is the tag in PascalCase: `server.getConfig` is [`ServerGetConfig`],
//! `orchestration.subscribeThread` is [`OrchestrationSubscribeThread`]. Each implements [`Rpc`]:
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

pub use crate::generated::rpcs::*;

/// Bounds every generated payload, success and error type meets.
pub trait Wire: Serialize + DeserializeOwned + Clone + Debug + PartialEq + Send + Sync + 'static {}

impl<T: Serialize + DeserializeOwned + Clone + Debug + PartialEq + Send + Sync + 'static> Wire for T {}

pub trait Rpc: 'static {
    /// The method name on the wire (`Request.tag`).
    const TAG: &'static str;
    /// Replies are `Chunk`s of `Success` items, then an `Exit`; otherwise one `Exit`.
    const STREAM: bool;
    /// `Request.payload`. [`crate::support::Empty`] (sent as `{}`) when the method takes none.
    type Payload: Wire;
    /// `Exit.Success.value`, or each item of a `Chunk` for a streaming method.
    type Success: Wire;
    /// `Cause.Fail.error`. Every method can also fail with a defect or an interrupt.
    type Error: Wire;
}

/// A method that answers once.
pub trait Unary: Rpc {}

/// A method that answers with a stream of `Success` items.
pub trait Streaming: Rpc {}

/// A method's tag and kind, for tables ([`ALL`]).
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
