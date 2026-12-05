//! ECS components for the game.

use bevy::ecs::component::Component;

/// Marks an entity as the player.
#[derive(Component, Default)]
pub struct Player;

/// Health component.
#[derive(Component)]
pub struct Health {
    /// Current health points.
    pub current: i32,
    /// Maximum health points.
    pub max: i32,
}

impl Health {
    /// Creates a new `Health` component.
    #[must_use]
    pub const fn new(max: i32) -> Self {
        Self { current: max, max }
    }
}
