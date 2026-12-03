//! The one state type every view and handler sees, and the contract a feature implements.
//!
//! A feature reads [`AppState::model`] (what the server told us), keeps its own UI state in a
//! [`Slots`] entry, and asks for changes by pushing an [`Intent`]. It never talks to the network.

mod feature;
pub mod fixture;
mod intent;
mod model;
mod slots;
mod state;

pub use feature::{Feature, Region, install_registry, registry};
pub use intent::Intent;
pub use model::{Message, MessageRole, Model, Project, ProjectId, Thread, ThreadId, ThreadStatus};
pub use slots::Slots;
pub use state::{AppState, Route, View};
