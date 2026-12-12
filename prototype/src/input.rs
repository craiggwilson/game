//! Keyboard input: reward picking, manage-phase swapping, between-rounds
//! agency, playback speed, and pause.
//!
//! The inventory (`I`) and log (`L`) toggles work in every phase, and the
//! top panel's buttons mirror the pause, speed, inventory, and log controls
//! (prototype-playable-ui, task 4.2).
//!
//! During the reward phase `1`/`2`/`3` pick the offered reward; otherwise
//! they set 0.5×/1×/2× playback speed. `Space` toggles pause at any time —
//! and during a battle it arms the between-rounds belt pause instead (design
//! decision 4a, `combat-agency`): the next round boundary opens the belt
//! menu rather than advancing.
//!
//! During the out-of-combat manage phase (`inventory-swap`,
//! `active-potion-use`) the keys are: `Tab` switches the focused list between
//! the loadout, the pack, and the potion belt, `↑`/`↓` move the selection,
//! `U` unequips the selected loadout item into the pack, `E` equips the
//! selected pack item into the loadout (rejection reasons — slot full, pack
//! full, overweight — show in the banner), `P` drinks the selected belt
//! potion, `A` flips the autobattle setting the next battle fights with, and
//! `Enter` continues to the next wave. Digits and `Space` are inert while
//! managing, since the phase's clock is frozen.
//!
//! During the between-rounds pause (`combat-agency`) the keys are: digits
//! designate a standing enemy as the volley's target with the setting off, or
//! queue the belt potion at that position with it on; `↑`/`↓` move the belt
//! selection; `P` drinks the selected belt potion immediately (setting off);
//! `Tab` cycles the pack's fire selection and `F` fires the selected carried
//! item's triggered effect (setting off, `active-trigger-use`); `R` retreats
//! the battle in either setting, once per run (`retreat`); and `Enter`
//! resolves the next round.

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
/// manage-phase or between-rounds keys while those phases wait. The
/// inventory (`I`) and log (`L`) toggles work in every phase; the top
/// panel's buttons mirror the pause, speed, inventory, and log controls.
pub fn handle_input(keys: Res<ButtonInput<KeyCode>>, mut playback: ResMut<Playback>) {
    if keys.just_pressed(KeyCode::KeyI) {
        playback.toggle_inventory();
    }
    if keys.just_pressed(KeyCode::KeyL) {
        playback.toggle_log();
    }
    if playback.in_manage() {
        handle_manage_input(&keys, &mut playback);
        return;
    }
    if playback.awaiting_step() {
        handle_step_input(&keys, &mut playback);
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
        // The pause control's shared path: during a battle the pause is the
        // between-rounds belt pause (design decision 4a, `combat-agency`);
        // outside one it freezes the clock.
        playback.toggle_pause();
    }
}

/// The manage-phase keybindings: `Tab` switch, `↑`/`↓` select, `U`
/// unequip, `E` equip, `P` drink, `A` autobattle, `Enter` continue (see the
/// module docs).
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
    if keys.just_pressed(KeyCode::KeyA) {
        playback.toggle_autobattle();
    }
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
        playback.finish_manage();
    }
}

/// The between-rounds keybindings: digits designate (setting off) or queue
/// (setting on), `↑`/`↓` select, `P` drinks (setting off), `Tab` cycles the
/// pack's fire selection and `F` fires the selected carried trigger (setting
/// off, `active-trigger-use`), `R` retreats (either setting, once per run),
/// `Enter` resolves the next round (see the module docs).
fn handle_step_input(keys: &ButtonInput<KeyCode>, playback: &mut Playback) {
    for (key, index) in [
        (KeyCode::Digit1, 0usize),
        (KeyCode::Digit2, 1),
        (KeyCode::Digit3, 2),
    ] {
        if keys.just_pressed(key) {
            if playback.autobattle() {
                playback.step_queue(index);
            } else {
                playback.step_designate(index);
            }
        }
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        playback.move_belt_selection(-1);
    }
    if keys.just_pressed(KeyCode::ArrowDown) {
        playback.move_belt_selection(1);
    }
    if keys.just_pressed(KeyCode::Tab) {
        playback.cycle_pack_selection();
    }
    if keys.just_pressed(KeyCode::KeyF) {
        playback.step_fire();
    }
    if keys.just_pressed(KeyCode::KeyP) {
        playback.drink_step_selected();
    }
    if keys.just_pressed(KeyCode::KeyR) {
        playback.step_retreat();
    }
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
        playback.resume_step();
    }
}
