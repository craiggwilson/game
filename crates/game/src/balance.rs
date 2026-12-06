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

use crate::combat::Reward;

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
}
