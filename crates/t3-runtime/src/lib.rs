//! Connection supervisor and live shell/thread sync into `t3_kernel::Model`.
//!
//! Upstream references at `UPSTREAM`:
//! - `packages/client-runtime/src/connection/supervisor.ts`
//! - `packages/client-runtime/src/state/threads.ts`
//! - `docs/internals/09_connection-runtime.md`

pub mod commands;
mod local_zone;
mod platform;
pub mod project;
pub mod runtime;
pub mod supervisor;
mod session_work;
mod vcs_stream;

pub use local_zone::local_zone;
pub use runtime::{ConnectionPhase, RuntimeConfig, RuntimeHandle, WakeFn};
pub use supervisor::{Effect, Event, FailureKind, State, retry_delay_ms, step};
pub use t3_wire::{Auth, DpopKeyPair};
