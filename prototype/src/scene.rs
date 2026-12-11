//! Stand-in rendering: a five-panel layout tiling the window —
//!
//! - **top**: the wave title and the playback speed/pause indicator;
//! - **left**: the player's name, Health/physical/magical bars (each labeled
//!   with its current and starting amounts), and the carried inventory;
//! - **center**: the battle's combatants, or the reward offer, or the
//!   manage/agency banner as an opaque overlay;
//! - **right**: each enemy's name and labeled bars;
//! - **bottom**: the battle log.
//!
//! The scene reads the [`Playback`] resource every frame and pushes values
//! into Bevy entities; all logic lives in playback, none here.

// Bevy system parameters are always owned by the schedule; the lint's
// by-reference suggestion cannot be expressed in a system signature.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Bevy system parameters must be owned"
)]

use bevy::camera::ScalingMode;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use game::battle::BattleCombatant;

use crate::playback::{Layer, Playback};
use crate::run;

// ===== design space =====
// The layout is authored in a fixed 1280x720 world extent (x -640..640,
// y -360..360). The window manager tiles and resizes the window to whatever
// size its layout dictates, so the camera pins this extent and stretches it
// to fill the window; a fixed world-space layout otherwise sits centered with
// margins (or clips) as the window grows.
const DESIGN_WIDTH: f32 = 1280.0;
const DESIGN_HEIGHT: f32 = 720.0;

// ===== panel geometry =====
// Each panel is a (center_x, center_y, width, height) rectangle; the five
// tile the design extent (x -640..640, y -360..360).
const TOP_PANEL: (f32, f32, f32, f32) = (0.0, 336.0, 1280.0, 48.0);
const BOTTOM_PANEL: (f32, f32, f32, f32) = (0.0, -285.0, 1280.0, 150.0);
const LEFT_PANEL: (f32, f32, f32, f32) = (-515.0, 51.0, 250.0, 522.0);
const RIGHT_PANEL: (f32, f32, f32, f32) = (515.0, 51.0, 250.0, 522.0);
const CENTER_PANEL: (f32, f32, f32, f32) = (0.0, 51.0, 780.0, 522.0);

// ===== colors =====
// The frame is a distinct near-black so a layout that fails to fill the
// window shows margins; the panels sit above it and the center stage above
// those, each a clearly different shade.
const CLEAR_COLOR: Color = Color::srgb(0.04, 0.04, 0.05);
const PANEL_COLOR: Color = Color::srgb(0.11, 0.12, 0.14);
const STAGE_COLOR: Color = Color::srgb(0.16, 0.17, 0.2);
const OVERLAY_COLOR: Color = Color::srgb(0.07, 0.08, 0.1);
const PLAYER_COLOR: Color = Color::srgb(0.3, 0.7, 0.35);
const FOE_COLOR: Color = Color::srgb(0.75, 0.25, 0.25);
const FALLEN_COLOR: Color = Color::srgb(0.35, 0.35, 0.35);
const BAR_BACKDROP: Color = Color::srgb(0.12, 0.12, 0.14);
const TEXT_MAIN: Color = Color::srgb(0.95, 0.95, 0.9);
const TEXT_DIM: Color = Color::srgb(0.6, 0.65, 0.7);
const TEXT_LOG: Color = Color::srgb(0.8, 0.85, 0.9);
const TEXT_INVENTORY: Color = Color::srgb(0.85, 0.87, 0.8);
const TEXT_OVERLAY: Color = Color::srgb(0.95, 0.9, 0.7);

// ===== combatants =====
const SPRITE_WIDTH: f32 = 90.0;
const SPRITE_HEIGHT: f32 = 140.0;
const UNIT_Y: f32 = 20.0;
const PLAYER_X: f32 = -300.0;
/// The enemy area's x extent within the center stage, across which the
/// enemies are spread evenly.
const FOE_AREA_X0: f32 = -40.0;
const FOE_AREA_X1: f32 = 380.0;

// ===== side-panel bars =====
const BAR_HEIGHT: f32 = 10.0;
const SIDE_BAR_WIDTH: f32 = 200.0;
const LEFT_NAME_X: f32 = -628.0;
const LEFT_NAME_Y: f32 = 292.0;
const LEFT_BAR_X: f32 = -628.0;
const LEFT_HP_Y: f32 = 258.0;
const LEFT_PHY_Y: f32 = 224.0;
const LEFT_MAG_Y: f32 = 190.0;
const LEFT_INVENTORY_Y: f32 = 158.0;
const RIGHT_NAME_X: f32 = 402.0;
const RIGHT_BAR_X: f32 = 402.0;
const RIGHT_FIRST_Y: f32 = 288.0;
const RIGHT_BLOCK: f32 = 100.0;

// ===== log and rewards =====
/// How many log lines stay visible.
const LOG_LINES: usize = 9;
const CARD_WIDTH: f32 = 700.0;
const CARD_HEIGHT: f32 = 120.0;
const CARD_FIRST_Y: f32 = 150.0;
const CARD_STEP: f32 = 140.0;

/// Marks the root entities of the current battle's visuals.
#[derive(Component)]
pub struct BattleRoot;

/// Marks the entities of one reward offer card (backdrop plus label).
#[derive(Component)]
pub struct OfferCard;

/// Marks one enemy's sprite, keyed by the enemy's stable id.
#[derive(Component)]
pub struct FoeSprite {
    /// The enemy's stable id — its position at battle construction.
    id: usize,
}

/// Marks every visual entity belonging to one enemy — sprite, name, and
/// side-panel bars — so the formation's visuals can be cleared when the
/// battle collects the fallen (design decision 5,
/// `incremental-battle-stepping`).
#[derive(Component)]
pub struct FoeVisual {
    /// The enemy's stable id.
    id: usize,
}

/// Which combatant a bar or label reads.
#[derive(Component, Clone, Copy)]
pub enum Owner {
    /// The player.
    Player,
    /// The enemy with this id.
    Foe(usize),
}

/// A bar's fill, sized and slid by the playback each frame.
#[derive(Component)]
pub struct BarFill {
    /// Bar center x at full width.
    base_x: f32,
    /// Which pool the bar shows.
    layer: Layer,
    /// Which combatant the bar reads.
    owner: Owner,
    /// Bar width in pixels.
    width: f32,
}

/// A bar's numeric label ("HP 12/15"), refreshed from the playback.
#[derive(Component)]
pub struct BarLabel {
    /// Which pool the label shows.
    layer: Layer,
    /// Which combatant the label reads.
    owner: Owner,
}

/// Which persistent text panel an entity is.
#[derive(Component)]
pub enum PanelText {
    /// The top panel's wave title.
    TopTitle,
    /// The top panel's speed/pause indicator.
    TopSpeed,
    /// The bottom panel's battle log.
    BottomLog,
    /// The left panel's inventory.
    LeftInventory,
}

/// Marks the center overlay's opaque backdrop (the manage/agency banner).
#[derive(Component)]
pub struct Overlay;

/// Marks the overlay's text label specifically.
#[derive(Component)]
pub struct OverlayLabel;

/// Spawns the camera and the persistent panel chrome.
pub fn setup(mut commands: Commands) {
    // A near-black distinct from every panel, so any margin left by the layout
    // not filling the window shows up as a frame in captures.
    commands.insert_resource(ClearColor(CLEAR_COLOR));
    // Pin the orthographic extent to the design resolution and stretch it to
    // the window, so the fixed panel layout fills whatever size the window
    // manager gives; supplying the `Projection` here overrides the default
    // `Camera2d` requires (which scales to the window and would leave margins).
    commands.spawn((
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::Fixed {
                width: DESIGN_WIDTH,
                height: DESIGN_HEIGHT,
            },
            ..OrthographicProjection::default_2d()
        }),
    ));
    spawn_panel_bg(&mut commands, TOP_PANEL, PANEL_COLOR);
    spawn_panel_bg(&mut commands, BOTTOM_PANEL, PANEL_COLOR);
    spawn_panel_bg(&mut commands, LEFT_PANEL, PANEL_COLOR);
    spawn_panel_bg(&mut commands, RIGHT_PANEL, PANEL_COLOR);
    spawn_panel_bg(&mut commands, CENTER_PANEL, STAGE_COLOR);
    spawn_panel_text(
        &mut commands,
        PanelText::TopTitle,
        (-625.0, 336.0),
        PanelTextStyle {
            anchor: Anchor::CENTER_LEFT,
            size: 20.0,
            color: TEXT_MAIN,
        },
    );
    spawn_panel_text(
        &mut commands,
        PanelText::TopSpeed,
        (625.0, 336.0),
        PanelTextStyle {
            anchor: Anchor::CENTER_RIGHT,
            size: 14.0,
            color: TEXT_DIM,
        },
    );
    spawn_panel_text(
        &mut commands,
        PanelText::BottomLog,
        (-625.0, -218.0),
        PanelTextStyle {
            anchor: Anchor::TOP_LEFT,
            size: 12.0,
            color: TEXT_LOG,
        },
    );
    spawn_panel_text(
        &mut commands,
        PanelText::LeftInventory,
        (LEFT_BAR_X, LEFT_INVENTORY_Y),
        PanelTextStyle {
            anchor: Anchor::TOP_LEFT,
            size: 12.0,
            color: TEXT_INVENTORY,
        },
    );
}

/// Spawns one panel's background rectangle.
fn spawn_panel_bg(commands: &mut Commands, rect: (f32, f32, f32, f32), color: Color) {
    commands.spawn((
        Sprite {
            color,
            custom_size: Some(Vec2::new(rect.2, rect.3)),
            ..default()
        },
        Transform::from_xyz(rect.0, rect.1, -10.0),
    ));
}

/// The presentation of a persistent text panel.
struct PanelTextStyle {
    /// Where the text's transform sits relative to its content.
    anchor: Anchor,
    /// Font size in pixels.
    size: f32,
    /// Text color.
    color: Color,
}

/// Spawns one persistent text panel.
fn spawn_panel_text(
    commands: &mut Commands,
    panel: PanelText,
    pos: (f32, f32),
    style: PanelTextStyle,
) {
    commands.spawn((
        panel,
        Text2d(String::new()),
        TextFont {
            font_size: FontSize::Px(style.size),
            ..default()
        },
        TextColor(style.color),
        style.anchor,
        Transform::from_xyz(pos.0, pos.1, 1.0),
    ));
}

/// Rebuilds the battle visuals whenever the playback bumps its generation.
pub fn sync_visuals(
    mut commands: Commands,
    playback: Res<Playback>,
    roots: Query<Entity, With<BattleRoot>>,
    mut built: Local<u32>,
) {
    if *built == playback.views_generation {
        return;
    }
    *built = playback.views_generation;
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    if playback.has_battle() {
        spawn_battlers(&mut commands, &playback);
    }
}

/// Rebuilds the reward offer cards whenever the playback bumps its offers
/// generation: the prompt and three stacked cards while the reward phase
/// waits, none otherwise.
pub fn sync_offer_cards(
    mut commands: Commands,
    playback: Res<Playback>,
    cards: Query<Entity, With<OfferCard>>,
    mut built: Local<u32>,
) {
    if *built == playback.offers_generation {
        return;
    }
    *built = playback.offers_generation;
    for entity in &cards {
        commands.entity(entity).despawn();
    }
    if playback.awaiting_reward() {
        spawn_reward(&mut commands, &playback);
    }
}

/// Shows the center overlay (the manage/agency banner) while the phase wants
/// it and keeps its text current; the opaque backdrop hides the combatants.
pub fn sync_overlay(
    mut commands: Commands,
    playback: Res<Playback>,
    overlay: Query<Entity, With<Overlay>>,
    mut labels: Query<&mut Text2d, With<OverlayLabel>>,
    mut shown: Local<bool>,
) {
    let want = playback.in_manage() || playback.awaiting_step() || playback.done;
    if want != *shown {
        *shown = want;
        for entity in &overlay {
            commands.entity(entity).despawn();
        }
        if want {
            spawn_overlay(&mut commands, &playback);
        }
    } else if want {
        let banner = &playback.banner;
        for mut label in &mut labels {
            if label.0 != *banner {
                label.0.clear();
                label.0.push_str(banner);
            }
        }
    }
}

/// Recolors fallen enemies grey: one is standing while the battle still
/// holds it at above-zero Health.
pub fn update_foes(mut sprites: Query<(&FoeSprite, &mut Sprite)>, playback: Res<Playback>) {
    for (foe, mut sprite) in &mut sprites {
        let standing = playback.battle().is_some_and(|battle| {
            battle
                .enemies
                .iter()
                .any(|enemy| enemy.id == foe.id && enemy.combatant.health.current > 0)
        });
        sprite.color = if standing { FOE_COLOR } else { FALLEN_COLOR };
    }
}

/// Despawns the visuals of foes the battle has collected: the formation
/// shrinks as the fallen are cleared, and the scene shows exactly the
/// standing foes (design decision 5, `incremental-battle-stepping`).
pub fn despawn_collected_foes(
    mut commands: Commands,
    playback: Res<Playback>,
    foes: Query<(Entity, &FoeVisual)>,
) {
    let Some(battle) = playback.battle() else {
        return;
    };
    for (entity, foe) in &foes {
        let standing = battle.enemies.iter().any(|enemy| enemy.id == foe.id);
        if !standing {
            commands.entity(entity).despawn();
        }
    }
}

/// Slides and shrinks each bar fill to match the live battle's values.
pub fn update_bars(mut fills: Query<(&BarFill, &mut Transform)>, playback: Res<Playback>) {
    for (bar, mut transform) in &mut fills {
        let Some(values) = bar_values(&playback, &bar.owner, bar.layer) else {
            continue;
        };
        let fraction = fraction(values);
        transform.scale.x = fraction;
        transform.translation.x = bar.base_x - bar.width * (1.0 - fraction) / 2.0;
    }
}

/// Refreshes each bar's numeric label from the live battle's values.
pub fn update_bar_labels(mut labels: Query<(&BarLabel, &mut Text2d)>, playback: Res<Playback>) {
    for (label, mut text) in &mut labels {
        let Some(values) = bar_values(&playback, &label.owner, label.layer) else {
            continue;
        };
        let next = bar_label_text(values, label.layer);
        if text.0 != next {
            text.0.clear();
            text.0.push_str(&next);
        }
    }
}

/// The live bar values — current and maximum — for one owner and layer, or
/// `None` when the combatant is gone from the battle (design decision 5,
/// `incremental-battle-stepping`).
fn bar_values(playback: &Playback, owner: &Owner, layer: Layer) -> Option<(i32, i32)> {
    match owner {
        Owner::Player => Some(combatant_values(
            &playback.battle()?.player.combatant,
            layer,
        )),
        Owner::Foe(id) => {
            let battle = playback.battle()?;
            let foe = battle.enemies.iter().find(|enemy| enemy.id == *id)?;
            Some(combatant_values(&foe.combatant, layer))
        }
    }
}

/// The current and maximum amounts of `layer` for one combatant.
const fn combatant_values(combatant: &BattleCombatant, layer: Layer) -> (i32, i32) {
    match layer {
        Layer::Health => (combatant.health.current, combatant.health.max),
        Layer::Physical => (
            combatant.physical_shield.current,
            combatant.physical_shield.max,
        ),
        Layer::Magical => (
            combatant.magical_shield.current,
            combatant.magical_shield.max,
        ),
    }
}

/// The fraction of a bar's layer remaining, clamped to the bar's 0..1 range.
fn fraction(values: (i32, i32)) -> f32 {
    let (current, max) = values;
    if max <= 0 {
        return 0.0;
    }
    let ratio = f64::from(current.max(0)) / f64::from(max);
    // The ratio is in 0..=1, so the f64→f32 narrowing cannot drop anything meaningful.
    #[allow(clippy::cast_possible_truncation, reason = "ratio is in 0..=1")]
    let fraction = ratio as f32;
    fraction.clamp(0.0, 1.0)
}

/// Pushes the playback's strings into the text panels, only on change.
pub fn update_text(mut texts: Query<(&mut Text2d, &PanelText)>, playback: Res<Playback>) {
    let title = playback.wave_title();
    let speed = speed_label(&playback);
    let log = visible_log(&playback);
    let inventory = playback.inventory_panel();
    for (mut node, panel) in &mut texts {
        let next: &str = match panel {
            PanelText::TopTitle => &title,
            PanelText::TopSpeed => &speed,
            PanelText::BottomLog => &log,
            PanelText::LeftInventory => &inventory,
        };
        if node.0 != next {
            node.0.clear();
            node.0.push_str(next);
        }
    }
}

/// The most recent log lines, oldest first, joined for display.
fn visible_log(playback: &Playback) -> String {
    playback
        .log
        .iter()
        .rev()
        .take(LOG_LINES)
        .rev()
        .cloned()
        .collect::<Vec<_>>()
        .join("\n")
}

/// The speed/pause indicator line.
fn speed_label(playback: &Playback) -> String {
    if playback.awaiting_step() {
        // The between-rounds pause: digits act, Enter continues.
        return "[digits act · ↑/↓ select · enter continue]".to_owned();
    }
    let state = if playback.paused { "PAUSED" } else { "playing" };
    let digits = if playback.awaiting_reward() {
        "pick"
    } else {
        "speed"
    };
    format!(
        "{}× {}   [1/2/3 {digits} · space pause]",
        playback.speed, state
    )
}

/// The numeric label for a bar: its abbreviation and current/starting amounts.
fn bar_label_text(values: (i32, i32), layer: Layer) -> String {
    let (current, max) = values;
    let name = match layer {
        Layer::Health => "HP",
        Layer::Physical => "Phy",
        Layer::Magical => "Mag",
    };
    format!("{name} {current}/{max}")
}

/// The center x of the enemy at `index`, spread evenly across the enemy area.
fn foe_x(index: usize, count: usize) -> f32 {
    if count == 0 {
        return FOE_AREA_X0;
    }
    let count = f32::from(u16::try_from(count).unwrap_or_default());
    let index = f32::from(u16::try_from(index).unwrap_or_default());
    let span = FOE_AREA_X1 - FOE_AREA_X0;
    FOE_AREA_X0 + span * (index + 0.5) / count
}

/// Spawns the player, the enemies, and the side panels' bars and names.
fn spawn_battlers(commands: &mut Commands, playback: &Playback) {
    spawn_center_units(commands, playback);
    spawn_player_side(commands);
    spawn_foe_sides(commands, playback);
}

/// Spawns the player's and enemies' sprites in the center stage, keyed by
/// each enemy's stable id.
fn spawn_center_units(commands: &mut Commands, playback: &Playback) {
    spawn_unit_sprite(commands, PLAYER_X, PLAYER_COLOR, None);
    let Some(battle) = playback.battle() else {
        return;
    };
    let count = battle.enemies.len();
    for (index, foe) in battle.enemies.iter().enumerate() {
        spawn_unit_sprite(commands, foe_x(index, count), FOE_COLOR, Some(foe.id));
    }
}

/// Spawns one combatant's sprite in the center stage.
fn spawn_unit_sprite(commands: &mut Commands, x: f32, color: Color, foe: Option<usize>) {
    let transform = Transform::from_xyz(x, UNIT_Y, 0.0);
    if let Some(id) = foe {
        commands.spawn((
            BattleRoot,
            FoeSprite { id },
            FoeVisual { id },
            sprite(color),
            transform,
        ));
    } else {
        commands.spawn((BattleRoot, sprite(color), transform));
    }
}

/// A combatant's sprite body.
fn sprite(color: Color) -> Sprite {
    Sprite {
        color,
        custom_size: Some(Vec2::new(SPRITE_WIDTH, SPRITE_HEIGHT)),
        ..default()
    }
}

/// Spawns the player's name and bars in the left panel.
fn spawn_player_side(commands: &mut Commands) {
    spawn_side_name(commands, "You", LEFT_NAME_X, LEFT_NAME_Y, None);
    spawn_side_bar(
        commands,
        Owner::Player,
        LEFT_BAR_X,
        LEFT_HP_Y,
        Layer::Health,
    );
    spawn_side_bar(
        commands,
        Owner::Player,
        LEFT_BAR_X,
        LEFT_PHY_Y,
        Layer::Physical,
    );
    spawn_side_bar(
        commands,
        Owner::Player,
        LEFT_BAR_X,
        LEFT_MAG_Y,
        Layer::Magical,
    );
}

/// Spawns each standing enemy's name and bars in the right panel, stacked
/// by formation position at battle start.
fn spawn_foe_sides(commands: &mut Commands, playback: &Playback) {
    let Some(battle) = playback.battle() else {
        return;
    };
    for (index, foe) in battle.enemies.iter().enumerate() {
        let offset = f32::from(u16::try_from(index).unwrap_or_default()) * RIGHT_BLOCK;
        let y_base = RIGHT_FIRST_Y - offset;
        let owner = Owner::Foe(foe.id);
        spawn_side_name(commands, foe.entry.name, RIGHT_NAME_X, y_base, Some(foe.id));
        spawn_side_bar(commands, owner, RIGHT_BAR_X, y_base - 30.0, Layer::Health);
        spawn_side_bar(commands, owner, RIGHT_BAR_X, y_base - 58.0, Layer::Physical);
        spawn_side_bar(commands, owner, RIGHT_BAR_X, y_base - 86.0, Layer::Magical);
    }
}

/// Spawns a side panel's combatant name label, marked with the enemy's id
/// when it belongs to one. The label's color follows the foe marker: a side
/// name is either the player's or one enemy's.
fn spawn_side_name(commands: &mut Commands, name: &str, x: f32, y: f32, foe: Option<usize>) {
    let color = if foe.is_some() {
        FOE_COLOR
    } else {
        PLAYER_COLOR
    };
    let mut entity = commands.spawn((
        BattleRoot,
        Text2d(name.to_owned()),
        TextFont {
            font_size: FontSize::Px(14.0),
            ..default()
        },
        TextColor(color),
        Anchor::CENTER_LEFT,
        Transform::from_xyz(x, y, 1.0),
    ));
    if let Some(id) = foe {
        entity.insert(FoeVisual { id });
    }
}

/// Spawns one side-panel bar: backdrop, fill, and numeric label — each
/// marked with the enemy's id when the bar belongs to one.
fn spawn_side_bar(commands: &mut Commands, owner: Owner, x: f32, y: f32, layer: Layer) {
    let center_x = x + SIDE_BAR_WIDTH / 2.0;
    let foe = match owner {
        Owner::Player => None,
        Owner::Foe(id) => Some(id),
    };
    let mut backdrop = commands.spawn((
        BattleRoot,
        Sprite {
            color: BAR_BACKDROP,
            custom_size: Some(Vec2::new(SIDE_BAR_WIDTH, BAR_HEIGHT)),
            ..default()
        },
        Transform::from_xyz(center_x, y, -5.0),
    ));
    if let Some(id) = foe {
        backdrop.insert(FoeVisual { id });
    }
    let mut fill = commands.spawn((
        BattleRoot,
        BarFill {
            base_x: center_x,
            layer,
            owner,
            width: SIDE_BAR_WIDTH,
        },
        Sprite {
            color: bar_color(layer),
            custom_size: Some(Vec2::new(SIDE_BAR_WIDTH, BAR_HEIGHT)),
            ..default()
        },
        Transform::from_xyz(center_x, y, -4.0),
    ));
    if let Some(id) = foe {
        fill.insert(FoeVisual { id });
    }
    let mut label = commands.spawn((
        BattleRoot,
        BarLabel { layer, owner },
        Text2d(String::new()),
        TextFont {
            font_size: FontSize::Px(12.0),
            ..default()
        },
        TextColor(TEXT_MAIN),
        Anchor::CENTER_LEFT,
        Transform::from_xyz(x, y + 15.0, 1.0),
    ));
    if let Some(id) = foe {
        label.insert(FoeVisual { id });
    }
}

/// The bar fill color for a layer.
const fn bar_color(layer: Layer) -> Color {
    match layer {
        Layer::Health => Color::srgb(0.3, 0.8, 0.3),
        Layer::Physical => Color::srgb(0.4, 0.6, 0.9),
        Layer::Magical => Color::srgb(0.7, 0.5, 0.9),
    }
}

/// Spawns the reward offer: a prompt and three stacked rarity-tinted cards.
fn spawn_reward(commands: &mut Commands, playback: &Playback) {
    commands.spawn((
        OfferCard,
        Text2d(String::from("choose a reward — 1 / 2 / 3")),
        TextFont {
            font_size: FontSize::Px(18.0),
            ..default()
        },
        TextColor(TEXT_OVERLAY),
        Anchor::CENTER,
        Transform::from_xyz(0.0, 270.0, 1.0),
    ));
    for (index, offer) in playback.offers.iter().enumerate() {
        spawn_offer_card(commands, index, offer);
    }
}

/// Spawns one offer card: a rarity-tinted backdrop plus its key, tier, name,
/// and blurb, left-aligned inside the card.
fn spawn_offer_card(commands: &mut Commands, index: usize, offer: &game::reward::RewardChoice) {
    let offset = f32::from(u16::try_from(index).unwrap_or_default()) * CARD_STEP;
    let y = CARD_FIRST_Y - offset;
    let tier = run::tier_label(offer);
    commands.spawn((
        OfferCard,
        Sprite {
            color: rarity_color(tier),
            custom_size: Some(Vec2::new(CARD_WIDTH, CARD_HEIGHT)),
            ..default()
        },
        Transform::from_xyz(0.0, y, -5.0),
    ));
    commands.spawn((
        OfferCard,
        Text2d(format!(
            "[{}] {} — {}\n{}",
            index + 1,
            tier,
            offer.name,
            offer.blurb,
        )),
        TextFont {
            font_size: FontSize::Px(15.0),
            ..default()
        },
        TextColor(Color::WHITE),
        Anchor::CENTER_LEFT,
        Transform::from_xyz(-CARD_WIDTH / 2.0 + 24.0, y, 1.0),
    ));
}

/// The card backdrop color for an offer's tier.
fn rarity_color(tier: &str) -> Color {
    match tier {
        "Uncommon" => Color::srgb(0.25, 0.45, 0.8),
        "Rare" => Color::srgb(0.85, 0.55, 0.15),
        "Innate" => Color::srgb(0.7, 0.4, 0.8),
        _ => Color::srgb(0.35, 0.38, 0.45),
    }
}

/// Spawns the center overlay: an opaque backdrop and the banner text.
fn spawn_overlay(commands: &mut Commands, playback: &Playback) {
    let (cx, cy, width, height) = CENTER_PANEL;
    commands.spawn((
        Overlay,
        Sprite {
            color: OVERLAY_COLOR,
            custom_size: Some(Vec2::new(width, height)),
            ..default()
        },
        Transform::from_xyz(cx, cy, 10.0),
    ));
    commands.spawn((
        Overlay,
        OverlayLabel,
        Text2d(playback.banner.clone()),
        TextFont {
            font_size: FontSize::Px(14.0),
            ..default()
        },
        TextColor(TEXT_OVERLAY),
        Anchor::TOP_LEFT,
        Transform::from_xyz(cx - width / 2.0 + 24.0, cy + height / 2.0 - 20.0, 11.0),
    ));
}
