//! Keyboard input: reward picking, manage-phase swapping, playback speed,
//! and pause.
//!
//! During the reward phase `1`/`2`/`3` pick the offered reward; otherwise
//! they set 0.5×/1×/2× playback speed. `Space` toggles pause at any time.
//! The pacing clock multiplies by the speed factor, so this only writes the
//! resource the playback reads.
//!
//! During the out-of-combat manage phase (`inventory-swap`,
//! `active-potion-use`) the keys are: `Tab` switches the focused list between
//! the loadout, the pack, and the potion belt, `↑`/`↓` move the selection,
//! `U` unequips the selected loadout item into the pack, `E` equips the
//! selected pack item into the loadout (rejection reasons — slot full, pack
//! full, overweight — show in the banner), `P` drinks the selected belt
//! potion, and `Enter` continues to the next wave. Digits and `Space` are
//! inert while managing, since the phase's clock is frozen.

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

/// Applies the digit and pause keys to the playback resource, or the
/// manage-phase keys while the manage phase waits.
pub fn handle_input(keys: Res<ButtonInput<KeyCode>>, mut playback: ResMut<Playback>) {
    if playback.in_manage() {
        handle_manage_input(&keys, &mut playback);
        return;
    }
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

/// The manage-phase keybindings: `Tab` switch, `↑`/`↓` select, `U`
/// unequip, `E` equip, `P` drink, `Enter` continue (see the module docs).
fn handle_manage_input(keys: &ButtonInput<KeyCode>, playback: &mut Playback) {
    if keys.just_pressed(KeyCode::Tab) {
        playback.switch_manage_focus();
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        playback.move_manage_selection(-1);
    }
    if keys.just_pressed(KeyCode::ArrowDown) {
        playback.move_manage_selection(1);
    }
    if keys.just_pressed(KeyCode::KeyU) {
        playback.unequip_selected();
    }
    if keys.just_pressed(KeyCode::KeyE) {
        playback.equip_selected();
    }
    if keys.just_pressed(KeyCode::KeyP) {
        playback.drink_selected();
    }
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
        playback.finish_manage();
    }
}
