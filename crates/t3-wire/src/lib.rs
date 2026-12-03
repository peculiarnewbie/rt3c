//! The wire to a T3 Code server: `GET /ws`, Effect RPC with `RpcSerialization.layerJson`.
//!
//! - [`envelope`]: the frames (Effect's `rpc/RpcMessage.ts`, the `*Encoded` types).
//! - [`rpc`]: one marker type per method (`rpc::ServerGetConfig`) with its `TAG`, `STREAM`,
//!   `Payload`, `Success` and `Error`.
//! - [`types`]: every type in the contract, named as upstream names it (`types::ServerConfig`).
//! - [`lit`]: one zero-sized type per literal (`lit::Snapshot` only decodes `"snapshot"`).
//!
//! `rpc`, `types` and `lit` are generated from `contract/contract.json`; see README.md.

pub mod envelope;
mod generated;
pub mod rpc;
pub mod support;

pub use envelope::{Cause, Exit, FromClient, FromServer, RequestId};
pub use generated::{lit, types};
