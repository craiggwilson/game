//! Deterministic combat resolution over plain data.
//!
//! No ECS queries happen here: battles are resolved from [`Combatant`]
//! snapshots so outcomes are unit-testable without a running app. The thin
//! ECS wrappers live in [`crate::systems`]. All modifiers are computed in
//! exact integer per-mille math (see [`crate::balance`]).

use crate::balance;
use crate::components::UniquenessState;
use crate::rules::CharacterStats;

/// One deterministic reward option an encounter can grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reward {
    /// Solar essence granted.
    pub solar: i32,
    /// Lunar essence granted.
    pub lunar: i32,
}

/// A combat encounter definition.
///
/// Encounters carry a small reward list; the run layer picks among the
/// options. Resolution deterministically grants the first option so the
/// same inputs always produce the same outcome.
#[derive(Debug, Clone, Copy)]
pub struct Encounter {
    /// Human-readable encounter name, used by the simulation harness.
    pub name: &'static str,
    /// Deterministic reward options, safest first.
    pub rewards: [Reward; 2],
}

/// A participant in a resolved battle.
#[derive(Debug, Clone)]
pub struct Combatant {
    /// Raw offensive power.
    pub potency: i32,
    /// Raw defensive power.
    pub defense: i32,
    /// Energy and stability stats driving the energy factor.
    pub stats: CharacterStats,
    /// Current uniqueness state; corruption and transformation modify
    /// potency.
    pub state: UniquenessState,
}

impl Combatant {
    /// Creates a combatant with the given raw stats and a blank state.
    #[must_use]
    pub const fn new(potency: i32, defense: i32, stats: CharacterStats) -> Self {
        Self {
            potency,
            defense,
            stats,
            state: UniquenessState::Blank,
        }
    }

    /// Effective potency after the energy factor and state bonuses, in
    /// whole points.
    #[must_use]
    pub fn effective_potency(&self) -> i32 {
        effective_power(self.potency, &self.stats, &self.state)
    }

    /// Effective defense after the energy factor, in whole points and never
    /// negative.
    #[must_use]
    pub fn effective_defense(&self) -> i32 {
        scale(self.defense, energy_factor(&self.stats))
    }
}

/// Which side won a resolved battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The attacking character won.
    Attacker,
    /// The defending character won (including ties: the attack must
    /// strictly exceed the defense to win).
    Defender,
}

/// The deterministic result of resolving a battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CombatOutcome {
    /// The winning side.
    pub winner: Side,
    /// The reward the run layer grants to the winner.
    pub reward: Reward,
}

/// Resolves a battle between two combatants deterministically.
///
/// The attacker wins when its effective potency strictly exceeds the
/// defender's effective defense; ties go to the defender. The outcome
/// always carries the encounter's first reward option so callers can
/// present a choice without changing resolution.
///
/// The seeded, chance-driven round model lives in [`crate::battle`] (the
/// `combat-chances` capability); this instant primitive stays RNG-free
/// (design D12, `combat-rng`).
#[must_use]
pub fn resolve_combat(
    attacker: &Combatant,
    defender: &Combatant,
    encounter: &Encounter,
) -> CombatOutcome {
    let winner = if attacker.effective_potency() > defender.effective_defense() {
        Side::Attacker
    } else {
        Side::Defender
    };
    let [primary, _alternative] = encounter.rewards;
    CombatOutcome {
        winner,
        reward: primary,
    }
}

/// Effective offensive power in whole points: raw potency scaled by the
/// energy factor plus any state bonus.
///
/// The energy factor is positive when the signature is below stability
/// (focused) and negative when above (unstable), capped by
/// [`balance::COMBAT_FACTOR_CAP`]. A `Transformed` character adds
/// [`balance::TRANSFORMED_POTENCY_BONUS`]; a `Corrupted` one adds a bonus
/// scaled by instability (`signature - stability`).
///
/// Shared by the instant [`Combatant`] resolution and the round-based loop
/// in [`crate::battle`], so corruption and transformation swing damage the
/// same way in both combat models.
#[must_use]
pub fn effective_power(potency: i32, stats: &CharacterStats, uniqueness: &UniquenessState) -> i32 {
    effective_power_with_item_bonus(potency, stats, uniqueness, 0)
}

/// Effective offensive power with an equipped item's per-mille potency bonus
/// folded into the same modifier as the energy factor and the state bonus.
///
/// This is [`effective_power`] plus one more additive term, so item potency
/// stacks with focus, corruption, and transformation rather than replacing
/// any of them. The instant [`Combatant`] model carries no items and goes
/// through [`effective_power`] instead.
#[must_use]
pub fn effective_power_with_item_bonus(
    potency: i32,
    stats: &CharacterStats,
    uniqueness: &UniquenessState,
    item_bonus: i32,
) -> i32 {
    let bonus = match uniqueness {
        UniquenessState::Transformed { .. } => balance::TRANSFORMED_POTENCY_BONUS,
        UniquenessState::Corrupted => {
            balance::CORRUPTION_POTENCY_PER_UNSTABLE * stats.instability()
        }
        UniquenessState::Blank | UniquenessState::Unique { .. } => 0,
    };
    scale(potency, energy_factor(stats) + bonus + item_bonus)
}

/// The combat energy factor in per-mille: positive when focused
/// (signature below stability), negative when unstable, capped by
/// [`balance::COMBAT_FACTOR_CAP`].
#[must_use]
pub fn energy_factor(stats: &CharacterStats) -> i32 {
    let raw = (stats.stability - stats.signature()) * 1000 / balance::COMBAT_FACTOR_DIVISOR;
    raw.clamp(-balance::COMBAT_FACTOR_CAP, balance::COMBAT_FACTOR_CAP)
}

/// Scales a raw stat by a per-mille modifier, rounded to the nearest whole
/// point, clamped to the +/-100% modifier range, and floored at zero.
fn scale(raw: i32, modifier_permille: i32) -> i32 {
    let modifier = modifier_permille.clamp(-1000, 1000);
    let scaled = (raw.max(0) * (1000 + modifier) + 500) / 1000;
    scaled.max(0)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::TransformationKind;
    use crate::rules::CharacterStats;

    fn encounter() -> Encounter {
        Encounter {
            name: "Test Cave",
            rewards: [Reward { solar: 8, lunar: 2 }, Reward { solar: 2, lunar: 8 }],
        }
    }

    fn combatant(potency: i32, defense: i32, solar: i32, lunar: i32, stability: i32) -> Combatant {
        Combatant::new(
            potency,
            defense,
            CharacterStats::new(solar, lunar, stability),
        )
    }

    #[test]
    fn equal_stability_higher_potency_wins() {
        // Same stability and defense; the stronger attacker breaks through.
        let attacker = combatant(12, 5, 20, 20, 60);
        let defender = combatant(12, 5, 20, 20, 60);
        let outcome = resolve_combat(&attacker, &defender, &encounter());
        assert_eq!(outcome.winner, Side::Attacker);
    }

    #[test]
    fn ties_go_to_the_defender() {
        // Attack exactly matches defense: not a breakthrough.
        let attacker = combatant(10, 5, 20, 20, 60);
        let defender = combatant(10, 10, 20, 20, 60);
        assert_eq!(attacker.effective_potency(), 13);
        assert_eq!(defender.effective_defense(), 13);
        let outcome = resolve_combat(&attacker, &defender, &encounter());
        assert_eq!(outcome.winner, Side::Defender);
    }

    #[test]
    fn unstable_energy_alters_outcomes() {
        // Same raw stats; one is focused (stability far above signature)
        // and the other unstable (signature far above stability).
        let focused = combatant(10, 5, 0, 0, 100);
        let unstable = combatant(10, 5, 100, 0, 0);
        assert!(energy_factor(&focused.stats) > 0);
        assert!(energy_factor(&unstable.stats) < 0);
        assert!(focused.effective_potency() > unstable.effective_potency());

        // Against a fixed defense, the focused attacker breaks through
        // while the unstable attacker does not.
        let defender = combatant(0, 10, 50, 50, 50);
        assert_eq!(
            resolve_combat(&focused, &defender, &encounter()).winner,
            Side::Attacker
        );
        assert_eq!(
            resolve_combat(&unstable, &defender, &encounter()).winner,
            Side::Defender
        );
    }

    #[test]
    fn energy_factor_is_capped() {
        let wildly_focused = combatant(0, 0, 0, 0, 10_000);
        assert_eq!(
            energy_factor(&wildly_focused.stats),
            balance::COMBAT_FACTOR_CAP
        );
        let wildly_unstable = combatant(0, 0, 10_000, 0, 0);
        assert_eq!(
            energy_factor(&wildly_unstable.stats),
            -balance::COMBAT_FACTOR_CAP
        );
    }

    #[test]
    fn corruption_grants_a_scaling_potency_bonus() {
        let base_stats = CharacterStats::new(50, 30, 20); // 30 points unstable
        let plain = Combatant::new(10, 0, base_stats);
        let corrupted = Combatant {
            state: UniquenessState::Corrupted,
            ..Combatant::new(10, 0, base_stats)
        };
        assert!(corrupted.effective_potency() > plain.effective_potency());

        // Deeper instability means a bigger bonus.
        let shallow_stats = CharacterStats::new(25, 0, 20);
        let shallow = Combatant {
            state: UniquenessState::Corrupted,
            ..Combatant::new(10, 0, shallow_stats)
        };
        assert!(corrupted.effective_potency() > shallow.effective_potency());
    }

    #[test]
    fn transformed_grants_a_potency_surge() {
        let plain = combatant(10, 5, 20, 20, 60);
        let transformed = Combatant {
            state: UniquenessState::Transformed {
                kind: TransformationKind::Solar,
                ticks: 1,
            },
            ..plain
        };
        // +50% on top of the capped focus factor.
        assert_eq!(transformed.effective_potency(), 18);
        assert_eq!(plain.effective_potency(), 13);
    }

    #[test]
    fn resolution_is_deterministic_and_carries_the_first_reward() {
        let attacker = combatant(12, 5, 20, 20, 60);
        let defender = combatant(8, 5, 20, 20, 60);
        let enc = encounter();
        let first = resolve_combat(&attacker, &defender, &enc);
        let second = resolve_combat(&attacker, &defender, &enc);
        assert_eq!(first, second);
        assert_eq!(first.winner, Side::Attacker);
        let [primary_reward, _alternative] = enc.rewards;
        assert_eq!(first.reward, primary_reward);
    }
}
