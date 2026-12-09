//! Stand-in rendering: rectangles for combatants, bars for Health and
//! shields, cards for the reward offer, and text for the header, log, banner,
//! and speed indicator.
//!
//! The scene reads the [`Playback`] resource every frame and pushes values
//! into Bevy entities; all logic lives in playback, none here.

// Bevy system parameters are always owned by the schedule; the lint's
// by-reference suggestion cannot be expressed in a system signature.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Bevy system parameters must be owned"
)]

use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::playback::{Layer, Playback, ViewStats};
use crate::run;

/// How many log lines stay visible.
const LOG_LINES: usize = 12;
/// Bar height in pixels.
const BAR_HEIGHT: f32 = 10.0;
/// Gap between stacked bars, in pixels.
const BAR_GAP: f32 = 16.0;
/// Combatant sprite width, in pixels.
const SPRITE_WIDTH: f32 = 90.0;
/// Combatant sprite height, in pixels.
const SPRITE_HEIGHT: f32 = 140.0;
/// Player sprite x position, in pixels.
const PLAYER_X: f32 = -430.0;
/// First enemy sprite x position, in pixels.
const FOE_X0: f32 = 60.0;
/// Horizontal spacing between enemies, in pixels.
const FOE_STEP: f32 = 160.0;
/// Combatant sprite y position, in pixels.
const UNIT_Y: f32 = 60.0;
/// Top bar (Health) y position, in pixels.
const BAR_TOP: f32 = -45.0;
/// The stage header text's position.
const HEADER_POS: (f32, f32) = (-620.0, 345.0);
/// The reward/result/epilogue banner's position.
const BANNER_POS: (f32, f32) = (0.0, 250.0);
/// The battle log text's position.
const LOG_POS: (f32, f32) = (-620.0, -345.0);
/// The speed/pause indicator's position.
const SPEED_POS: (f32, f32) = (620.0, 345.0);
/// Offer card width, in pixels.
const CARD_WIDTH: f32 = 300.0;
/// Offer card height, in pixels.
const CARD_HEIGHT: f32 = 120.0;
/// Offer card row y position, in pixels.
const CARD_Y: f32 = -170.0;
/// Horizontal spacing between offer cards, in pixels.
const CARD_STEP: f32 = 320.0;

/// Marks the root entities of the current battle's visuals.
#[derive(Component)]
pub struct BattleRoot;

/// Marks the entities of one reward offer card (backdrop plus label).
#[derive(Component)]
pub struct OfferCard;

/// Marks one enemy's sprite, indexed into the playback's foe views.
#[derive(Component)]
pub struct FoeSprite {
    /// Index into `Playback::foe_views`.
    index: usize,
}

/// Which combatant a bar reads.
#[derive(Component, Clone, Copy)]
pub enum Owner {
    /// The player.
    Player,
    /// The enemy at this index.
    Foe(usize),
}

impl Owner {
    /// The owner for a combatant at `foe_index`, or the player when `None`.
    fn of(foe_index: Option<usize>) -> Self {
        foe_index.map_or(Self::Player, Self::Foe)
    }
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

/// Which persistent text panel an entity is.
#[derive(Component)]
pub enum Panel {
    /// The stage header.
    Header,
    /// The reward/result/epilogue banner.
    Banner,
    /// The battle log.
    Log,
    /// The speed/pause indicator.
    Speed,
}

/// Spawns the camera and the persistent text entities.
pub fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    spawn_panel(&mut commands, Panel::Header, HEADER_POS);
    spawn_panel(&mut commands, Panel::Banner, BANNER_POS);
    spawn_panel(&mut commands, Panel::Log, LOG_POS);
    spawn_panel(&mut commands, Panel::Speed, SPEED_POS);
}

/// A text panel's fixed presentation.
struct PanelStyle {
    /// Where the panel's transform sits relative to its text.
    anchor: Anchor,
    /// Font size in pixels.
    size: f32,
    /// Text color.
    color: Color,
}

/// The presentation each panel gets.
const fn panel_style(panel: &Panel) -> PanelStyle {
    match panel {
        Panel::Header => PanelStyle {
            anchor: Anchor::TOP_LEFT,
            size: 20.0,
            color: Color::srgb(0.95, 0.95, 0.9),
        },
        Panel::Banner => PanelStyle {
            anchor: Anchor::TOP_CENTER,
            size: 20.0,
            color: Color::srgb(0.98, 0.85, 0.4),
        },
        Panel::Log => PanelStyle {
            anchor: Anchor::BOTTOM_LEFT,
            size: 15.0,
            color: Color::srgb(0.8, 0.85, 0.9),
        },
        Panel::Speed => PanelStyle {
            anchor: Anchor::TOP_RIGHT,
            size: 15.0,
            color: Color::srgb(0.6, 0.65, 0.7),
        },
    }
}

/// Spawns one persistent text panel.
fn spawn_panel(commands: &mut Commands, panel: Panel, pos: (f32, f32)) {
    let style = panel_style(&panel);
    commands.spawn((
        panel,
        Text2d(String::new()),
        TextFont {
            font_size: FontSize::Px(style.size),
            ..default()
        },
        TextColor(style.color),
        Anchor(style.anchor.as_vec()),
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
/// generation: three cards while the reward phase waits, none otherwise.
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
        for (index, offer) in playback.offers.iter().enumerate() {
            spawn_offer_card(&mut commands, index, offer);
        }
    }
}

/// Recolors fallen enemies grey.
pub fn update_foes(mut sprites: Query<(&FoeSprite, &mut Sprite)>, playback: Res<Playback>) {
    for (foe, mut sprite) in &mut sprites {
        let fallen = playback
            .foe_views
            .get(foe.index)
            .is_some_and(|view| !view.alive());
        sprite.color = if fallen {
            Color::srgb(0.35, 0.35, 0.35)
        } else {
            Color::srgb(0.75, 0.25, 0.25)
        };
    }
}

/// Slides and shrinks each bar fill to match the current values.
pub fn update_bars(mut fills: Query<(&BarFill, &mut Transform)>, playback: Res<Playback>) {
    for (bar, mut transform) in &mut fills {
        let Some(view) = playback.view_for(&bar.owner) else {
            continue;
        };
        let fraction = view.fraction(bar.layer);
        transform.scale.x = fraction;
        transform.translation.x = bar.base_x - bar.width * (1.0 - fraction) / 2.0;
    }
}

/// Pushes the playback's strings into the text panels, only on change.
pub fn update_text(mut texts: Query<(&mut Text2d, &Panel)>, playback: Res<Playback>) {
    let log = visible_log(&playback);
    let speed = speed_label(&playback);
    for (mut node, panel) in &mut texts {
        let next = match panel {
            Panel::Header => &playback.header,
            Panel::Banner => &playback.banner,
            Panel::Log => &log,
            Panel::Speed => &speed,
        };
        if node.0 != *next {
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

/// Spawns one offer card: a rarity-tinted backdrop plus its key, tier, name,
/// and blurb.
fn spawn_offer_card(commands: &mut Commands, index: usize, offer: &game::reward::RewardChoice) {
    let x = CARD_STEP * (f32::from(u16::try_from(index).unwrap_or_default()) - 1.0);
    commands.spawn((
        OfferCard,
        Sprite {
            color: rarity_color(run::tier_label(offer)),
            custom_size: Some(Vec2::new(CARD_WIDTH, CARD_HEIGHT)),
            ..default()
        },
        Transform::from_xyz(x, CARD_Y, -1.0),
    ));
    commands.spawn((
        OfferCard,
        Text2d(format!(
            "[{}] {}\n{}\n{}",
            index + 1,
            run::tier_label(offer),
            offer.name,
            offer.blurb,
        )),
        TextFont {
            font_size: FontSize::Px(17.0),
            ..default()
        },
        TextColor(Color::WHITE),
        Anchor(Anchor::CENTER.as_vec()),
        Transform::from_xyz(x, CARD_Y, 1.0),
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

/// Spawns the player, the enemies, and their bars for the current battle.
fn spawn_battlers(commands: &mut Commands, playback: &Playback) {
    spawn_unit(commands, PLAYER_X, Color::srgb(0.3, 0.7, 0.35), "You", None);
    for index in 0..playback.foe_views.len() {
        let offset = f32::from(u16::try_from(index).unwrap_or(0)) * FOE_STEP;
        let name = playback
            .foe_views
            .get(index)
            .map_or("Foe", |view| view.name.as_str());
        spawn_unit(
            commands,
            FOE_X0 + offset,
            Color::srgb(0.75, 0.25, 0.25),
            name,
            Some(index),
        );
    }
}

/// Spawns one combatant: sprite, name label, and Health/physical/magical bars.
fn spawn_unit(commands: &mut Commands, x: f32, color: Color, name: &str, foe_index: Option<usize>) {
    let sprite = Sprite {
        color,
        custom_size: Some(Vec2::new(SPRITE_WIDTH, SPRITE_HEIGHT)),
        ..default()
    };
    let transform = Transform::from_xyz(x, UNIT_Y, 0.0);
    if let Some(index) = foe_index {
        commands.spawn((BattleRoot, FoeSprite { index }, sprite, transform));
    } else {
        commands.spawn((BattleRoot, sprite, transform));
    }
    commands.spawn((
        BattleRoot,
        Text2d(name.to_owned()),
        TextFont {
            font_size: FontSize::Px(15.0),
            ..default()
        },
        TextColor(Color::WHITE),
        Anchor(Anchor::BOTTOM_CENTER.as_vec()),
        Transform::from_xyz(x, UNIT_Y + SPRITE_HEIGHT / 2.0 + 6.0, 1.0),
    ));
    for layer in [Layer::Health, Layer::Physical, Layer::Magical] {
        let y = BAR_TOP - layer_offset(layer);
        spawn_bar(commands, Owner::of(foe_index), x, y, layer);
    }
}

/// The vertical offset of a bar layer below the top bar.
fn layer_offset(layer: Layer) -> f32 {
    match layer {
        Layer::Health => 0.0,
        Layer::Physical => BAR_GAP,
        Layer::Magical => BAR_GAP * 2.0,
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

/// Spawns one bar: a dark backdrop plus a colored fill sized by the playback.
fn spawn_bar(commands: &mut Commands, owner: Owner, x: f32, y: f32, layer: Layer) {
    commands.spawn((
        BattleRoot,
        Sprite {
            color: Color::srgb(0.12, 0.12, 0.14),
            custom_size: Some(Vec2::new(SPRITE_WIDTH, BAR_HEIGHT)),
            ..default()
        },
        Transform::from_xyz(x, y, -1.0),
    ));
    commands.spawn((
        BattleRoot,
        BarFill {
            base_x: x,
            layer,
            owner,
            width: SPRITE_WIDTH,
        },
        Sprite {
            color: bar_color(layer),
            custom_size: Some(Vec2::new(SPRITE_WIDTH, BAR_HEIGHT)),
            ..default()
        },
        Transform::from_xyz(x, y, 0.0),
    ));
}

/// The view an owner's bar reads.
impl Playback {
    /// The view an owner's bar reads, or `None` when gone.
    pub fn view_for(&self, owner: &Owner) -> Option<&ViewStats> {
        match owner {
            Owner::Player => Some(&self.player_view),
            Owner::Foe(index) => self.foe_views.get(*index),
        }
    }
}
