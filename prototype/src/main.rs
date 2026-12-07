//! The visual presentation layer for the game.
//!
//! A windowed port of the text POC (`crates/game/examples/gameplay.rs`): a run
//! of generated waves, each battle resolved by the pure rules and replayed on
//! screen with paced timing, and a 1-of-3 reward choice between waves.
//! Stand-in visuals only — rectangles for combatants, bars for Health and
//! shields, cards for the offer, text for the header, log, and epilogue.

mod input;
mod playback;
mod run;
mod scene;

use bevy::prelude::*;
use game::GamePlugin;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        // Harmless here: the core's ECS systems query components the
        // prototype never spawns, so they idle (design decision 7).
        .add_plugins(GamePlugin)
        .insert_resource(playback::Playback::new())
        .add_systems(Startup, scene::setup)
        .add_systems(
            Update,
            (
                input::handle_input,
                playback::advance_playback,
                scene::sync_visuals,
                scene::sync_offer_cards,
                scene::update_foes,
                scene::update_bars,
                scene::update_text,
            )
                .chain(),
        )
        .run();
}
