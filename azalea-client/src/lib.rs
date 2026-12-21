#![doc = include_str!("../README.md")]
#![feature(error_generic_member_access)]
#![allow(clippy::type_complexity, reason = "Bevy Query types")]

mod client;
pub mod local_player;
pub mod ping;
pub mod player;
mod plugins;

#[cfg(feature = "log")]
#[doc(hidden)]
pub mod test_utils;

#[doc(hidden)]
#[deprecated = "moved to `account_protocol::account::Account`."]
pub type Account = azalea_protocol::account::Account;
#[doc(hidden)]
pub mod account {
    #[deprecated = "moved to `account_protocol::account::Account`."]
    pub type Account = azalea_protocol::account::Account;
}

pub use azalea_physics::client_movement::{ClientMovementState, SprintDirection, WalkDirection};
#[deprecated = "renamed to `ClientMovementState`."]
pub type PhysicsState = ClientMovementState;

pub use azalea_protocol::common::client_information::ClientInformation;
// Re-export bevy-tasks so plugins can make sure that they're using the same
// version.
pub use bevy_tasks;
pub use client::{
    InConfigState, InGameState, JoinedClientBundle, LocalPlayerBundle, run_schedule_loop,
    start_ecs_runner,
};
pub use movement::{StartSprintEvent, StartWalkEvent};
pub use plugins::*;
