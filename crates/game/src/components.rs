//! ECS components for the game.

use std::fmt;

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

/// The body-part slot an item is worn in.
///
/// Six slot types, eight equipped positions: hand and ring slots hold two
/// positions each, every other slot holds one (see
/// [`crate::balance::slot_capacity`]). Hand items are interchangeable — a
/// slot is a type, not a left or right position — and a two-handed hand
/// item occupies both hand positions. Occupancy derives from the equipped
/// items, so it follows the current arrangement: unequipping frees a
/// position and equipping takes one (see [`crate::itemization`]'s swap
/// operations).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    /// Head.
    Helmet,
    /// Torso.
    Body,
    /// Feet.
    Boots,
    /// A held item — hands pair, so two fit.
    Hand,
    /// A ring — rings pair, so two fit.
    Ring,
    /// An amulet.
    Necklace,
}

impl fmt::Display for Slot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Body => "Body",
            Self::Boots => "Boots",
            Self::Hand => "Hand",
            Self::Helmet => "Helmet",
            Self::Necklace => "Necklace",
            Self::Ring => "Ring",
        };
        f.write_str(name)
    }
}

/// The named item set an item belongs to.
///
/// Every item belongs to exactly one set, and an equipped set reaching its
/// completion threshold grants the bonus its [`crate::catalog`] definition
/// carries. The demo catalog's six sets, the content phase's first batch
/// (`catalog-expansion`), and the meta layer's six era relics
/// (`meta-progression`); later batches grow the catalog on this schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SetId {
    /// The Blightbound poison set.
    Blightbound,
    /// The Cinderfall Pact pure-solar burst offense set.
    CinderfallPact,
    /// The Deep Sea Connection stability set.
    DeepSea,
    /// The Emberguard Aegis solar-resistance and shield set.
    EmberguardAegis,
    /// The Era 1 Keystone single-item relic set: the keystone's power is
    /// its own.
    Era1Keystone,
    /// The Era 4 Fang single-item relic set: the fang's power is its own.
    Era4Fang,
    /// The Era 6 Relics single-item set: the Elixir's save is its own power.
    Era6Relics,
    /// The Era 6 Remedy single-item relic set: the remedy's save is its own
    /// power.
    Era6Remedy,
    /// The Era 7 Sunfire single-item relic set: the sunfire's power is its
    /// own.
    Era7Sunfire,
    /// The Era 8 Tideheart single-item relic set: the tideheart's power is
    /// its own.
    Era8Tideheart,
    /// The Era 9 Moonglass single-item relic set: the moonglass's power is
    /// its own.
    Era9Moonglass,
    /// The Massive Rift solar/lunar offense set.
    MassiveRift,
    /// The Moonveil Wards lunar-resistance set.
    MoonveilWards,
    /// The Petrificant Guard resistance set.
    Petrificant,
    /// The Riftheart single-item set: the Riftheart's power is its own.
    Riftheart,
    /// The Singularity single-item set: the Chaos Orb's power is its own.
    Singularity,
    /// The Stillwater Vigil corruption-sustain set.
    StillwaterVigil,
    /// The Venomsoak Regalia poison set: the heavier blight lineage.
    VenomsoakRegalia,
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

/// The character's backpack: a count-capped carry space alongside
/// [`Equipment`].
///
/// Each carried item is one position against
/// [`crate::balance::BACKPACK_CAPACITY`]; weight stays the equipment
/// constraint and does not apply to the pack. Carried items grant their
/// explicit effects as an aura — folded into the same aggregation points as
/// equipped items' effects — but contribute no loadout identity (no archetype
/// stability profile, no pressure, no weight, no affinity membership), and
/// they do not degrade: the pack is safe storage.
#[derive(Component, Default)]
pub struct Backpack {
    /// Items currently carried in the pack.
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
/// An item is either worn in one [`Slot`], whose capacity the equip check
/// respects, or carried in the backpack (see [`Backpack`]) with no slot —
/// `slot: None`. Four modifiers exist: an archetype that shapes the item's
/// stability, weight, and energy-pressure identity (see [`ItemArchetype`]),
/// an energy modifier that scales essence gains, a condition that corruption
/// permanently degrades, and the combat effects the item grants (see
/// [`crate::items`]). Every item also belongs to exactly one named [`SetId`]:
/// enough equipped members complete the set and grant its bonus (see
/// [`crate::catalog`]). The effective energy modifier is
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
    /// Combat effects the item grants while equipped, or as a carry aura
    /// while packed. Empty for an item that only scales essence gains.
    pub effects: Vec<ItemEffect>,
    /// Percentage modifier applied to energy gains at full condition
    /// (e.g. `20` means +20% essence).
    pub energy_modifier: i32,
    /// The named set this item belongs to; equipped members count toward the
    /// set's completion (design decision 9, `item-sets`).
    pub set: SetId,
    /// The body-part slot this item is worn in, or `None` for an item
    /// carried in the backpack instead of equipped.
    pub slot: Option<Slot>,
    /// Whether the item is two-handed: a two-handed hand item occupies both
    /// hand positions, so it is equippable only while both are free and no
    /// other hand item fits while it is equipped. Ignored without a hand
    /// slot.
    pub two_handed: bool,
}

impl Item {
    /// Creates a new item at full condition carrying no combat effects.
    /// One-handed; see [`Item::with_two_handed`] for the two-handed mark.
    /// `slot` is `None` for an item meant to be carried in the backpack.
    #[must_use]
    pub const fn new(
        energy_modifier: i32,
        archetype: ItemArchetype,
        set: SetId,
        slot: Option<Slot>,
    ) -> Self {
        Self {
            archetype,
            condition: 100,
            effects: Vec::new(),
            energy_modifier,
            set,
            slot,
            two_handed: false,
        }
    }

    /// Marks the item two-handed, so it occupies both hand positions when
    /// equipped: either one big two-handed item, or two one-handed ones.
    #[must_use]
    pub const fn with_two_handed(mut self) -> Self {
        self.two_handed = true;
        self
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
