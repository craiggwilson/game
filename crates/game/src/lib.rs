//! # Game Core
//!
//! Core game logic and ECS systems.
//! This crate is presentation-agnostic. It uses Bevy's ECS for data structure
//! but does not include rendering or windowing dependencies.

pub mod components;
pub mod plugins;
pub mod systems;

pub use plugins::GamePlugin;
