//! Balance constants and the pure threshold math for the energy,
//! corruption, and combat loop.
//!
//! Every tuning number for the core mechanics lives here so that balance
//! changes are a single-file edit. The threshold functions operate on raw
//! integers (no ECS, no structs) and are consumed by [`crate::rules`] and
//! [`crate::combat`].
//!
//! Percentage-style constants are expressed in per-mille (1000 = 100%) so
//! the whole combat loop stays in exact integer math.

use crate::battle::Chances;
use crate::combat::Reward;
use crate::components::{ItemArchetype, Slot};

/// Divisor converting the loadout's luck into the Rare tier's offer weight.
///
/// (`combat-rng`, design D8): every 100 per-mille of luck adds one point
/// of draw weight. Uncapped — stacking luck is a legitimate exploit.
pub const LUCK_WEIGHT_DIVISOR: i32 = 100;

/// Cap on the crit damage bonus a physical strike can carry, in per-mille
/// (the same ceiling potency enjoys): the fold stops here so stacking crit
/// damage items cannot run away with the combat math.
pub const MAX_CRIT_DAMAGE_PERMILLES: i32 = 500;

/// The fixed base chance profile every enemy carries at every wave.
///
/// (`combat-rng`, design D3): wave generation stays a pure function of the
/// wave index, so the profile is a constant rather than rolled or scaled.
/// PLACEHOLDERS Craig sanctioned 2026-12-15: modest non-zero values so the
/// symmetric mechanics are live in shipped play; the balance lane owns the
/// final numbers. Lowered from dodge 40 / crit 40 + damage 200 / stun 20 /
/// counter 20 by the balance tuning (`balance-tuning`, design D2 knob 1):
/// the placeholder profile roughly doubled expected enemy threat and blunted
/// ~40% of the player's additive volley, shortening the seed-0x55 arc; the
/// halving brings the threat multiplier toward ×1.2 while the mechanics stay
/// live (D4).
pub const ENEMY_CHANCES: Chances = Chances {
    counter_chance: 10,
    crit_chance: 20,
    crit_damage: 150,
    dodge: 20,
    luck: 0,
    stun_chance: 10,
};

/// Health every battle combatant starts with when its stat block sets none.
pub const BATTLE_START_HEALTH: i32 = 30;

/// Magical shield every battle combatant starts with when its stat block
/// sets none.
pub const BATTLE_START_MAGICAL_SHIELD: i32 = 8;

/// Physical shield every battle combatant starts with when its stat block
/// sets none.
pub const BATTLE_START_PHYSICAL_SHIELD: i32 = 8;

/// Flat damage reduction assumed for a damage type a stat table does not
/// resist.
pub const DEFAULT_RESISTANCE: i32 = 0;

/// Essence an enemy with no stat-table reward of its own drops on defeat.
pub const DEFAULT_ENEMY_ESSENCE: Reward = Reward { solar: 6, lunar: 3 };

/// Rounds a round-based battle can run before it is called a stalemate.
///
/// A safety bound, not a pacing knob: a battle where neither side can
/// damage the other (both immune to each other's damage type, say) would
/// otherwise never terminate.
pub const MAX_BATTLE_ROUNDS: u32 = 40;

/// Health an active poison status removes from its target per round.
pub const POISON_DAMAGE_PER_TICK: i32 = 2;

/// Rounds an applied poison status lasts, counting the round it lands in.
pub const POISON_ROUNDS: u32 = 3;

/// Energy signature at or above which a `Blank` character triggers a
/// Uniqueness event.
pub const UNIQUENESS_THRESHOLD: i32 = 100;

/// Energy signature above `stability + CORRUPTION_MARGIN` pushes a character
/// into the corrupted state.
pub const CORRUPTION_MARGIN: i32 = 20;

/// Minimum stability, at the moment the threshold is crossed, for the
/// crossing to yield the permanent `Unique` outcome instead of a temporary
/// transformation.
pub const UNIQUE_STABILITY_REQUIREMENT: i32 = 60;

/// Number of run ticks a `Transformed` state lasts before reverting to the
/// character's prior state.
pub const TRANSFORMED_TICKS: u32 = 3;

/// Multiplicative potency bonus a `Transformed` character fights with while
/// the transformation lasts, in per-mille (500 = +50%).
pub const TRANSFORMED_POTENCY_BONUS: i32 = 500;

/// Corruption potency bonus gained per point of instability, in per-mille.
///
/// At 10, a character 30 points past its stability fights with +30%
/// potency.
pub const CORRUPTION_POTENCY_PER_UNSTABLE: i32 = 10;

/// Base item condition lost per corrupted tick, before instability scaling.
pub const CORRUPTION_DEGRADATION_BASE: i32 = 1;

/// Points of instability per extra point of degradation per corrupted tick.
///
/// At 10, a character 30 points unstable loses `1 + 30 / 10 = 4` condition
/// per tick per item.
pub const CORRUPTION_DEGRADATION_PER_UNSTABLE: i32 = 10;

/// Divisor converting the stability surplus (`stability - signature`),
/// scaled to per-mille, into the combat energy factor.
///
/// At 50, being 25 points below stability yields a raw factor of +500
/// per-mille before the cap.
pub const COMBAT_FACTOR_DIVISOR: i32 = 50;

/// Cap on the absolute combat energy factor in per-mille, keeping focused
/// and unstable modifiers within +/-25% of raw potency or defense.
pub const COMBAT_FACTOR_CAP: i32 = 250;

/// Ability name granted to a character reaching the `Unique` state until
/// real abilities exist (content is Phase 3).
pub const DEFAULT_UNIQUE_ABILITY: &str = "Uniqueness";

/// Cap on the potency bonus an item loadout can stack, in per-mille.
///
/// Per-item magnitudes live on the effect itself; this bounds the total so
/// stacking several potency items cannot run away with the combat math.
pub const MAX_ITEM_POTENCY_PERMILLES: i32 = 500;

/// Stability points a physical item adds while equipped.
pub const PHYSICAL_STABILITY: i32 = 5;

/// Weight a physical item occupies.
pub const PHYSICAL_WEIGHT: i32 = 3;

/// Energy pressure a physical item contributes.
pub const PHYSICAL_PRESSURE: i32 = 0;

/// Stability points a magic/energy item adds while equipped.
pub const MAGIC_STABILITY: i32 = 0;

/// Weight a magic/energy item occupies.
pub const MAGIC_WEIGHT: i32 = 1;

/// Energy pressure a magic/energy item contributes.
pub const MAGIC_PRESSURE: i32 = 4;

/// Stability points an artifact item adds while equipped (negative: artifacts
/// destabilize).
pub const ARTIFACT_STABILITY: i32 = -6;

/// Weight an artifact item occupies.
pub const ARTIFACT_WEIGHT: i32 = 2;

/// Energy pressure an artifact item contributes.
pub const ARTIFACT_PRESSURE: i32 = 10;

/// Weight capacity a character starts with before stability scaling.
pub const BASE_WEIGHT_CAPACITY: i32 = 10;

/// Points of base stability per extra unit of weight capacity.
///
/// At 10, every 10 points of stability grant one more weight of capacity.
pub const CAPACITY_PER_STABILITY: i32 = 10;

/// Positions a paired equipment slot holds: hands and rings each hold two.
///
/// Craig's slot list (2026-12-07, revised the same day): hand items are
/// interchangeable ("left or right doesn't matter"), so hands and rings
/// pair — two positions each, a two-handed item taking both — while every
/// other slot is specific.
pub const PAIRED_SLOT_CAPACITY: usize = 2;

/// Positions a specific equipment slot holds: every slot except hands and
/// rings.
pub const SPECIFIC_SLOT_CAPACITY: usize = 1;

/// Positions the backpack holds: every carried item is one position.
///
/// The pack carries by count, not weight (design decision 1, `backpack`):
/// Craig's "carry some number of things" (2026-12-07) — count is the literal
/// dial, and weight stays the equipment constraint. Two dials on one space
/// would muddy both; a weight-based pack is a capacity-accessor edit.
pub const BACKPACK_CAPACITY: usize = 4;

/// Floor on effective stability, so a loadout of stability reducers cannot
/// drive the corruption comparison below zero.
pub const MIN_EFFECTIVE_STABILITY: i32 = 0;

/// Potency bonus granted by the Balanced Alignment affinity, in per-mille.
///
/// Balanced Alignment: one physical and one magic/energy item equipped
/// together — the matter and energy pairing the Solar-Lunar Alignment vision
/// describes.
pub const BALANCED_ALIGNMENT_PERMILLES: i32 = 150;

// Set bonuses. Each magnitude is what a completed set grants (see
// `catalog`); demo tuning, one-constant edits to change.

/// Potency the Massive Rift set grants at its completion threshold, in
/// per-mille.
pub const MASSIVE_RIFT_POTENCY_PERMILLES: i32 = 200;

/// Stability the Deep Sea Connection set grants at its completion threshold.
pub const DEEP_SEA_STABILITY: i32 = 8;

/// Physical resistance the Petrificant Guard set grants at its completion
/// threshold.
pub const PETRIFICANT_RESISTANCE: i32 = 4;

/// Potency the Blightbound set grants at its completion threshold, in
/// per-mille.
pub const BLIGHTBOUND_POTENCY_PERMILLES: i32 = 150;

// Content phase first batch (`catalog-expansion`). Demo tuning in the
// established ranges (design decision 6): potency effects 80–130 with set
// bonuses 150–180, stability 2–6 with bonuses up to 7, resistance items 1–3
// with set bonuses 3.

/// Potency the Cinderfall Pact set grants at its completion threshold, in
/// per-mille.
pub const CINDERFALL_POTENCY_PERMILLES: i32 = 180;

/// Stability the Stillwater Vigil set grants at its completion threshold.
pub const STILLWATER_STABILITY: i32 = 7;

/// Potency the Venomsoak Regalia set grants at its completion threshold, in
/// per-mille.
pub const VENOMSOAK_POTENCY_PERMILLES: i32 = 150;

/// Lunar resistance the Moonveil Wards set grants at its completion
/// threshold.
pub const MOONVEIL_RESISTANCE: i32 = 3;

/// Solar resistance the Emberguard Aegis set grants at its completion
/// threshold.
pub const EMBERGUARD_RESISTANCE: i32 = 3;

// Reward offer curve. Every number `reward::offer_rewards` derives from the
// run seed and the wave index lives here, so the offer pacing is a
// single-block edit.

/// Reward choices presented after each victory: pick 1-of-3 every wave.
pub const REWARD_OFFER_COUNT: usize = 3;

/// Waves between reward milestones, presenting the fuller pool including
/// Rare-tier options.
pub const REWARD_MILESTONE_EVERY: i32 = 5;

/// Milestones between innate ability offers: every other milestone presents
/// an innate ability (waves 10, 20, ...).
pub const REWARD_INNATE_EVERY: i32 = 2;

/// Draw weight of a Common item in an offer pool.
pub const OFFER_WEIGHT_COMMON: i32 = 6;

/// Draw weight of an Uncommon item in an offer pool.
pub const OFFER_WEIGHT_UNCOMMON: i32 = 3;

/// Draw weight of a Rare item in an offer pool (milestones only).
pub const OFFER_WEIGHT_RARE: i32 = 1;

/// Attack potency an innate ability may grant, in per-mille.
pub const INNATE_POTENCY_PERMILLES: i32 = 100;

/// Stability an innate ability may grant.
pub const INNATE_STABILITY: i32 = 8;

// The potion layer (`active-potion-use`). Probe targets chosen with the
// change, recorded in its design doc; vetoable one-constant edits.

/// Potions the potion belt carries.
///
/// A small belt (design decision 2, `active-potion-use`): potions ride a
/// dedicated count-capped space, separate from the backpack, so consumables
/// never contest pack positions or enter the aura fold.
pub const POTION_BELT_CAPACITY: usize = 3;

/// Health a healing potion restores, capped at the target's maximum.
///
/// A third of the run's Health budget (60 at the frontends' start): the
/// headline recovery under persistent Health, meaningful between waves under
/// attrition without erasing it.
pub const HEALING_POTION_RESTORE: i32 = 20;

/// Attack potency a potency potion grants for the rest of the battle, in
/// per-mille.
///
/// Above the largest single item effect and in the set-bonus range: a
/// consumable spike worth a belt position, kept to the simplest meaningful
/// shape — no round-decay timer (design decision 3).
pub const POTENCY_POTION_PERMILLES: i32 = 200;

/// Health fraction (per-mille of maximum) below which the autobattler drinks
/// a healing potion before the enemy phase.
///
/// "Death is almost upon us" approximated by a threshold rather than
/// predicting the killing blow (design decision 5): at 300, a 60-budget
/// character drinks below 18 Health.
pub const AUTO_DRINK_HEALTH_PERMILLES: i32 = 300;

// The meta layer (`meta-progression`). Deep runs discover Artifact Shards:
// the first drop sits where a typical arc ends, so one run bootstraps the
// meta, and the interval keeps later shards earned, not granted.

/// The wave an Artifact Shard first drops at.
pub const SHARD_FIRST_DROP: i32 = 8;

/// Waves between Artifact Shard drops after the first (8, 12, 16, ...).
pub const SHARD_EVERY: i32 = 4;

// Wave generation curve. Every number `wave::generate_wave` derives from the
// wave index lives here, so the difficulty curve is a single-block edit.

/// Enemies the first wave's formation holds.
pub const WAVE_BASE_GROUP: i32 = 1;

/// Waves per additional enemy in the formation, past the base group.
pub const WAVE_GROUP_STEP: i32 = 2;

/// Cap on the enemies one formation holds.
pub const WAVE_MAX_GROUP: i32 = 3;

/// Health each enemy of the first wave starts with.
pub const WAVE_BASE_HEALTH: i32 = 14;

/// Extra Health each enemy gains per wave.
///
/// Lowered from 6 by the balance pass: at 6 the slope outran additive item
/// damage and stalled the demo arc at wave 12. Lowered again by the
/// persistent-health re-tune: with Health persisting across waves, the slope
/// sets how fast late battles drag, and a flatter slope keeps attrition
/// gradual enough that one Health budget reads as a run. Lowered once more
/// by the balance tuning (`balance-tuning`, design D2 knob 4): the
/// combat-rng profile re-tune had shortened the seed-0x55 arc to 12/13; the
/// flatter slope restores depth toward the ~15+ band without re-steepening
/// late battles into a drag.
pub const WAVE_HEALTH_PER_WAVE: i32 = 1;

/// Potency each enemy of the first wave strikes with.
pub const WAVE_BASE_POTENCY: i32 = 3;

/// Waves per +1 potency each enemy gains.
///
/// Slowed from 3 by the persistent-health re-tune: enemy potency is the damage
/// that grinds the carried Health budget down, so a gentler slope keeps the
/// attrition gradual over a ~12-wave run instead of spiking mid-run.
pub const WAVE_POTENCY_EVERY: i32 = 7;

/// Shield points (each layer) enemies of the first wave start with.
pub const WAVE_BASE_SHIELD: i32 = 8;

/// Waves per +1 shield point (each layer) enemies gain.
pub const WAVE_SHIELD_EVERY: i32 = 4;

/// Solar essence each enemy of the first wave drops.
pub const WAVE_BASE_SOLAR: i32 = 6;

/// Lunar essence each enemy of the first wave drops.
pub const WAVE_BASE_LUNAR: i32 = 3;

/// Waves per +1 solar essence each enemy drops.
pub const WAVE_SOLAR_EVERY: i32 = 2;

/// Waves per +1 lunar essence each enemy drops.
pub const WAVE_LUNAR_EVERY: i32 = 3;

/// The stability modifier an archetype contributes while equipped.
#[must_use]
pub const fn archetype_stability(archetype: ItemArchetype) -> i32 {
    match archetype {
        ItemArchetype::Physical => PHYSICAL_STABILITY,
        ItemArchetype::Magic => MAGIC_STABILITY,
        ItemArchetype::Artifact => ARTIFACT_STABILITY,
    }
}

/// The weight an archetype occupies.
#[must_use]
pub const fn archetype_weight(archetype: ItemArchetype) -> i32 {
    match archetype {
        ItemArchetype::Physical => PHYSICAL_WEIGHT,
        ItemArchetype::Magic => MAGIC_WEIGHT,
        ItemArchetype::Artifact => ARTIFACT_WEIGHT,
    }
}

/// The energy pressure an archetype contributes.
#[must_use]
pub const fn archetype_pressure(archetype: ItemArchetype) -> i32 {
    match archetype {
        ItemArchetype::Physical => PHYSICAL_PRESSURE,
        ItemArchetype::Magic => MAGIC_PRESSURE,
        ItemArchetype::Artifact => ARTIFACT_PRESSURE,
    }
}

/// Weight capacity for a character with `base_stability` stability.
#[must_use]
pub const fn weight_capacity(base_stability: i32) -> i32 {
    BASE_WEIGHT_CAPACITY + base_stability / CAPACITY_PER_STABILITY
}

/// The number of slot positions `slot` holds: paired slots (hand, ring) hold
/// two, every other slot holds one.
#[must_use]
pub const fn slot_capacity(slot: Slot) -> usize {
    match slot {
        Slot::Hand | Slot::Ring => PAIRED_SLOT_CAPACITY,
        Slot::Helmet | Slot::Body | Slot::Boots | Slot::Necklace => SPECIFIC_SLOT_CAPACITY,
    }
}

/// The number of items the backpack carries: one position per item, capped
/// by [`BACKPACK_CAPACITY`]. Weight does not apply to the pack.
#[must_use]
pub const fn pack_capacity() -> usize {
    BACKPACK_CAPACITY
}

/// Whether an energy signature has crossed the uniqueness threshold.
#[must_use]
pub const fn crosses_uniqueness_threshold(signature: i32) -> bool {
    signature >= UNIQUENESS_THRESHOLD
}

/// Whether stability is high enough, at the moment of a threshold crossing,
/// for the outcome to be the permanent `Unique` state instead of a
/// temporary transformation.
#[must_use]
pub const fn containment_holds(stability: i32) -> bool {
    stability >= UNIQUE_STABILITY_REQUIREMENT
}

/// Whether a signature this far above stability puts the character at
/// corruption risk (strictly more than [`CORRUPTION_MARGIN`] above).
#[must_use]
pub const fn is_corruption_risk(signature: i32, stability: i32) -> bool {
    signature > stability + CORRUPTION_MARGIN
}

/// Instability in points (`signature - stability`), floored at zero.
#[must_use]
pub const fn instability(signature: i32, stability: i32) -> i32 {
    let diff = signature - stability;
    if diff > 0 { diff } else { 0 }
}

/// Item condition lost per corrupted tick, scaling with instability.
#[must_use]
pub const fn degradation_rate(signature: i32, stability: i32) -> i32 {
    CORRUPTION_DEGRADATION_BASE
        + instability(signature, stability) / CORRUPTION_DEGRADATION_PER_UNSTABLE
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniqueness_threshold_crossing() {
        assert!(!crosses_uniqueness_threshold(UNIQUENESS_THRESHOLD - 1));
        assert!(crosses_uniqueness_threshold(UNIQUENESS_THRESHOLD));
        assert!(crosses_uniqueness_threshold(UNIQUENESS_THRESHOLD + 1));
    }

    #[test]
    fn containment_requires_stability() {
        assert!(!containment_holds(UNIQUE_STABILITY_REQUIREMENT - 1));
        assert!(containment_holds(UNIQUE_STABILITY_REQUIREMENT));
    }

    #[test]
    fn corruption_margin_is_strict() {
        // Exactly at the margin is safe; one point past it is not.
        let stability = 40;
        let at_margin = stability + CORRUPTION_MARGIN;
        assert!(!is_corruption_risk(at_margin, stability));
        assert!(is_corruption_risk(at_margin + 1, stability));
        // Any energy at or below stability is never a risk.
        assert!(!is_corruption_risk(stability, stability));
        assert!(!is_corruption_risk(0, stability));
    }

    #[test]
    fn instability_floors_at_zero() {
        assert_eq!(instability(30, 40), 0);
        assert_eq!(instability(70, 40), 30);
    }

    #[test]
    fn degradation_scales_with_instability() {
        // No instability: base rate only.
        assert_eq!(degradation_rate(40, 40), CORRUPTION_DEGRADATION_BASE);
        // 30 points unstable at 10 points per step: base + 3.
        assert_eq!(
            degradation_rate(70, 40),
            CORRUPTION_DEGRADATION_BASE + 30 / CORRUPTION_DEGRADATION_PER_UNSTABLE
        );
    }

    #[test]
    fn paired_slots_hold_two_and_specific_slots_hold_one() {
        // Craig's slot list: hands and rings pair, everything else is specific.
        assert_eq!(slot_capacity(Slot::Hand), PAIRED_SLOT_CAPACITY);
        assert_eq!(slot_capacity(Slot::Ring), PAIRED_SLOT_CAPACITY);
        assert_eq!(slot_capacity(Slot::Helmet), SPECIFIC_SLOT_CAPACITY);
        assert_eq!(slot_capacity(Slot::Body), SPECIFIC_SLOT_CAPACITY);
        assert_eq!(slot_capacity(Slot::Boots), SPECIFIC_SLOT_CAPACITY);
        assert_eq!(slot_capacity(Slot::Necklace), SPECIFIC_SLOT_CAPACITY);
    }

    #[test]
    fn the_pack_carries_by_count() {
        // The pack is count-capped, not weight-capped: each carried item is
        // one position against the capacity.
        assert_eq!(pack_capacity(), BACKPACK_CAPACITY);
        assert_eq!(BACKPACK_CAPACITY, 4);
    }
}
