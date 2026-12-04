//! The wire to a T3 Code server: `GET /ws`, Effect RPC with `RpcSerialization.layerJson`.
//!
//! - [`envelope`]: the frames (Effect's `rpc/RpcMessage.ts`, the `*Encoded` types).
//! - [`rpc`]: one marker type per method (`rpc::ServerGetConfig`) with its `TAG`, `STREAM`,
//!   `Payload`, `Success` and `Error`.
//! - [`types`]: every type in the contract, named as upstream names it (`types::ServerConfig`).
//! - [`lit`]: one zero-sized type per literal (`lit::Snapshot` only decodes `"snapshot"`).
//! - [`dpop`]: RFC 9449 ES256 DPoP keypair and proof signing (native + wasm32).
//! - [`auth`]: WebSocket URL building, `/oauth/token` exchange, and Bearer/DPoP `wsTicket` minting.
//! - [`framing`]: `\u{001e}`-prefixed large frame splitting and reassembly (`?frameParts=1`).
//! - [`session`]: [`RpcSession`] and [`RpcStream`] over native `tokio-tungstenite` or browser
//!   `web-sys` WebSocket.
//!
//! `rpc`, `types` and `lit` are generated from `contract/contract.json`; see README.md.

pub mod auth;
pub mod dpop;
pub mod envelope;
pub mod error;
pub mod framing;
mod generated;
pub mod protocol;
pub mod rpc;
pub mod session;
pub mod support;
mod transport;

pub use auth::{
    AccessToken, Auth, TokenExchangeOptions, WsTicket, build_ws_url, build_ws_url_with_dpop,
    exchange_bootstrap_token, mint_dpop_ws_ticket, mint_ws_ticket, renew_dpop_access_token,
};
pub use dpop::{DpopKeyPair, DpopPublicJwk};
pub use envelope::{Cause, Exit, FromClient, FromServer, RequestId};
pub use error::{RpcError, SessionError};
pub use generated::{lit, types};
pub use session::{
    ConnectOptions, DEFAULT_OPEN_TIMEOUT, DEFAULT_PING_INTERVAL, DEFAULT_PING_TIMEOUT, RpcSession,
    RpcStream,
};
