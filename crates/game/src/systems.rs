//! Core game systems.

use bevy::prelude::*;

use crate::components::Health;

/// Sets up the initial game state.
pub fn setup(mut commands: Commands) {
    // Spawn a player entity for testing
    commands.spawn((crate::components::Player, Health::new(100)));
}

/// A simple system that ticks every frame.
pub fn tick(mut query: Query<&mut Health>) {
    // Placeholder: just verify we can access components.
    for mut health in &mut query {
        // Example logic: slowly regenerate health
        if health.current < health.max {
            health.current = (health.current + 1).min(health.max);
        }
    }
}
