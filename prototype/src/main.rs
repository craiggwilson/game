//! The visual presentation layer for the game.
//!
//! A windowed port of the text POC (`crates/game/examples/gameplay.rs`): a run
//! of generated waves, each battle stepped exchange by exchange on a paced
//! clock with the scene reading the live battle directly (design decision 5,
//! `incremental-battle-stepping`), and a 1-of-3 reward choice between waves.
//! Pixel-art sprites for the combatants (prototype-playable-ui), bars for
//! Health and shields, cards for the offer, text for the header, log, and
//! epilogue.

// Bevy system parameters are always owned by the schedule; the lint's
// by-reference suggestion cannot be expressed in a system signature.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Bevy system parameters must be owned"
)]

mod input;
mod playback;
mod run;
mod scene;
mod sprites;

use bevy::asset::AssetPlugin;
use bevy::image::ImagePlugin;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::sprite::{SpritePickingMode, SpritePickingSettings};
use bevy::window::WindowResolution;
use game::GamePlugin;

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        // Winit mis-guesses a 1.5 scale factor on this XWayland/Hyprland
                        // box, so Camera2d would cover only the logical size and render
                        // the fixed world-space layout 1.5x oversized, clipping the
                        // header, log, and speed panels off the edges. Force 1:1 so
                        // physical pixels map straight to world units; 1280x720 frames
                        // the layout's ±620x±345 extent.
                        resolution: WindowResolution::new(1280, 720)
                            .with_scale_factor_override(1.0),
                        ..default()
                    }),
                    ..default()
                })
                // Pin the asset root to the prototype's assets directory with a
                // compile-time absolute path, so sprite loading never depends on the
                // launch directory.
                .set(AssetPlugin {
                    file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/assets").to_owned(),
                    ..default()
                })
                // Every prototype sprite is pixel art: nearest sampling keeps the
                // pixels crisp when scaled up.
                .set(ImagePlugin::default_nearest()),
        )
        // Harmless here: the core's ECS systems query components the
        // prototype never spawns, so they idle (design decision 7).
        .add_plugins(GamePlugin)
        .insert_resource(playback::Playback::new())
        .insert_resource(scene::DragState::default())
        .add_systems(
            Startup,
            (scene::setup, sprites::load_sprites, sprite_picking_settings),
        )
        .add_systems(
            Update,
            (
                input::handle_input,
                playback::advance_playback,
                auto_play,
                agency_hook,
                inventory_hook,
                scene::sync_visuals,
                scene::sync_offer_cards,
                scene::sync_overlay,
                scene::handle_ui_clicks,
                scene::handle_drag_press,
                scene::update_drag,
                scene::update_button_states,
                scene::update_log_visibility,
                scene::update_foes,
                scene::update_bars,
                scene::update_bar_labels,
                scene::update_text,
                screenshot_on_key,
                auto_screenshot,
                playback_logger,
            )
                .chain(),
        )
        // The mouse polish runs after the base-tint owners (design decision
        // 2): the hover toggle reads the picking events and flips the marker,
        // and the end-of-chain tint system composes base + hover + strike
        // flash into each sprite's color. Ordered after the two systems that
        // write the base tint so they never fight over `Sprite.color`.
        .add_systems(
            Update,
            (scene::update_hover, scene::update_tints)
                .chain()
                .after(scene::update_foes)
                .after(scene::update_button_states),
        )
        .run();
}

/// The sprite picking backend hits the scene's solid rectangles by bounding
/// box rather than pixel opacity (prototype-playable-ui, design decision 1).
/// The picking plugins themselves come from `DefaultPlugins` under the
/// `sprite_picking` feature — no manual wiring needed.
fn sprite_picking_settings(mut settings: ResMut<SpritePickingSettings>) {
    settings.picking_mode = SpritePickingMode::BoundingBox;
}

/// Saves a GPU-side screenshot when F12 is pressed, to `PROTO_SHOT` if set
/// or `prototype-shot.png` otherwise. Compositor-independent verification:
/// screen capture under Wayland/XWayland can return stale or black frames,
/// but the renderer's own output is always the truth of what the scene drew.
fn screenshot_on_key(keys: Res<ButtonInput<KeyCode>>, mut commands: Commands) {
    if keys.just_pressed(KeyCode::F12) {
        take_screenshot(&mut commands);
    }
}

/// Schedules one screenshot capture to the `PROTO_SHOT` path (or the default
/// `prototype-shot.png`).
fn take_screenshot(commands: &mut Commands) {
    let path = std::env::var("PROTO_SHOT").unwrap_or_else(|_| String::from("prototype-shot.png"));
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
}

/// Auto-captures the scene at fixed seconds after startup when
/// `PROTO_SHOT_AUTO` lists comma-separated seconds (e.g. `2,8,20`), saving to
/// `PROTO_SHOT` with a numeric suffix before the extension. Deterministic
/// verification without keyboard focus: the window's own clock drives the
/// captures, so no compositor focus is needed.
fn auto_screenshot(
    time: Res<Time>,
    mut commands: Commands,
    mut auto: Local<Option<Vec<(f32, bool)>>>,
) {
    if auto.is_none() {
        *auto = build_auto_schedule();
    }
    let Some(schedule) = auto.as_mut() else {
        return;
    };
    let now = time.elapsed_secs();
    for (index, entry) in schedule.iter_mut().enumerate() {
        if !entry.1 && now >= entry.0 {
            entry.1 = true;
            if let Some(path) = shot_path_with_suffix(index) {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(path));
            }
        }
    }
}

/// The `PROTO_SHOT` path with a numeric suffix before the extension, for the
/// auto-capture schedule; falls back to the default path when unset.
fn shot_path_with_suffix(index: usize) -> Option<String> {
    let base = std::env::var("PROTO_SHOT").ok()?;
    let (stem, ext) = base.rsplit_once('.').unwrap_or((&base, ""));
    Some(format!(
        "{stem}-{index}{}",
        if ext.is_empty() {
            String::new()
        } else {
            format!(".{ext}")
        }
    ))
}

/// Parses `PROTO_SHOT_AUTO` into `(second, taken)` pairs.
fn build_auto_schedule() -> Option<Vec<(f32, bool)>> {
    let raw = std::env::var("PROTO_SHOT_AUTO").ok()?;
    let schedule = raw
        .split(',')
        .filter_map(|part| part.trim().parse::<f32>().ok())
        .map(|at| (at, false))
        .collect::<Vec<_>>();
    (!schedule.is_empty()).then_some(schedule)
}

/// Raises the inventory overlay once at startup when `PROTO_INVENTORY` is
/// set, so a capture run can verify the doll without keyboard focus — the
/// same family as `PROTO_LOG`, `PROTO_SHOT`, and `PROTO_AUTOPLAY`.
fn inventory_hook(mut playback: ResMut<playback::Playback>, mut opened: Local<bool>) {
    if *opened || std::env::var("PROTO_INVENTORY").is_err() {
        return;
    }
    *opened = true;
    playback.toggle_inventory();
}

/// Advances past the input-waiting phases when `PROTO_AUTOPLAY` is set: the
/// reward phase picks the first offer, and the manage phase continues to the
/// next wave. A capture run then reaches later waves without keyboard input —
/// deterministic verification, same family as `PROTO_LOG` and `PROTO_SHOT`.
/// Everything else runs as a player would leave it: battles, round pacing,
/// and the between-rounds agency.
fn auto_play(mut playback: ResMut<playback::Playback>) {
    if std::env::var("PROTO_AUTOPLAY").is_err() {
        return;
    }
    if playback.awaiting_reward() {
        playback.pick_reward(0);
    } else if playback.in_manage() {
        playback.finish_manage();
    }
}

/// Opens the between-rounds agency overlay when `PROTO_AGENCY` is set: it
/// arms the belt pause while a battle is underway, so the next round boundary
/// that leaves the fight `Ongoing` enters the `StepWait` pause. Autoplay does
/// not press `Enter` there, so the run waits on the agency overlay — a capture
/// run can then inspect the between-rounds layout (the strip, the standing
/// foes, and the belt/pack quick slots) without keyboard focus. The same
/// family as `PROTO_LOG`, `PROTO_SHOT`, and `PROTO_INVENTORY`; it is inert
/// without the env var, so the plain `PROTO_AUTOPLAY` wave-progression run is
/// unaffected.
fn agency_hook(mut playback: ResMut<playback::Playback>) {
    if std::env::var("PROTO_AGENCY").is_err() {
        return;
    }
    if playback.has_battle() && !playback.awaiting_step() && !playback.done {
        playback.request_belt_pause();
    }
}

/// Prints the playback phase once per second when `PROTO_LOG` is set, to
/// diagnose a frozen scene: which phase the state machine is in, the wave,
/// and whether the clock is advancing.
fn playback_logger(
    time: Res<Time>,
    playback: Res<playback::Playback>,
    mut log: Local<Option<f32>>,
) {
    if std::env::var("PROTO_LOG").is_err() {
        return;
    }
    let now = time.elapsed_secs();
    if log.is_some_and(|last| now - last < 1.0) {
        return;
    }
    *log = Some(now);
    println!("t={now:.1} {}", playback.debug_summary());
}
