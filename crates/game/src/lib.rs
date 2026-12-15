//! # Game Core
//!
//! Core game logic and ECS systems.
//! This crate is presentation-agnostic. It uses Bevy's ECS for data structure
//! but does not include rendering or windowing dependencies.

pub mod balance;
pub mod battle;
pub mod catalog;
pub mod combat;
pub mod components;
pub mod itemization;
pub mod items;
pub mod meta;
pub mod plugins;
pub mod potions;
pub mod reward;
pub mod rng;
pub mod rules;
pub mod systems;
pub mod wave;

pub use plugins::GamePlugin;
