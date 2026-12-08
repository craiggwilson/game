//! Pure game rules over plain data: energy accumulation and the
//! uniqueness/corruption state machines.
//!
//! Every function here is a free function over [`CharacterStats`] and the
//! component types, with no ECS access, so the whole loop is unit-testable
//! without an `App`. Threshold math lives in [`crate::balance`]; the thin
//! ECS wrappers live in [`crate::systems`].

use crate::balance;
use crate::combat::Reward;
use crate::components::{Item, TransformationKind, UniquenessState};
use crate::items::EffectKind;

/// The energy and stability stats that drive the core rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharacterStats {
    /// Solar half of the energy signature.
    pub solar: i32,
    /// Lunar half of the energy signature.
    pub lunar: i32,
    /// The character's capacity to keep energy under control.
    pub stability: i32,
}

impl CharacterStats {
    /// Creates stats from the individual components.
    #[must_use]
    pub const fn new(solar: i32, lunar: i32, stability: i32) -> Self {
        Self {
            solar,
            lunar,
            stability,
        }
    }

    /// The energy signature: the sum of the solar and lunar halves.
    #[must_use]
    pub const fn signature(&self) -> i32 {
        self.solar + self.lunar
    }

    /// Whether the signature exceeds `stability + CORRUPTION_MARGIN`,
    /// putting the character at corruption risk.
    #[must_use]
    pub const fn is_corruption_risk(&self) -> bool {
        balance::is_corruption_risk(self.signature(), self.stability)
    }

    /// The instability in points (`signature - stability`, floored at
    /// zero).
    #[must_use]
    pub const fn instability(&self) -> i32 {
        balance::instability(self.signature(), self.stability)
    }

    /// The item condition lost per corrupted tick, scaling with
    /// instability.
    #[must_use]
    pub const fn degradation_rate(&self) -> i32 {
        balance::degradation_rate(self.signature(), self.stability)
    }
}

/// Applies an essence reward to the character's energy, scaled by the
/// combined effective energy modifiers of the equipped items.
///
/// Energy never decreases on its own: non-positive gains are ignored.
pub fn apply_reward(stats: &mut CharacterStats, reward: &Reward, items: &[Item]) {
    let modifier: i32 = items.iter().map(Item::effective_modifier).sum();
    stats.solar = (stats.solar + scaled_gain(reward.solar, modifier)).max(0);
    stats.lunar = (stats.lunar + scaled_gain(reward.lunar, modifier)).max(0);
}

/// Permanently degrades every item's condition by `rate`, floored at zero.
///
/// Degradation is never reversed by recovery or purification.
pub fn degrade_items(items: &mut [Item], rate: i32) {
    for item in items {
        item.condition = (item.condition - rate).max(0);
    }
}

/// Purifies a corrupted character, removing the corruption without
/// touching the energy signature. Returns `None` for any other state.
#[must_use]
pub const fn purify(state: &UniquenessState) -> Option<UniquenessState> {
    match state {
        UniquenessState::Corrupted => Some(UniquenessState::Blank),
        UniquenessState::Blank
        | UniquenessState::Unique { .. }
        | UniquenessState::Transformed { .. } => None,
    }
}

/// Purifies a corrupted character only while an item carries a purification
/// effect.
///
/// Composes [`purify`] with the charm check: purification is a passive with
/// no condition and no use count, so carrying the charm is the whole cost.
/// Takes any iterator of items, so equipped and backpack items fold into the
/// same check when chained — a charm purifies whether it rides a slot or the
/// pack (design decision 3, `backpack`). Returns `None` for any state other
/// than `Corrupted`, and for a `Corrupted` character carrying no
/// [`EffectKind::Purify`] item.
#[must_use]
pub fn purify_equipped<'a>(
    state: &UniquenessState,
    items: impl IntoIterator<Item = &'a Item>,
) -> Option<UniquenessState> {
    let carrying_charm = items
        .into_iter()
        .flat_map(|item| &item.effects)
        .any(|effect| matches!(effect.kind, EffectKind::Purify));
    if carrying_charm { purify(state) } else { None }
}

/// Advances a `Transformed` state by one tick, reverting to `Blank` when
/// the last tick expires. Returns `None` for any other state.
#[must_use]
pub const fn tick_transformed(state: &UniquenessState) -> Option<UniquenessState> {
    match state {
        UniquenessState::Transformed { kind, ticks } if *ticks > 1 => {
            Some(UniquenessState::Transformed {
                kind: *kind,
                ticks: *ticks - 1,
            })
        }
        UniquenessState::Transformed { .. } => Some(UniquenessState::Blank),
        UniquenessState::Blank | UniquenessState::Unique { .. } | UniquenessState::Corrupted => {
            None
        }
    }
}

/// The corruption state machine transition for a character, or `None` when
/// the state should not change.
///
/// A `Blank` character enters [`UniquenessState::Corrupted`] when the
/// signature exceeds `stability + CORRUPTION_MARGIN`; a `Corrupted`
/// character recovers to `Blank` once the signature is back within the
/// margin (hysteresis on the same threshold). No other state can corrupt
/// or recover, which keeps [`UniquenessState::Unique`] permanent.
#[must_use]
pub const fn corruption_transition(
    current: &UniquenessState,
    stats: &CharacterStats,
) -> Option<UniquenessState> {
    match current {
        UniquenessState::Blank if stats.is_corruption_risk() => Some(UniquenessState::Corrupted),
        UniquenessState::Corrupted if !stats.is_corruption_risk() => Some(UniquenessState::Blank),
        UniquenessState::Blank
        | UniquenessState::Corrupted
        | UniquenessState::Unique { .. }
        | UniquenessState::Transformed { .. } => None,
    }
}

/// The uniqueness threshold transition for a character, or `None` when the
/// state should not change.
///
/// Only a `Blank` character can transition. Crossing
/// [`balance::UNIQUENESS_THRESHOLD`] yields the permanent `Unique` state
/// when stability holds per [`balance::containment_holds`], and a temporary
/// [`UniquenessState::Transformed`] otherwise.
#[must_use]
pub fn uniqueness_transition(
    current: &UniquenessState,
    stats: &CharacterStats,
    kind: TransformationKind,
    ability: &str,
) -> Option<UniquenessState> {
    if !matches!(current, UniquenessState::Blank)
        || !balance::crosses_uniqueness_threshold(stats.signature())
    {
        return None;
    }
    Some(if balance::containment_holds(stats.stability) {
        UniquenessState::Unique {
            ability: ability.to_owned(),
        }
    } else {
        UniquenessState::Transformed {
            kind,
            ticks: balance::TRANSFORMED_TICKS,
        }
    })
}

/// Scales a positive essence gain by an item energy modifier expressed in
/// percentage points.
const fn scaled_gain(base: i32, modifier: i32) -> i32 {
    if base <= 0 {
        0
    } else {
        base * (100 + modifier) / 100
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::balance;
    use crate::components::{ItemArchetype, SetId, Slot};
    use crate::items::ItemEffect;

    fn blank_stats(solar: i32, lunar: i32, stability: i32) -> CharacterStats {
        CharacterStats::new(solar, lunar, stability)
    }

    #[test]
    fn signature_is_the_sum_of_both_energies() {
        let stats = blank_stats(30, 20, 40);
        assert_eq!(stats.signature(), 50);
    }

    #[test]
    fn threshold_crossing_below_threshold_does_nothing() {
        let stats = blank_stats(50, 49, 80);
        assert_eq!(stats.signature(), 99);
        assert_eq!(
            uniqueness_transition(
                &UniquenessState::Blank,
                &stats,
                TransformationKind::Solar,
                "A"
            ),
            None
        );
    }

    #[test]
    fn high_stability_crossing_yields_unique() {
        let stats = blank_stats(50, 50, balance::UNIQUE_STABILITY_REQUIREMENT);
        let next = uniqueness_transition(
            &UniquenessState::Blank,
            &stats,
            TransformationKind::Solar,
            "Radiance",
        );
        assert_eq!(
            next,
            Some(UniquenessState::Unique {
                ability: "Radiance".to_owned()
            })
        );
    }

    #[test]
    fn low_stability_crossing_yields_transformed() {
        let stats = blank_stats(50, 50, balance::UNIQUE_STABILITY_REQUIREMENT - 1);
        let next = uniqueness_transition(
            &UniquenessState::Blank,
            &stats,
            TransformationKind::Lunar,
            "Radiance",
        );
        assert_eq!(
            next,
            Some(UniquenessState::Transformed {
                kind: TransformationKind::Lunar,
                ticks: balance::TRANSFORMED_TICKS,
            })
        );
    }

    #[test]
    fn uniqueness_is_permanent() {
        let unique = UniquenessState::Unique {
            ability: "Radiance".to_owned(),
        };
        // No energy or stability change can regress Unique.
        let hot = blank_stats(200, 200, 0);
        assert_eq!(
            uniqueness_transition(&unique, &hot, TransformationKind::Solar, "X"),
            None
        );
        // Corruption cannot take a Unique character out either.
        assert_eq!(corruption_transition(&unique, &hot), None);
        // Purification does not apply to Unique.
        assert_eq!(purify(&unique), None);
    }

    #[test]
    fn transformed_expires_back_to_blank_with_energy_unchanged() {
        let stats = blank_stats(60, 60, 30);
        let original = stats;
        let mut uniqueness = UniquenessState::Transformed {
            kind: TransformationKind::Solar,
            ticks: balance::TRANSFORMED_TICKS,
        };
        // Ticks 3 -> 2 -> 1 -> expired.
        uniqueness = tick_transformed(&uniqueness).unwrap();
        assert_eq!(
            uniqueness,
            UniquenessState::Transformed {
                kind: TransformationKind::Solar,
                ticks: balance::TRANSFORMED_TICKS - 1
            }
        );
        uniqueness = tick_transformed(&uniqueness).unwrap();
        uniqueness = tick_transformed(&uniqueness).unwrap();
        assert_eq!(uniqueness, UniquenessState::Blank);
        // Expiry never touches accumulated energy.
        assert_eq!(stats, original);
        // Ticking a non-transformed state does nothing.
        assert_eq!(tick_transformed(&UniquenessState::Blank), None);
    }

    #[test]
    fn corruption_triggers_past_the_margin() {
        let stats = blank_stats(40, 20, 40); // signature 60, margin at 60+
        assert!(!stats.is_corruption_risk());
        assert_eq!(corruption_transition(&UniquenessState::Blank, &stats), None);

        let risky = blank_stats(41, 20, 40); // signature 61 > 60
        assert!(risky.is_corruption_risk());
        assert_eq!(
            corruption_transition(&UniquenessState::Blank, &risky),
            Some(UniquenessState::Corrupted)
        );
    }

    #[test]
    fn corruption_recovers_when_stability_catches_up() {
        let corrupted = UniquenessState::Corrupted;
        // Still hot: stays corrupted.
        let hot = blank_stats(41, 20, 40);
        assert_eq!(corruption_transition(&corrupted, &hot), None);
        // Stability recovered within the margin: back to Blank.
        let calm = blank_stats(40, 20, 40);
        assert_eq!(
            corruption_transition(&corrupted, &calm),
            Some(UniquenessState::Blank)
        );
        // Transformed characters never corrupt or recover.
        let transformed = UniquenessState::Transformed {
            kind: TransformationKind::Solar,
            ticks: 1,
        };
        assert_eq!(corruption_transition(&transformed, &hot), None);
    }

    #[test]
    fn purification_removes_corruption_without_touching_energy() {
        let corrupted = UniquenessState::Corrupted;
        assert_eq!(purify(&corrupted), Some(UniquenessState::Blank));
        // Purification only applies to the corrupted state.
        assert_eq!(purify(&UniquenessState::Blank), None);
        let transformed = UniquenessState::Transformed {
            kind: TransformationKind::Lunar,
            ticks: 2,
        };
        assert_eq!(purify(&transformed), None);
    }

    /// An item carrying the purification charm effect — a ring, the same
    /// slot as the roster's Era 6 Elixir, and the same single-item set: its
    /// save is its own power, so the fixture stays out of set-bonus math.
    fn charm() -> Item {
        Item {
            archetype: ItemArchetype::Magic,
            condition: 100,
            effects: vec![ItemEffect {
                kind: EffectKind::Purify,
                when: None,
            }],
            energy_modifier: 0,
            set: SetId::Era6Relics,
            slot: Some(Slot::Ring),
            two_handed: false,
        }
    }

    #[test]
    fn an_equipped_charm_purifies_only_the_corrupted_state() {
        let charm = vec![charm()];
        // Corrupted while carrying a charm: cleansed.
        assert_eq!(
            purify_equipped(&UniquenessState::Corrupted, &charm),
            Some(UniquenessState::Blank)
        );
        // Corrupted without one: the corruption persists.
        assert_eq!(purify_equipped(&UniquenessState::Corrupted, &[]), None);
        // A charm never touches the other states, corrupted or not.
        assert_eq!(purify_equipped(&UniquenessState::Blank, &charm), None);
        let unique = UniquenessState::Unique {
            ability: "Radiance".to_owned(),
        };
        assert_eq!(purify_equipped(&unique, &charm), None);
    }

    #[test]
    fn a_carried_charm_purifies_too() {
        // The same charm with no slot: carried in the pack, it folds into
        // the same aggregation point as an equipped charm (design decision
        // 3, `backpack`).
        let carried = Item {
            slot: None,
            ..charm()
        };
        let equipped: Vec<Item> = Vec::new();
        let pack = vec![carried];
        assert_eq!(
            purify_equipped(&UniquenessState::Corrupted, equipped.iter().chain(&pack)),
            Some(UniquenessState::Blank)
        );
    }

    #[test]
    fn item_degradation_is_permanent_and_scales_with_instability() {
        let mut items = vec![
            Item::new(
                20,
                ItemArchetype::Physical,
                SetId::Singularity,
                Some(Slot::Body),
            ),
            Item::new(
                0,
                ItemArchetype::Physical,
                SetId::Singularity,
                Some(Slot::Body),
            ),
        ];
        let calm = blank_stats(10, 0, 50);
        let hot = blank_stats(80, 0, 50); // 30 points unstable

        // Calm characters degrade at the base rate.
        let mut calm_items = items.clone();
        degrade_items(&mut calm_items, calm.degradation_rate());
        assert_eq!(
            calm_items.first().expect("an item").condition,
            100 - balance::CORRUPTION_DEGRADATION_BASE
        );

        // Hot characters degrade faster, and degradation never reverses:
        // degrading again keeps pushing condition down.
        let rate = hot.degradation_rate();
        assert!(rate > balance::CORRUPTION_DEGRADATION_BASE);
        degrade_items(&mut items, rate);
        let after_first = items.first().expect("an item").condition;
        degrade_items(&mut items, rate);
        assert!(items.first().expect("an item").condition < after_first);
        // Condition floors at zero.
        degrade_items(&mut items, i32::MAX / 2);
        assert_eq!(items.first().expect("an item").condition, 0);
    }

    #[test]
    fn rewards_add_essence_scaled_by_items() {
        let reward = Reward {
            solar: 10,
            lunar: 5,
        };
        let mut stats = blank_stats(0, 0, 40);

        // No items: raw essence.
        apply_reward(&mut stats, &reward, &[]);
        assert_eq!(stats, blank_stats(10, 5, 40));

        // +20% item at full condition.
        let items = vec![Item::new(
            20,
            ItemArchetype::Physical,
            SetId::Singularity,
            Some(Slot::Body),
        )];
        apply_reward(&mut stats, &reward, &items);
        assert_eq!(stats, blank_stats(22, 11, 40));

        // Degraded item (condition 50) only contributes half its modifier:
        // effective +10%, so 10 -> 11 and 5 -> 5 (truncated).
        let degraded = vec![Item {
            archetype: ItemArchetype::Physical,
            condition: 50,
            effects: Vec::new(),
            energy_modifier: 20,
            set: SetId::Singularity,
            slot: Some(Slot::Body),
            two_handed: false,
        }];
        let mut fresh = blank_stats(0, 0, 40);
        apply_reward(&mut fresh, &reward, &degraded);
        assert_eq!(fresh, blank_stats(11, 5, 40));
    }

    #[test]
    fn energy_never_decreases() {
        let mut stats = blank_stats(10, 10, 40);
        let negative = Reward {
            solar: -5,
            lunar: 0,
        };
        apply_reward(&mut stats, &negative, &[]);
        assert_eq!(stats, blank_stats(10, 10, 40));
    }
}
