//! Keyboard input: playback speed and pause.
//!
//! `1`/`2`/`3` set 0.5×/1×/2× playback speed; `Space` toggles pause. The
//! pacing clock multiplies by the speed factor, so this only writes the
//! resource the playback reads.

// Bevy system parameters are always owned by the schedule; the lint's
// by-reference suggestion cannot be expressed in a system signature.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Bevy system parameters must be owned"
)]

use bevy::prelude::*;

use crate::playback::Playback;

/// Applies the speed and pause keys to the playback resource.
pub fn handle_input(keys: Res<ButtonInput<KeyCode>>, mut playback: ResMut<Playback>) {
    if keys.just_pressed(KeyCode::Digit1) {
        playback.speed = 0.5;
    }
    if keys.just_pressed(KeyCode::Digit2) {
        playback.speed = 1.0;
    }
    if keys.just_pressed(KeyCode::Digit3) {
        playback.speed = 2.0;
    }
    if keys.just_pressed(KeyCode::Space) {
        playback.paused = !playback.paused;
    }
}
