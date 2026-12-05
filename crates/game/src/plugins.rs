//! Bevy plugins for the game core.

use bevy::app::Plugin;

use crate::systems;

/// The main game plugin.
///
/// Adds all core game systems. This plugin should be added to the `App`
/// before any presentation plugins (like rendering).
pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut bevy::app::App) {
        app.add_systems(bevy::app::Update, (systems::tick,));
    }
}
