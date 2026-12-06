//! ECS components for the game.

use bevy::ecs::component::Component;

use crate::items::ItemEffect;

/// The stat identity an item's archetype gives it.
///
/// Each archetype contributes a stability modifier, a weight, and an energy
/// pressure while equipped; the magnitudes live in [`crate::balance`], and
/// [`crate::itemization`] folds them into the loadout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum ItemArchetype {
    /// Heavy gear that anchors stability and resists corruption.
    #[default]
    Physical,
    /// Light gear that raises energy pressure instead of stability.
    Magic,
    /// High-impact gear that swings stability and pressure hard, for better
    /// or worse.
    Artifact,
}

/// Equipment carried by a character entity.
///
/// Items are kept on the character rather than as separate entities because
/// the core rules only need the aggregated list (energy modifiers, combat
/// effects, and condition) when resolving rewards, corruption, and combat.
#[derive(Component, Default)]
pub struct Equipment {
    /// Items currently carried by the character.
    pub items: Vec<Item>,
}

/// Health component.
///
/// The whittle-down resource of a round-based battle: shields absorb first,
/// then Health, and reaching zero ends the fight.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Health {
    /// Current health points.
    pub current: i32,
    /// Maximum health points.
    pub max: i32,
}

impl Health {
    /// Creates a new `Health` component.
    #[must_use]
    pub const fn new(max: i32) -> Self {
        Self { current: max, max }
    }
}

/// Marks an entity as a member of the enemy formation.
///
/// Query order is unspecified, so the battle systems sort on `index` rather
/// than on entity order: the lowest index is frontmost, and that is the
/// enemy the player strikes.
#[derive(Component)]
pub struct Enemy {
    /// Position in the formation, frontmost being `0`.
    pub index: usize,
}

/// An item carried by a character.
///
/// Four modifiers exist: an archetype that shapes the item's stability,
/// weight, and energy-pressure identity (see [`ItemArchetype`]), an energy
/// modifier that scales essence gains, a condition that corruption permanently
/// degrades, and the combat effects the item grants while equipped (see
/// [`crate::items`]). The effective energy modifier is
/// `energy_modifier * condition / 100`, so degradation also shrinks the
/// item's contribution to energy growth. Combat effects and the archetype
/// profile are not scaled by condition — an item keeps fighting at any
/// condition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The archetype shaping this item's stability, weight, and pressure.
    pub archetype: ItemArchetype,
    /// Current condition; starts at 100 and is permanently reduced while
    /// the carrier is corrupted.
    pub condition: i32,
    /// Combat effects the item grants while equipped. Empty for an item that
    /// only scales essence gains.
    pub effects: Vec<ItemEffect>,
    /// Percentage modifier applied to energy gains at full condition
    /// (e.g. `20` means +20% essence).
    pub energy_modifier: i32,
}

impl Item {
    /// Creates a new item at full condition carrying no combat effects.
    #[must_use]
    pub const fn new(energy_modifier: i32, archetype: ItemArchetype) -> Self {
        Self {
            archetype,
            condition: 100,
            effects: Vec::new(),
            energy_modifier,
        }
    }

    /// The energy modifier after condition scaling.
    #[must_use]
    pub const fn effective_modifier(&self) -> i32 {
        self.energy_modifier * self.condition / 100
    }
}

/// The lunar half of a character's energy signature.
#[derive(Component, Default)]
pub struct LunarEnergy(pub i32);

/// Marks an entity as the player.
#[derive(Component, Default)]
pub struct Player;

/// The solar half of a character's energy signature.
#[derive(Component, Default)]
pub struct SolarEnergy(pub i32);

/// The character's capacity to keep high energy under control.
#[derive(Component, Default)]
pub struct Stability(pub i32);

/// The kind of energy that drove a transformation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformationKind {
    /// Driven by the solar half of the signature.
    Solar,
    /// Driven by the lunar half of the signature.
    Lunar,
}

/// The uniqueness lifecycle state of a character.
///
/// Transitions are driven only by the systems in [`crate::systems`], which
/// compare energy and stability against the thresholds in [`crate::balance`].
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub enum UniquenessState {
    /// Starting state: an ordinary character still accumulating energy.
    Blank,
    /// Permanent achieved state. No transition takes a `Unique` character
    /// back out, not even corruption.
    Unique {
        /// The unique ability the character gained.
        ability: String,
    },
    /// Temporary potency surge triggered by crossing the threshold with low
    /// stability. Reverts to [`UniquenessState::Blank`] when its ticks
    /// expire; energy is unchanged.
    Transformed {
        /// The energy type that drove the transformation.
        kind: TransformationKind,
        /// Remaining run ticks before the transformation reverts.
        ticks: u32,
    },
    /// Loss of player control, triggered by an energy signature far above
    /// stability. Grants a potency bonus while equipped items degrade
    /// permanently.
    Corrupted,
}
