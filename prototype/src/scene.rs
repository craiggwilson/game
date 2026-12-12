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
use bevy::picking::Pickable;
use bevy::picking::events::PointerClick;
use bevy::picking::events::PointerOut;
use bevy::picking::events::PointerOver;
use bevy::picking::events::PointerPress;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use game::balance;
use game::battle::BattleCombatant;
use game::components::Slot;

use crate::playback::{Layer, ManageFocus, Playback, STRIKE_FLASH_SECS, Struck};
use crate::run;
use crate::sprites::Sprites;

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
/// The tint a fallen foe's sprite is multiplied down to — dimmed and
/// desaturated, so the corpse reads as spent without leaving the field.
const FALLEN_TINT: Color = Color::srgb(0.42, 0.42, 0.47);
const BAR_BACKDROP: Color = Color::srgb(0.12, 0.12, 0.14);
const TEXT_MAIN: Color = Color::srgb(0.95, 0.95, 0.9);
const TEXT_DIM: Color = Color::srgb(0.6, 0.65, 0.7);
const TEXT_LOG: Color = Color::srgb(0.8, 0.85, 0.9);
const TEXT_INVENTORY: Color = Color::srgb(0.85, 0.87, 0.8);
const TEXT_OVERLAY: Color = Color::srgb(0.95, 0.9, 0.7);

// ===== combatants =====
/// The square a combatant's pixel-art sprite scales to on the stage.
const UNIT_SPRITE_SIZE: f32 = 100.0;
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
const LEFT_STATS_Y: f32 = 158.0;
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

// ===== top-panel buttons =====
const BUTTON_COLOR: Color = Color::srgb(0.17, 0.18, 0.23);
const BUTTON_ACTIVE: Color = Color::srgb(0.3, 0.42, 0.6);
const BUTTON_HEIGHT: f32 = 28.0;

// ===== inventory overlay =====
/// The doll's cell size; the icons scale inside.
const DOLL_CELL: (f32, f32) = (84.0, 58.0);
/// The doll's three column centers — the compact 3×3 of design decision 3.
const DOLL_COLS: [f32; 3] = [-300.0, -192.0, -84.0];
/// The doll's three row centers: neck and head, hands and chest, rings and
/// legs.
const DOLL_ROWS: [f32; 3] = [216.0, 138.0, 60.0];
/// The icon inside a doll cell or pack slot.
const DOLL_ICON: f32 = 40.0;
const PACK_SLOT: f32 = 46.0;
const PACK_ICON: f32 = 34.0;
const BELT_SLOT: f32 = 40.0;
/// The doll's cell backdrop, its selected brightening, and the pack/belt
/// slot backdrop.
const SLOT_COLOR: Color = Color::srgb(0.14, 0.15, 0.18);
const SLOT_SELECTED: Color = Color::srgb(0.26, 0.32, 0.4);
/// The border a drag's drop target gets while the core accepts the move, and
/// the dim it takes while it refuses (task 5.2: legal slots outline, illegal
/// ones dim). Both sit behind the slot backdrop, so only the border shows.
const DRAG_LEGAL: Color = Color::srgb(0.35, 0.8, 0.45);
const DRAG_ILLEGAL: Color = Color::srgb(0.5, 0.22, 0.22);

// ===== mouse polish (tasks 6.2/6.3) =====
/// The hover brightening: the base tint mixes toward white by this amount
/// (design decision 2: the end-of-chain system brightens from the base).
const HOVER_BRIGHTEN: f32 = 0.35;
/// The strike flash's tint: the struck combatant's base mixes toward it by
/// the flash's remaining strength as it decays (design decision 2).
const FLASH_TINT: Color = Color::srgb(1.0, 0.45, 0.2);
/// The bar fill's ease rate in fractions per second of real time (design
/// decision 8: a readout, not a game event).
const BAR_EASE_RATE: f32 = 4.0;

// ===== between-rounds agency overlay =====
/// The agency strip's backdrop: a band across the top of the center panel,
/// leaving the battle stage below it visible and clickable (task 6.1: the
/// strip replaces the full opaque backdrop, which hid the foes).
const STEP_STRIP: (f32, f32, f32, f32) = (0.0, 197.0, 780.0, 230.0);
/// The quick-slot rows' y centers: the belt above the pack, both below the
/// foes' sprites.
const STEP_SLOT_Y: [f32; 2] = [-104.0, -166.0];
/// The quick slot's square size and the x the first slot of a row starts at.
const STEP_SLOT: f32 = 40.0;
const STEP_SLOT_X0: f32 = -370.0;
/// The spacing between quick slots in a row.
const STEP_SLOT_STEP: f32 = 52.0;

/// Marks the root entities of the current battle's visuals.
#[derive(Component)]
pub struct BattleRoot;

/// Marks the entities of one reward offer card (backdrop plus label).
#[derive(Component)]
pub struct OfferCard;

/// A clickable reward card: the backdrop entity, keyed by the offer index —
/// the same number the digit keys pick (task 6.1).
#[derive(Component)]
pub struct RewardCard {
    /// The offer's index in the playback's offers.
    index: usize,
}

/// The base tint a state-owned sprite composes from (design decision 2):
/// the per-frame owners (`update_foes`, `update_button_states`) and the
/// spawns write the base, and the end-of-chain tint system
/// ([`update_tints`]) composes base + hover + strike flash into
/// `Sprite.color`. Colors are never written incrementally.
#[derive(Component)]
pub struct BaseTint(Color);

/// Marks the player's stage sprite, the strike flash's other target (task
/// 6.3).
#[derive(Component)]
pub struct PlayerSprite;

/// Toggled while the pointer is over a clickable (task 6.2): the end-of-chain
/// tint system brightens the sprite from its base while it is on.
#[derive(Component)]
pub struct Hovered;

/// Which list a between-rounds quick slot reads (task 6.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepQuickKind {
    /// The battle belt's potion.
    Belt,
    /// The battle pack's carried item.
    Pack,
}

/// A between-rounds quick slot on the agency stage: a battle belt potion or
/// pack item, clickable during the pause (task 6.1).
#[derive(Component)]
pub struct StepQuickSlot {
    /// Whether the slot is a belt potion or a pack item.
    kind: StepQuickKind,
    /// The potion or item's index in the battle's belt or pack.
    index: usize,
}

/// Marks one enemy's sprite, keyed by the enemy's stable id.
#[derive(Component)]
pub struct FoeSprite {
    /// The enemy's stable id — its position at battle construction.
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

/// A bar's fill, sized and slid by the playback each frame; the displayed
/// fraction eases toward the live target at a fixed real-time rate and snaps
/// on a views-generation rebuild (task 6.3, design decision 8).
#[derive(Component)]
pub struct BarFill {
    /// Bar center x at full width.
    base_x: f32,
    /// Which pool the bar shows.
    layer: Layer,
    /// Which combatant the bar reads.
    owner: Owner,
    /// The fraction currently displayed, eased toward the target each frame.
    shown: f32,
    /// Bar width in pixels.
    width: f32,
}

/// A bar's numeric label ("HP 12/15"), refreshed from the playback.
#[derive(Component)]
pub struct BarLabel {
    /// Which pool the label shows.
    layer: Layer,
    /// The largest current amount this label has shown for the layer — the
    /// denominator a fallen foe's fully depleted label keeps.
    last_max: i32,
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
    /// The left panel's always-live stats.
    LeftStats,
}

/// Marks the center overlay's opaque backdrop (the manage/agency banner).
#[derive(Component)]
pub struct Overlay;

/// Marks the overlay's text label specifically.
#[derive(Component)]
pub struct OverlayLabel;

/// A doll cell wearing an item, keyed by the loadout index of the item it
/// wears. The drag press reads it to pick the item up (task 5.2). The top-right
/// cell of the compact 3×3 stays empty and spawns nothing.
#[derive(Component)]
pub struct DollCell {
    /// The loadout index of the item this cell wears.
    loadout_index: usize,
}

/// A pack slot, keyed by the carried item's index.
#[derive(Component)]
pub struct PackSlot {
    /// The carried item's index in the run's pack.
    index: usize,
}

/// A belt slot, keyed by the potion's index.
#[derive(Component)]
pub struct BeltSlot {
    /// The potion's index in the run's belt.
    index: usize,
}

/// Where a dragged item was picked up from (task 5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragSource {
    /// A carried item at this pack index.
    Pack(usize),
    /// A loadout item at this loadout index.
    Loadout(usize),
}

/// What is currently being dragged, if anything (task 5.2). It holds only the
/// source index — the drag system re-resolves the item and its legality from
/// the playback every frame, so an overlay rebuild mid-drag cannot strand it.
#[derive(Resource, Default)]
pub struct DragState {
    /// The item in hand, or `None` when nothing is dragged.
    source: Option<DragSource>,
}

/// Marks a transient drag outline or ghost. The drag system despawns every
/// [`DragVisual`] each frame and re-spawns the current drag's, so the feedback
/// always matches the live legality (task 5.2).
#[derive(Component)]
pub struct DragVisual;

/// Marks the autobattle chip; clicking it flips the setting during the
/// manage phase.
#[derive(Component)]
pub struct AutobattleChip;

/// A top-panel button and the playback action it performs.
#[derive(Component)]
pub struct UiButton {
    /// What pressing the button does to the playback.
    pub action: ButtonAction,
}

/// What a top-panel button does.
#[derive(Component)]
pub enum ButtonAction {
    /// The pause control's shared path (belt pause in battle, clock freeze
    /// outside one).
    Pause,
    /// Sets the playback speed.
    Speed(f32),
    /// Raises or lowers the inventory overlay.
    Inventory,
    /// Shows or hides the battle log.
    Log,
}

/// Marks the bottom panel's backdrop and log text so the log toggle hides
/// them together.
#[derive(Component)]
pub struct LogPanel;

/// Spawns the camera and the persistent panel chrome.
#[allow(
    clippy::too_many_lines,
    reason = "a cohesive one-shot scene setup that spawns the camera and every panel's chrome; splitting it would scatter the layout across functions"
)]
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
    // The bottom panel is the battle log; the log toggle hides it wholesale
    // (design decision 6: hidden means not drawn, nothing reflows).
    commands.spawn((
        LogPanel,
        Visibility::Visible,
        Sprite {
            color: PANEL_COLOR,
            custom_size: Some(Vec2::new(BOTTOM_PANEL.2, BOTTOM_PANEL.3)),
            ..default()
        },
        Transform::from_xyz(BOTTOM_PANEL.0, BOTTOM_PANEL.1, -10.0),
    ));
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
    commands.spawn((
        PanelText::BottomLog,
        LogPanel,
        Visibility::Visible,
        Text2d(String::new()),
        TextFont {
            font_size: FontSize::Px(12.0),
            ..default()
        },
        TextColor(TEXT_LOG),
        Anchor::TOP_LEFT,
        Transform::from_xyz(-625.0, -218.0, 1.0),
    ));
    spawn_panel_text(
        &mut commands,
        PanelText::LeftStats,
        (LEFT_BAR_X, LEFT_STATS_Y),
        PanelTextStyle {
            anchor: Anchor::TOP_LEFT,
            size: 10.0,
            color: TEXT_INVENTORY,
        },
    );
    spawn_buttons(&mut commands);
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
    sprites: Res<Sprites>,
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
        spawn_battlers(&mut commands, &playback, &sprites);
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

/// Shows the center overlay while the phase wants it — the inventory doll,
/// the between-rounds banner, or the epilogue — and keeps it current; the
/// opaque backdrop hides the combatants.
#[allow(
    clippy::too_many_arguments,
    reason = "a Bevy system signature; each parameter is a distinct ECS resource, query, or local, and bundling them into a struct would add indirection with no benefit"
)]
pub fn sync_overlay(
    mut commands: Commands,
    playback: Res<Playback>,
    sprites: Res<Sprites>,
    overlay: Query<Entity, With<Overlay>>,
    mut labels: Query<&mut Text2d, With<OverlayLabel>>,
    mut shown: Local<(OverlayKind, u32)>,
) {
    let kind = overlay_kind(&playback);
    // The inventory overlay rebuilds whenever its generation bumps (the doll,
    // pack, belt, selection, or notice changed), and the agency overlay
    // whenever a between-rounds action changed the belt, the pack, the
    // selection, or the notice; the banners rebuild only on a kind change
    // and follow the playback's banner string between them.
    let generation = match kind {
        OverlayKind::Inventory(_) => playback.inventory_generation(),
        OverlayKind::Step => playback.step_generation(),
        OverlayKind::None | OverlayKind::Done => 0,
    };
    let key = (kind, generation);
    if *shown != key {
        *shown = key;
        for entity in &overlay {
            commands.entity(entity).despawn();
        }
        match kind {
            OverlayKind::None => {}
            OverlayKind::Inventory(interactive) => {
                spawn_inventory_overlay(&mut commands, &playback, &sprites, interactive);
            }
            OverlayKind::Step => spawn_step_overlay(&mut commands, &playback, &sprites),
            OverlayKind::Done => spawn_banner_overlay(&mut commands, &playback),
        }
    } else if matches!(kind, OverlayKind::Step | OverlayKind::Done) {
        let banner = &playback.banner;
        for mut label in &mut labels {
            if label.0 != *banner {
                label.0.clear();
                label.0.push_str(banner);
            }
        }
    }
}

/// What the center overlay shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverlayKind {
    /// Nothing — the bare stage or the reward cards own the center.
    #[default]
    None,
    /// The inventory overlay; the flag is whether it is interactive (the
    /// manage phase) or view-only (design decision 4).
    Inventory(bool),
    /// The between-rounds banner.
    Step,
    /// The end-of-run epilogue.
    Done,
}

/// The overlay the current phase wants: the manage phase raises the inventory
/// overlay interactively; the reward, between-rounds, and end phases keep
/// their own center content; otherwise the player's toggle raises it
/// view-only.
const fn overlay_kind(playback: &Playback) -> OverlayKind {
    if playback.in_manage() {
        OverlayKind::Inventory(true)
    } else if playback.awaiting_step() {
        OverlayKind::Step
    } else if playback.done {
        OverlayKind::Done
    } else if playback.awaiting_reward() {
        OverlayKind::None
    } else if playback.inventory_open() {
        OverlayKind::Inventory(false)
    } else {
        OverlayKind::None
    }
}

/// Spawns the center overlay's banner: an opaque backdrop and the banner
/// text (the end-of-run epilogue).
fn spawn_banner_overlay(commands: &mut Commands, playback: &Playback) {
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

/// Spawns the between-rounds agency overlay (task 6.1): an opaque strip
/// along the top of the center panel carrying the banner, and clickable
/// belt and pack quick slots on the stage below it. The strip leaves the
/// battle stage visible — the standing foes stay clickable for designation —
/// where the full opaque backdrop hid them.
fn spawn_step_overlay(commands: &mut Commands, playback: &Playback, sprites: &Sprites) {
    let (cx, cy, width, height) = STEP_STRIP;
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
            // Font 10: the banner runs to ~17 lines at its fullest (three
            // foes, a full belt and pack, a notice), and the strip must
            // hold every line without spilling onto the stage.
            font_size: FontSize::Px(10.0),
            ..default()
        },
        TextColor(TEXT_OVERLAY),
        Anchor::TOP_LEFT,
        Transform::from_xyz(cx - width / 2.0 + 16.0, cy + height / 2.0 - 12.0, 11.0),
    ));
    spawn_step_quick_slots(commands, playback, sprites);
}

/// Spawns the agency overlay's quick slots on the stage: the battle belt's
/// potions (click to queue while autobattling, to drink while stepping) and
/// — setting off only, mirroring the banner's pack lines — the battle pack's
/// carried items (click to select and fire). The selected slot wears the
/// same selected tint the manage overlay's slots use.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive spawn that lays out both the belt and pack quick-slot rows; splitting it would scatter the row layout"
)]
fn spawn_step_quick_slots(commands: &mut Commands, playback: &Playback, sprites: &Sprites) {
    let Some(battle) = playback.battle() else {
        return;
    };
    let autobattle = playback.autobattle();
    let belt_y = STEP_SLOT_Y[0];
    spawn_overlay_text(
        commands,
        if autobattle {
            "BELT — click a potion to queue it"
        } else {
            "BELT — click a potion to drink it"
        },
        (STEP_SLOT_X0, belt_y + STEP_SLOT / 2.0 + 4.0),
        10.0,
        TEXT_DIM,
    );
    for (index, potion) in battle.player.potions.iter().enumerate() {
        let x = u16_to_f32(index).mul_add(STEP_SLOT_STEP, STEP_SLOT_X0 + STEP_SLOT / 2.0);
        let selected = !autobattle && index == playback.belt_selected();
        spawn_step_slot(
            commands,
            sprites.potion(potion.id).clone(),
            StepQuickKind::Belt,
            index,
            x,
            belt_y,
            selected,
        );
    }
    // Firing is agency-only (design decision 3), so the pack row mirrors the
    // banner's pack lines: setting off only.
    if autobattle {
        return;
    }
    let pack_y = STEP_SLOT_Y[1];
    spawn_overlay_text(
        commands,
        "PACK — click an item to fire it",
        (STEP_SLOT_X0, pack_y + STEP_SLOT / 2.0 + 4.0),
        10.0,
        TEXT_DIM,
    );
    if battle.player.pack.is_empty() {
        spawn_overlay_text(
            commands,
            "(nothing carried)",
            (STEP_SLOT_X0 + 16.0, pack_y),
            10.0,
            TEXT_DIM,
        );
        return;
    }
    for (index, item) in battle.player.pack.iter().enumerate() {
        let x = u16_to_f32(index).mul_add(STEP_SLOT_STEP, STEP_SLOT_X0 + STEP_SLOT / 2.0);
        let selected = index == playback.pack_selected();
        spawn_step_slot(
            commands,
            sprites.item(item.archetype).clone(),
            StepQuickKind::Pack,
            index,
            x,
            pack_y,
            selected,
        );
    }
}

/// Spawns one quick slot: the clickable backdrop with its base tint, and the
/// potion's or item's icon inside it (task 6.1).
#[allow(
    clippy::too_many_arguments,
    reason = "a cohesive spawn helper; the parameters are the slot's image, kind, index, position, and selection, and bundling them into a struct would add indirection with no benefit"
)]
fn spawn_step_slot(
    commands: &mut Commands,
    image: Handle<Image>,
    kind: StepQuickKind,
    index: usize,
    x: f32,
    y: f32,
    selected: bool,
) {
    commands.spawn((
        Overlay,
        Pickable::default(),
        StepQuickSlot { kind, index },
        BaseTint(if selected { SLOT_SELECTED } else { SLOT_COLOR }),
        Sprite {
            color: if selected { SLOT_SELECTED } else { SLOT_COLOR },
            custom_size: Some(Vec2::new(STEP_SLOT, STEP_SLOT)),
            ..default()
        },
        Transform::from_xyz(x, y, 12.0),
    ));
    commands.spawn((
        Overlay,
        Sprite {
            image,
            color: Color::WHITE,
            custom_size: Some(Vec2::new(STEP_SLOT - 6.0, STEP_SLOT - 6.0)),
            ..default()
        },
        Transform::from_xyz(x, y, 13.0),
    ));
}

/// Tints each foe's base: white while the battle still holds it standing,
/// the dimmed fallen tint once it has fallen. The base is what the
/// end-of-chain tint system composes with hover and flash (design decision
/// 2), so this system owns the base alone.
pub fn update_foes(mut foes: Query<(&FoeSprite, &mut BaseTint)>, playback: Res<Playback>) {
    for (foe, mut tint) in &mut foes {
        let standing = playback.battle().is_some_and(|battle| {
            battle
                .enemies
                .iter()
                .any(|enemy| enemy.id == foe.id && enemy.combatant.health.current > 0)
        });
        tint.0 = if standing { Color::WHITE } else { FALLEN_TINT };
    }
}

/// Toggles the [`Hovered`] marker from the picking stack's over/out events
/// (task 6.2): the end-of-chain tint system brightens a sprite from its base
/// while the marker is on, and restores it when the pointer leaves. Only
/// [`Pickable`] entities ever receive these events, so a non-clickable sprite
/// is never marked.
pub fn update_hover(
    mut over: MessageReader<PointerOver>,
    mut out: MessageReader<PointerOut>,
    mut commands: Commands,
) {
    for event in over.read() {
        commands.entity(event.entity).insert(Hovered);
    }
    for event in out.read() {
        commands.entity(event.entity).remove::<Hovered>();
    }
}

/// Composes every state-owned sprite's final color at the end of the chain
/// (design decision 2, fixed order): the base tint the per-frame owners
/// wrote, brightened toward white while hovered, then mixed toward the strike
/// flash's tint by the flash's remaining strength while playback's flash is
/// live. The scene resolves nothing — the base, the hover, and the flash all
/// come from the owners and the playback, and the flash only ever tints the
/// struck combatant inside a battle.
#[allow(
    clippy::type_complexity,
    reason = "the tuple is a Bevy query's component set; a type alias would add a named indirection for a single use site"
)]
pub fn update_tints(
    mut tints: Query<(
        Entity,
        &BaseTint,
        &mut Sprite,
        Option<&FoeSprite>,
        Option<&PlayerSprite>,
    )>,
    hovered: Query<&Hovered>,
    playback: Res<Playback>,
) {
    let flash = playback.strike_flash();
    // The struck combatant's flash strength, if any: the remaining seconds
    // over the flash's full duration, clamped to the tint's mix range.
    let flash_strength = flash.map_or(0.0, |(_, remaining)| {
        (remaining / STRIKE_FLASH_SECS).clamp(0.0, 1.0)
    });
    for (entity, base, mut sprite, foe, player) in &mut tints {
        let mut color = base.0;
        if hovered.contains(entity) {
            color = color.mix(&Color::WHITE, HOVER_BRIGHTEN);
        }
        let struck = match (foe, player) {
            (Some(foe), _) => flash.is_some_and(|(struck, _)| struck == Struck::Foe(foe.id)),
            (None, Some(_)) => flash.is_some_and(|(struck, _)| struck == Struck::Player),
            (None, None) => false,
        };
        if struck {
            color = color.mix(&FLASH_TINT, flash_strength);
        }
        sprite.color = color;
    }
}

/// Eases each bar fill toward the live battle's values at a fixed real-time
/// rate, settling exactly on the target (task 6.3, design decision 8: a
/// readout, not a game event); a fill whose owner the battle has collected
/// reads fully depleted.
pub fn update_bars(
    mut fills: Query<(&mut BarFill, &mut Transform)>,
    time: Res<Time>,
    playback: Res<Playback>,
) {
    let step = BAR_EASE_RATE * time.delta_secs();
    for (mut bar, mut transform) in &mut fills {
        let target = bar_values(&playback, &bar.owner, bar.layer).map_or(0.0, fraction);
        // Ease at the fixed rate, closing the whole gap inside one step so
        // the fill settles at the exact fraction.
        let delta = target - bar.shown;
        bar.shown += delta.clamp(-step, step);
        transform.scale.x = bar.shown;
        transform.translation.x = bar.base_x - bar.width * (1.0 - bar.shown) / 2.0;
    }
}

/// Refreshes each bar's numeric label from the live battle's values; a label
/// whose owner the battle has collected reads fully depleted, keeping the
/// largest amount it showed as the denominator.
pub fn update_bar_labels(mut labels: Query<(&mut BarLabel, &mut Text2d)>, playback: Res<Playback>) {
    for (mut label, mut text) in &mut labels {
        let next = match bar_values(&playback, &label.owner, label.layer) {
            Some(values) => {
                label.last_max = values.1;
                bar_label_text(values, label.layer)
            }
            None => bar_label_text((0, label.last_max), label.layer),
        };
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
    let stats = playback.stats_panel();
    for (mut node, panel) in &mut texts {
        let next: &str = match panel {
            PanelText::TopTitle => &title,
            PanelText::TopSpeed => &speed,
            PanelText::BottomLog => &log,
            PanelText::LeftStats => &stats,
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
fn spawn_battlers(commands: &mut Commands, playback: &Playback, sprites: &Sprites) {
    spawn_center_units(commands, playback, sprites);
    spawn_player_side(commands, playback);
    spawn_foe_sides(commands, playback);
}

/// Spawns the player's and enemies' pixel-art sprites in the center stage,
/// keyed by each enemy's stable id.
fn spawn_center_units(commands: &mut Commands, playback: &Playback, sprites: &Sprites) {
    spawn_unit_sprite(commands, sprites.player().clone(), PLAYER_X, None);
    let Some(battle) = playback.battle() else {
        return;
    };
    let count = battle.enemies.len();
    for (index, foe) in battle.enemies.iter().enumerate() {
        spawn_unit_sprite(
            commands,
            sprites.enemy(foe.entry.name),
            foe_x(index, count),
            Some(foe.id),
        );
    }
}

/// Spawns one combatant's pixel-art sprite in the center stage. A foe is
/// clickable — the agency pause's designation target (task 6.1) — and both
/// the foe and the player carry a base tint the end-of-chain system composes
/// with hover and the strike flash (design decision 2).
fn spawn_unit_sprite(commands: &mut Commands, image: Handle<Image>, x: f32, foe: Option<usize>) {
    let transform = Transform::from_xyz(x, UNIT_Y, 0.0);
    if let Some(id) = foe {
        commands.spawn((
            BattleRoot,
            FoeSprite { id },
            Pickable::default(),
            BaseTint(Color::WHITE),
            unit_sprite(image),
            transform,
        ));
    } else {
        commands.spawn((
            BattleRoot,
            PlayerSprite,
            BaseTint(Color::WHITE),
            unit_sprite(image),
            transform,
        ));
    }
}

/// A combatant's sprite body: the art untinted (the state tints ride on
/// `Sprite.color`), scaled to the unit's square with nearest sampling.
fn unit_sprite(image: Handle<Image>) -> Sprite {
    Sprite {
        image,
        color: Color::WHITE,
        custom_size: Some(Vec2::new(UNIT_SPRITE_SIZE, UNIT_SPRITE_SIZE)),
        ..default()
    }
}

/// Spawns the player's name and bars in the left panel.
fn spawn_player_side(commands: &mut Commands, playback: &Playback) {
    spawn_side_name(commands, "You", LEFT_NAME_X, LEFT_NAME_Y, None);
    spawn_side_bar(
        commands,
        playback,
        Owner::Player,
        LEFT_BAR_X,
        LEFT_HP_Y,
        Layer::Health,
    );
    spawn_side_bar(
        commands,
        playback,
        Owner::Player,
        LEFT_BAR_X,
        LEFT_PHY_Y,
        Layer::Physical,
    );
    spawn_side_bar(
        commands,
        playback,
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
        spawn_side_bar(
            commands,
            playback,
            owner,
            RIGHT_BAR_X,
            y_base - 30.0,
            Layer::Health,
        );
        spawn_side_bar(
            commands,
            playback,
            owner,
            RIGHT_BAR_X,
            y_base - 58.0,
            Layer::Physical,
        );
        spawn_side_bar(
            commands,
            playback,
            owner,
            RIGHT_BAR_X,
            y_base - 86.0,
            Layer::Magical,
        );
    }
}

/// Spawns a side panel's combatant name label. The label's color marks the
/// side: a side name is either the player's or one enemy's.
fn spawn_side_name(commands: &mut Commands, name: &str, x: f32, y: f32, foe: Option<usize>) {
    let color = if foe.is_some() {
        FOE_COLOR
    } else {
        PLAYER_COLOR
    };
    commands.spawn((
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
}

/// Spawns one side-panel bar: backdrop, fill, and numeric label. The fill's
/// displayed fraction starts at the live target — a views-generation rebuild
/// snaps the bar (task 6.3, design decision 8).
#[allow(
    clippy::too_many_arguments,
    reason = "a cohesive bar-spawn helper; owner, x, y, and layer are the bar's identity and geometry, and bundling them into a struct would add indirection with no benefit"
)]
fn spawn_side_bar(
    commands: &mut Commands,
    playback: &Playback,
    owner: Owner,
    x: f32,
    y: f32,
    layer: Layer,
) {
    let center_x = x + SIDE_BAR_WIDTH / 2.0;
    let shown = bar_values(playback, &owner, layer).map_or(0.0, fraction);
    commands.spawn((
        BattleRoot,
        Sprite {
            color: BAR_BACKDROP,
            custom_size: Some(Vec2::new(SIDE_BAR_WIDTH, BAR_HEIGHT)),
            ..default()
        },
        Transform::from_xyz(center_x, y, -5.0),
    ));
    commands.spawn((
        BattleRoot,
        BarFill {
            base_x: center_x,
            layer,
            owner,
            shown,
            width: SIDE_BAR_WIDTH,
        },
        Sprite {
            color: bar_color(layer),
            custom_size: Some(Vec2::new(SIDE_BAR_WIDTH, BAR_HEIGHT)),
            ..default()
        },
        Transform::from_xyz(center_x, y, -4.0),
    ));
    commands.spawn((
        BattleRoot,
        BarLabel {
            layer,
            last_max: 0,
            owner,
        },
        Text2d(String::new()),
        TextFont {
            font_size: FontSize::Px(12.0),
            ..default()
        },
        TextColor(TEXT_MAIN),
        Anchor::CENTER_LEFT,
        Transform::from_xyz(x, y + 15.0, 1.0),
    ));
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
/// and blurb, left-aligned inside the card. The backdrop is clickable — it
/// picks the offer, the same path the digit keys take (task 6.1) — and
/// carries the rarity tint as its base for the hover brightening (task 6.2).
fn spawn_offer_card(commands: &mut Commands, index: usize, offer: &game::reward::RewardChoice) {
    let offset = f32::from(u16::try_from(index).unwrap_or_default()) * CARD_STEP;
    let y = CARD_FIRST_Y - offset;
    let tier = run::tier_label(offer);
    let rarity = rarity_color(tier);
    commands.spawn((
        OfferCard,
        RewardCard { index },
        Pickable::default(),
        BaseTint(rarity),
        Sprite {
            color: rarity,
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

/// Spawns the inventory overlay over the center panel: the equipment doll in
/// its compact 3×3, the pack grid, the belt row, the autobattle chip, the
/// key hints, and the last action or rejection. `interactive` is the manage
/// phase — outside it the overlay is view-only (design decision 4).
fn spawn_inventory_overlay(
    commands: &mut Commands,
    playback: &Playback,
    sprites: &Sprites,
    interactive: bool,
) {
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
    let title = if interactive {
        "INVENTORY — manage"
    } else {
        "INVENTORY (view-only)"
    };
    spawn_overlay_text(
        commands,
        title,
        (cx - width / 2.0 + 16.0, cy + height / 2.0 - 14.0),
        14.0,
        TEXT_OVERLAY,
    );
    spawn_doll(commands, playback, sprites, interactive);
    spawn_pack(commands, playback, sprites, interactive);
    spawn_belt(commands, playback, sprites, interactive);
    spawn_autobattle_chip(commands, playback, interactive);
    let hint = if interactive {
        "[tab focus · ↑↓ select · u unequip · e equip · p drink · a autobattle · enter continue]"
    } else {
        "view-only — the manage phase swaps items"
    };
    spawn_overlay_text(
        commands,
        hint,
        (cx - width / 2.0 + 16.0, cy - height / 2.0 + 46.0),
        10.0,
        TEXT_DIM,
    );
    if !playback.manage_notice().is_empty() {
        spawn_overlay_text(
            commands,
            playback.manage_notice(),
            (cx - width / 2.0 + 16.0, cy - height / 2.0 + 28.0),
            10.0,
            TEXT_OVERLAY,
        );
    }
}

/// The doll's eight cells in row-major order: necklace and head in the top
/// row (the top-right cell stays empty), hands flanking the chest, rings
/// flanking the legs — the compact 3×3 of design decision 3. A paired slot
/// fills left then right; a two-handed item displays in the left hand cell.
const DOLL_CELLS: [Option<(Slot, usize)>; 9] = [
    Some((Slot::Necklace, 0)),
    Some((Slot::Helmet, 0)),
    None,
    Some((Slot::Hand, 0)),
    Some((Slot::Body, 0)),
    Some((Slot::Hand, 1)),
    Some((Slot::Ring, 0)),
    Some((Slot::Boots, 0)),
    Some((Slot::Ring, 1)),
];

/// Spawns the doll: one cell per body slot with the worn item's generic icon
/// and the manage selection highlighted.
fn spawn_doll(commands: &mut Commands, playback: &Playback, sprites: &Sprites, interactive: bool) {
    let items = &playback.run().items;
    let selected = if interactive && playback.manage_focus() == ManageFocus::Loadout {
        items.get(playback.manage_selected())
    } else {
        None
    };
    for (index, cell) in DOLL_CELLS.iter().enumerate() {
        let Some((slot, pair)) = cell else {
            continue;
        };
        let x = DOLL_COLS.get(index % 3).copied().unwrap_or_default();
        let y = DOLL_ROWS.get(index / 3).copied().unwrap_or_default();
        // The item for this cell: the pair'th loadout item wearing this slot,
        // with its loadout index — the drag press picks the item up by that
        // index (task 5.2).
        let found = items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.slot == Some(*slot))
            .nth(*pair);
        let is_selected = found
            .is_some_and(|(_, item)| selected.is_some_and(|selected| std::ptr::eq(selected, item)));
        let base = if is_selected {
            SLOT_SELECTED
        } else {
            SLOT_COLOR
        };
        let mut background = commands.spawn((
            Overlay,
            BaseTint(base),
            Sprite {
                color: base,
                custom_size: Some(Vec2::new(DOLL_CELL.0, DOLL_CELL.1)),
                ..default()
            },
            Transform::from_xyz(x, y, 12.0),
        ));
        if let Some((loadout_index, item)) = found {
            // Only a cell that wears an item is a drag source, and only in the
            // interactive (manage) overlay.
            if interactive {
                background.insert((DollCell { loadout_index }, Pickable::default()));
            }
            commands.spawn((
                Overlay,
                Sprite {
                    image: sprites.item(item.archetype).clone(),
                    color: Color::WHITE,
                    custom_size: Some(Vec2::new(DOLL_ICON, DOLL_ICON)),
                    ..default()
                },
                Transform::from_xyz(x, y, 13.0),
            ));
        }
        spawn_overlay_text(
            commands,
            slot_label(*slot),
            (x - DOLL_CELL.0 / 2.0, y - DOLL_CELL.1 / 2.0 - 4.0),
            9.0,
            TEXT_DIM,
        );
    }
}

/// A slot's doll label.
const fn slot_label(slot: Slot) -> &'static str {
    match slot {
        Slot::Helmet => "Head",
        Slot::Body => "Chest",
        Slot::Boots => "Legs",
        Slot::Hand => "Hand",
        Slot::Ring => "Ring",
        Slot::Necklace => "Neck",
    }
}

/// Spawns the pack grid: one slot per carried item with its generic icon,
/// the manage selection highlighted.
fn spawn_pack(commands: &mut Commands, playback: &Playback, sprites: &Sprites, interactive: bool) {
    let pack = &playback.run().pack;
    let focused = interactive && playback.manage_focus() == ManageFocus::Pack;
    spawn_overlay_text(
        commands,
        &format!("PACK ({}/{})", pack.len(), balance::pack_capacity()),
        (16.0, 262.0),
        12.0,
        TEXT_MAIN,
    );
    if pack.is_empty() {
        spawn_overlay_text(commands, "(empty)", (20.0, 236.0), 10.0, TEXT_DIM);
        return;
    }
    for (index, item) in pack.iter().enumerate() {
        let x = u16_to_f32(index % 4).mul_add(PACK_SLOT + 10.0, 16.0 + PACK_SLOT / 2.0);
        let y = u16_to_f32(index / 4).mul_add(-(PACK_SLOT + 10.0), 236.0);
        let selected = focused && index == playback.manage_selected();
        let base = if selected { SLOT_SELECTED } else { SLOT_COLOR };
        let mut slot = commands.spawn((
            Overlay,
            PackSlot { index },
            BaseTint(base),
            Sprite {
                color: base,
                custom_size: Some(Vec2::new(PACK_SLOT, PACK_SLOT)),
                ..default()
            },
            Transform::from_xyz(x, y, 12.0),
        ));
        // A pack item is a drag source, but only in the interactive overlay.
        if interactive {
            slot.insert(Pickable::default());
        }
        commands.spawn((
            Overlay,
            Sprite {
                image: sprites.item(item.archetype).clone(),
                color: Color::WHITE,
                custom_size: Some(Vec2::new(PACK_ICON, PACK_ICON)),
                ..default()
            },
            Transform::from_xyz(x, y, 13.0),
        ));
    }
}

/// Spawns the belt row: one bottle per carried potion, color-coded per type,
/// the manage selection highlighted.
fn spawn_belt(commands: &mut Commands, playback: &Playback, sprites: &Sprites, interactive: bool) {
    let potions = &playback.run().potions;
    let focused = interactive && playback.manage_focus() == ManageFocus::Belt;
    spawn_overlay_text(
        commands,
        &format!("BELT ({}/{})", potions.len(), balance::POTION_BELT_CAPACITY),
        (16.0, -14.0),
        12.0,
        TEXT_MAIN,
    );
    if potions.is_empty() {
        spawn_overlay_text(commands, "(empty)", (20.0, -40.0), 10.0, TEXT_DIM);
        return;
    }
    for (index, potion) in potions.iter().enumerate() {
        let x = u16_to_f32(index).mul_add(BELT_SLOT + 12.0, 16.0 + BELT_SLOT / 2.0);
        let y = -50.0;
        let selected = focused && index == playback.manage_selected();
        let base = if selected { SLOT_SELECTED } else { SLOT_COLOR };
        let mut slot = commands.spawn((
            Overlay,
            BeltSlot { index },
            BaseTint(base),
            Sprite {
                color: base,
                custom_size: Some(Vec2::new(BELT_SLOT, BELT_SLOT)),
                ..default()
            },
            Transform::from_xyz(x, y, 12.0),
        ));
        // A belt potion is clickable to drink, but only in the interactive
        // (manage) overlay — the mouse path mirroring the `P` key.
        if interactive {
            slot.insert(Pickable::default());
        }
        commands.spawn((
            Overlay,
            Sprite {
                image: sprites.potion(potion.id).clone(),
                color: Color::WHITE,
                custom_size: Some(Vec2::new(BELT_SLOT - 6.0, BELT_SLOT - 6.0)),
                ..default()
            },
            Transform::from_xyz(x, y, 13.0),
        ));
    }
}

/// Spawns the autobattle chip; it is clickable only in the manage phase.
fn spawn_autobattle_chip(commands: &mut Commands, playback: &Playback, interactive: bool) {
    let state = if playback.autobattle() { "on" } else { "off" };
    let mut entity = commands.spawn((
        Overlay,
        AutobattleChip,
        BaseTint(SLOT_COLOR),
        Sprite {
            color: SLOT_COLOR,
            custom_size: Some(Vec2::new(170.0, 26.0)),
            ..default()
        },
        Text2d(format!("autobattle: {state}")),
        TextFont {
            font_size: FontSize::Px(11.0),
            ..default()
        },
        TextColor(TEXT_MAIN),
        Anchor::CENTER,
        Transform::from_xyz(100.0, -98.0, 12.0),
    ));
    if interactive {
        entity.insert(Pickable::default());
    }
}

/// Spawns one overlay text line.
fn spawn_overlay_text(
    commands: &mut Commands,
    text: &str,
    pos: (f32, f32),
    size: f32,
    color: Color,
) {
    commands.spawn((
        Overlay,
        Text2d(text.to_owned()),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        Anchor::TOP_LEFT,
        Transform::from_xyz(pos.0, pos.1, 11.0),
    ));
}

/// An index as f32, for the grid layouts (indices never approach 2^24).
#[allow(
    clippy::cast_precision_loss,
    reason = "grid indices are far below 2^24"
)]
const fn u16_to_f32(value: usize) -> f32 {
    value as f32
}

/// Spawns the top-panel buttons: pause, the three speeds, the inventory
/// toggle, and the log toggle (task 4.2).
fn spawn_buttons(commands: &mut Commands) {
    spawn_button(commands, ButtonAction::Pause, "Pause", -337.0, 46.0);
    spawn_button(commands, ButtonAction::Speed(0.5), "0.5×", -285.0, 42.0);
    spawn_button(commands, ButtonAction::Speed(1.0), "1×", -240.0, 32.0);
    spawn_button(commands, ButtonAction::Speed(2.0), "2×", -200.0, 32.0);
    spawn_button(commands, ButtonAction::Inventory, "Inventory", -128.0, 88.0);
    spawn_button(commands, ButtonAction::Log, "Log", -54.0, 44.0);
}

/// Spawns one top-panel button: backdrop, label, and the click wiring.
fn spawn_button(commands: &mut Commands, action: ButtonAction, label: &str, x: f32, width: f32) {
    commands.spawn((
        UiButton { action },
        Pickable::default(),
        BaseTint(BUTTON_COLOR),
        Sprite {
            color: BUTTON_COLOR,
            custom_size: Some(Vec2::new(width, BUTTON_HEIGHT)),
            ..default()
        },
        Text2d(label.to_owned()),
        TextFont {
            font_size: FontSize::Px(11.0),
            ..default()
        },
        TextColor(TEXT_MAIN),
        Anchor::CENTER,
        Transform::from_xyz(x, 336.0, -8.0),
    ));
}

/// Dispatches button clicks, autobattle-chip clicks, reward-card picks, foe
/// designations, agency quick slots, and manage-belt drinks to the playback
/// (design decision 7: the scene resolves nothing, and every path calls the
/// same playback methods the keys call).
#[allow(
    clippy::too_many_arguments,
    reason = "a Bevy system signature; each parameter is a distinct ECS query or resource, and bundling them into a struct would add indirection with no benefit"
)]
pub fn handle_ui_clicks(
    mut clicks: MessageReader<PointerClick>,
    buttons: Query<&UiButton>,
    chips: Query<&AutobattleChip>,
    cards: Query<&RewardCard>,
    foes: Query<&FoeSprite>,
    quick_slots: Query<&StepQuickSlot>,
    belt_slots: Query<&BeltSlot>,
    mut playback: ResMut<Playback>,
) {
    for click in clicks.read() {
        if let Ok(button) = buttons.get(click.entity) {
            match button.action {
                ButtonAction::Pause => playback.toggle_pause(),
                ButtonAction::Speed(speed) => playback.speed = speed,
                ButtonAction::Inventory => playback.toggle_inventory(),
                ButtonAction::Log => playback.toggle_log(),
            }
        } else if chips.get(click.entity).is_ok() {
            playback.toggle_autobattle();
        } else if let Ok(card) = cards.get(click.entity) {
            playback.pick_reward(card.index);
        } else if let Ok(foe) = foes.get(click.entity) {
            // A designation takes a formation position, and the formation
            // shifts as the fallen drop out (task 6.1): translate the click's
            // enemy id to the position the digit keys use, and ignore a click
            // on an id the battle no longer holds.
            if let Some(index) = playback
                .battle()
                .and_then(|battle| battle.enemies.iter().position(|enemy| enemy.id == foe.id))
            {
                playback.step_designate(index);
            }
        } else if let Ok(slot) = quick_slots.get(click.entity) {
            click_step_slot(&mut playback, slot);
        } else if let Ok(slot) = belt_slots.get(click.entity) {
            // The manage overlay's belt: clicking a potion drinks it, the
            // mouse path mirroring the `P` key (the same `run::use_potion`).
            playback.drink_belt_potion(slot.index);
        }
    }
}

/// Routes a between-rounds quick slot click to the same playback methods the
/// keys call (task 6.1): a belt slot queues its potion while autobattling
/// (`step_queue`, the digit keys' path) or selects it and drinks while
/// stepping (`move_belt_selection` + `drink_step_selected`, the `↑`/`↓` + `P`
/// paths); a pack slot cycles the fire selection onto it
/// (`cycle_pack_selection`, the `Tab` path) and fires (`step_fire`, the `F`
/// path).
fn click_step_slot(playback: &mut Playback, slot: &StepQuickSlot) {
    match slot.kind {
        StepQuickKind::Belt => {
            if playback.autobattle() {
                playback.step_queue(slot.index);
            } else {
                #[allow(
                    clippy::cast_possible_wrap,
                    clippy::cast_possible_truncation,
                    reason = "slot.index and belt_selected() are belt potion indices bounded by POTION_BELT_CAPACITY (3), so they fit far within i32 and the cast cannot wrap or truncate"
                )]
                let delta = slot.index as i32 - playback.belt_selected() as i32;
                playback.move_belt_selection(delta);
                playback.drink_step_selected();
            }
        }
        StepQuickKind::Pack => {
            // Cycle the selection onto the clicked item — `Tab`'s path — up
            // to the pack's length, so a stale slot cannot spin the wrap.
            let len = playback
                .battle()
                .map_or(0, |battle| battle.player.pack.len());
            let mut guard = 0;
            while playback.pack_selected() != slot.index && guard < len {
                playback.cycle_pack_selection();
                guard += 1;
            }
            playback.step_fire();
        }
    }
}

/// Picks up a carried or equipped item on a left press over it (task 5.2).
/// Only pack and doll cells carry [`Pickable`] and [`DollCell`]/[`PackSlot`],
/// and only in the interactive (manage) overlay, so a press landing anywhere
/// else is ignored; the source index is all that is recorded, so an overlay
/// rebuild mid-drag cannot strand the drag.
pub fn handle_drag_press(
    mut presses: MessageReader<PointerPress>,
    pack_slots: Query<&PackSlot>,
    doll_cells: Query<&DollCell>,
    mut drag: ResMut<DragState>,
    playback: Res<Playback>,
) {
    if !playback.in_manage() || drag.source.is_some() {
        return;
    }
    for press in presses.read() {
        if press.button != PointerButton::Primary {
            continue;
        }
        if let Ok(slot) = pack_slots.get(press.entity) {
            drag.source = Some(DragSource::Pack(slot.index));
        } else if let Ok(cell) = doll_cells.get(press.entity) {
            drag.source = Some(DragSource::Loadout(cell.loadout_index));
        }
    }
}

/// Renders the active drag's feedback and resolves its drop (task 5.2). Each
/// frame it clears the previous frame's outlines and ghost, outlines the drop
/// target — brightening it when the core accepts the move and dimming it when
/// it refuses — draws the dragged item's icon at the cursor, and, on release,
/// calls the same playback wrapper the keyboard calls. The scene computes no
/// legality itself; every verdict comes from the playback (design decision 5).
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "a Bevy system signature whose parameters are distinct ECS resources, queries, and locals, and a cohesive drag-feedback pass that clears, outlines, ghosts, and resolves in one frame"
)]
pub fn update_drag(
    mut commands: Commands,
    mut drag: ResMut<DragState>,
    mut playback: ResMut<Playback>,
    sprites: Res<Sprites>,
    visuals: Query<Entity, With<DragVisual>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform)>,
) {
    // Clear last frame's feedback first; the current drag re-spawns below.
    for entity in &visuals {
        commands.entity(entity).despawn();
    }
    let Some(source) = drag.source else {
        return;
    };
    // A drag only lives in the manage phase; cancel if the phase moved on.
    if !playback.in_manage() {
        drag.source = None;
        return;
    }
    // Outline the drop target from the core's verdict: legal brightens, illegal
    // dims. A pack item targets its doll slot; a loadout item targets the pack.
    match source {
        DragSource::Pack(index) => {
            let verdict = playback.pack_item_drag(index);
            let outline = if verdict.legal {
                DRAG_LEGAL
            } else {
                DRAG_ILLEGAL
            };
            if let Some(slot) = verdict.slot {
                for (index, cell) in DOLL_CELLS.iter().enumerate() {
                    if cell.is_some_and(|(cell_slot, _)| cell_slot == slot) {
                        let x = DOLL_COLS.get(index % 3).copied().unwrap_or_default();
                        let y = DOLL_ROWS.get(index / 3).copied().unwrap_or_default();
                        spawn_drag_outline(
                            &mut commands,
                            outline,
                            x,
                            y,
                            DOLL_CELL.0 + 8.0,
                            DOLL_CELL.1 + 8.0,
                        );
                    }
                }
            }
        }
        DragSource::Loadout(_) => {
            let outline = if playback.can_unequip_to_pack() {
                DRAG_LEGAL
            } else {
                DRAG_ILLEGAL
            };
            // The pack grid is one row of four slots from x=16, centred here.
            spawn_drag_outline(
                &mut commands,
                outline,
                123.0,
                236.0,
                224.0,
                PACK_SLOT + 10.0,
            );
        }
    }
    // The ghost: the dragged item's icon riding the cursor. The camera is
    // pinned to the identity, so the standard cursor-to-world conversion is
    // exact (and is the same one sprite picking hits targets with).
    let (camera, camera_transform) = *camera;
    let cursor = window
        .cursor_position()
        .and_then(|pos| camera.viewport_to_world_2d(camera_transform, pos).ok());
    let archetype = match source {
        DragSource::Pack(index) => playback.run().pack.get(index).map(|item| item.archetype),
        DragSource::Loadout(index) => playback.run().items.get(index).map(|item| item.archetype),
    };
    if let (Some(archetype), Some(cursor)) = (archetype, cursor) {
        commands.spawn((
            DragVisual,
            Sprite {
                image: sprites.item(archetype).clone(),
                color: Color::WHITE,
                custom_size: Some(Vec2::new(DOLL_ICON, DOLL_ICON)),
                ..default()
            },
            Transform::from_xyz(cursor.x, cursor.y, 20.0),
        ));
    }
    // Release drops: call the wrapper the keyboard calls, so the log line is
    // identical; the wrapper enforces legality and reports its reason.
    if mouse.just_released(MouseButton::Left) {
        match source {
            DragSource::Pack(index) => playback.equip_pack_item(index),
            DragSource::Loadout(index) => playback.unequip_loadout_item(index),
        }
        drag.source = None;
    }
}

/// Spawns one transient drag outline: a border quad that sits just behind the
/// slot backdrop (task 5.2), so only the margin beyond the slot shows and the
/// slot's own icon stays readable.
#[allow(
    clippy::too_many_arguments,
    reason = "a cohesive spawn helper; color, x, y, width, and height are the outline rectangle's geometry, and bundling them into a struct would add indirection with no benefit"
)]
fn spawn_drag_outline(
    commands: &mut Commands,
    color: Color,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) {
    commands.spawn((
        DragVisual,
        Sprite {
            color,
            custom_size: Some(Vec2::new(width, height)),
            ..default()
        },
        Transform::from_xyz(x, y, 11.5),
    ));
}

/// Lights the active button: the pause button while paused, the matching
/// speed button, the inventory button while the overlay is raised, and the
/// log button while the log shows. It writes the base tint the end-of-chain
/// system composes with the hover brightening (design decision 2).
pub fn update_button_states(mut bgs: Query<(&UiButton, &mut BaseTint)>, playback: Res<Playback>) {
    for (button, mut tint) in &mut bgs {
        let active = match button.action {
            ButtonAction::Pause => playback.paused,
            ButtonAction::Speed(speed) => (playback.speed - speed).abs() < f32::EPSILON,
            ButtonAction::Inventory => {
                playback.in_manage()
                    || (playback.inventory_open()
                        && !playback.awaiting_step()
                        && !playback.done
                        && !playback.awaiting_reward())
            }
            ButtonAction::Log => playback.log_visible(),
        };
        tint.0 = if active { BUTTON_ACTIVE } else { BUTTON_COLOR };
    }
}

/// Hides or shows the bottom panel's battle log (design decision 6: hidden
/// means not drawn, nothing reflows).
pub fn update_log_visibility(
    mut panels: Query<(&LogPanel, &mut Visibility)>,
    playback: Res<Playback>,
) {
    let visibility = if playback.log_visible() {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for (_, mut panel) in &mut panels {
        *panel = visibility;
    }
}
