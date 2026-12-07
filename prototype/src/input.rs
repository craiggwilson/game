//! Keyboard input: reward picking, playback speed, and pause.
//!
//! During the reward phase `1`/`2`/`3` pick the offered reward; otherwise
//! they set 0.5×/1×/2× playback speed. `Space` toggles pause at any time.
//! The pacing clock multiplies by the speed factor, so this only writes the
//! resource the playback reads.

// Bevy system parameters are always owned by the schedule; the lint's
// by-reference suggestion cannot be expressed in a system signature.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Bevy system parameters must be owned"
)]

use bevy::prelude::*;

use crate::playback::Playback;

/// The playback speed each digit sets outside the reward phase.
const SPEEDS: [f32; 3] = [0.5, 1.0, 2.0];

/// Applies the digit and pause keys to the playback resource.
pub fn handle_input(keys: Res<ButtonInput<KeyCode>>, mut playback: ResMut<Playback>) {
    let digit = if keys.just_pressed(KeyCode::Digit1) {
        Some(0)
    } else if keys.just_pressed(KeyCode::Digit2) {
        Some(1)
    } else if keys.just_pressed(KeyCode::Digit3) {
        Some(2)
    } else {
        None
    };
    if let Some(index) = digit {
        if playback.awaiting_reward() {
            playback.pick_reward(index);
        } else if let Some(speed) = SPEEDS.get(index) {
            playback.speed = *speed;
        }
    }
    if keys.just_pressed(KeyCode::Space) {
        playback.paused = !playback.paused;
    }
}
