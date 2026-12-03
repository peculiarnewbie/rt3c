//! The wire to a T3 Code server: `GET /ws`, Effect RPC with `RpcSerialization.layerJson`.
//!
//! - [`envelope`]: the frames (Effect's `rpc/RpcMessage.ts`, the `*Encoded` types).
//! - [`rpc`]: one marker type per method (`rpc::ServerGetConfig`) with its `TAG`, `STREAM`,
//!   `Payload`, `Success` and `Error`.
//! - [`types`]: every type in the contract, named as upstream names it (`types::ServerConfig`).
//! - [`lit`]: one zero-sized type per literal (`lit::Snapshot` only decodes `"snapshot"`).
//! - [`auth`]: WebSocket URL building and `/api/auth/websocket-ticket/rpc` exchange.
//! - [`framing`]: `\u{001e}`-prefixed large frame splitting and reassembly (`?frameParts=1`).
//! - [`session`]: [`RpcSession`] and [`RpcStream`] over native `tokio-tungstenite` or browser
//!   `web-sys` WebSocket.
//!
//! `rpc`, `types` and `lit` are generated from `contract/contract.json`; see README.md.

pub mod auth;
pub mod envelope;
pub mod error;
pub mod framing;
mod generated;
pub mod protocol;
pub mod rpc;
pub mod session;
pub mod support;
mod transport;

pub use auth::{Auth, WsTicket, build_ws_url, mint_ws_ticket};
pub use envelope::{Cause, Exit, FromClient, FromServer, RequestId};
pub use error::{RpcError, SessionError};
pub use generated::{lit, types};
pub use session::{
    ConnectOptions, DEFAULT_OPEN_TIMEOUT, DEFAULT_PING_INTERVAL, DEFAULT_PING_TIMEOUT, RpcSession,
    RpcStream,
};
