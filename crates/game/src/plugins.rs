//! Bevy plugins for the game core.

use bevy::app::Plugin;
use bevy::ecs::schedule::IntoScheduleConfigs;

use crate::systems;

/// The main game plugin.
///
/// Adds all core game systems. This plugin should be added to the `App`
/// before any presentation plugins (like rendering).
pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut bevy::app::App) {
        app.add_systems(bevy::app::Update, systems::tick);
        // Explicit order: expire transformations first, then re-evaluate
        // the uniqueness threshold, then run corruption last so a
        // threshold crossing always takes precedence over corrupting.
        app.add_systems(
            bevy::app::Update,
            (
                systems::transform_tick_system,
                systems::uniqueness_system,
                systems::corruption_system,
            )
                .chain(),
        );
        // The battle exchange reads the same components the lifecycle systems
        // above write, so it runs after them.
        app.add_systems(bevy::app::Update, systems::battle_round_system);
    }
}
