//! Error types for WebSocket transport, authentication, and Effect RPC calls.
//!
//! Upstream references at `UPSTREAM`:
//! - `packages/client-runtime/src/rpc/session.ts` (`mapSessionRpcError`, `socketFailure`)
//! - `packages/client-runtime/src/rpc/protocol.ts` (`PING_TIMEOUT`)

use std::fmt;

use serde_json::Value;

/// Transport, auth, framing, or session-level failure.
#[derive(Clone, Debug, PartialEq)]
pub enum SessionError {
    InvalidUrl(String),
    Auth { status: u16, detail: String },
    OpenTimeout,
    PingTimeout { seconds: u64 },
    Transport(String),
    Disconnected(String),
    Protocol(String),
    Serialize(String),
    Decode(String),
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUrl(msg) => write!(f, "invalid server URL: {msg}"),
            Self::Auth { status, detail } => {
                write!(f, "authentication failed (HTTP {status}): {detail}")
            }
            Self::OpenTimeout => write!(f, "WebSocket handshake timed out"),
            Self::PingTimeout { seconds } => {
                write!(f, "server stopped responding for {seconds}s")
            }
            Self::Transport(msg) => write!(f, "transport error: {msg}"),
            Self::Disconnected(msg) => write!(f, "disconnected: {msg}"),
            Self::Protocol(msg) => write!(f, "protocol error: {msg}"),
            Self::Serialize(msg) => write!(f, "serialization error: {msg}"),
            Self::Decode(msg) => write!(f, "decode error: {msg}"),
        }
    }
}

impl std::error::Error for SessionError {}

/// Failure of a single unary or streaming RPC call.
#[derive(Clone, Debug, PartialEq)]
pub enum RpcError<E> {
    /// Typed application error returned in `Cause::Fail`.
    Fail(E),
    /// Unhandled server defect returned in `Cause::Die`.
    Die(Value),
    /// The RPC fiber was interrupted on the server (`Cause::Interrupt`).
    Interrupted,
    /// Underlying session, transport, or JSON decode failure.
    Session(SessionError),
}

impl<E: fmt::Debug> fmt::Display for RpcError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fail(err) => write!(f, "RPC failed: {err:?}"),
            Self::Die(defect) => write!(f, "server defect: {defect}"),
            Self::Interrupted => write!(f, "RPC interrupted"),
            Self::Session(err) => write!(f, "{err}"),
        }
    }
}

impl<E: fmt::Debug> std::error::Error for RpcError<E> {}

impl<E> From<SessionError> for RpcError<E> {
    fn from(err: SessionError) -> Self {
        Self::Session(err)
    }
}
