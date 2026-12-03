//! The wire to a T3 Code server: `GET /ws`, Effect RPC with `RpcSerialization.layerJson`.
//!
//! Frames are the encoded forms in Effect's `rpc/RpcMessage.ts`. Method names, payloads and
//! results come from `contract/contract.json`, generated from upstream `packages/contracts`.

pub mod envelope;

pub use envelope::{Cause, Exit, FromClient, FromServer, RequestId};
