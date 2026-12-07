//! Itemization: the loadout's stability, weight, and pressure identity.
//!
//! Every function here is a pure fold over `&[Item]`, following the same
//! pattern as [`crate::items`] and [`crate::rules`]: the systems read
//! components, call these, and write the result back. All magnitudes come
//! from [`crate::balance`], so tuning stays a single-file edit.
//!
//! An equipped loadout contributes three numbers:
//!
//! - [`net_stability_modifier`] folds into the character's stability for the
//!   corruption and uniqueness checks, making the loadout a direct lever on
//!   corruption risk (physical gear raises it, artifacts lower it, and
//!   explicit [`EffectKind::Stability`] effects shift it either way).
//! - [`total_pressure`] adds to the character's instability the same way
//!   excess energy does.
//! - [`total_weight`] is checked against [`balance::weight_capacity`] by
//!   [`can_equip`], the weight half of the weight/pressure trade-off.
//!
//! [`affinity_bonus`] is the set-bonus hook: an equipped set matching a
//! defined affinity grants a bonus; an unmatched set grants nothing.

use crate::balance;
use crate::components::{Item, ItemArchetype};
use crate::items::EffectKind;
use crate::reward::{self, InnateAbility};

/// The bonus an equipped set matching a defined affinity grants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AffinityBonus {
    /// The affinity's name.
    pub name: &'static str,
    /// Attack potency the affinity grants, in per-mille.
    pub potency_permilles: i32,
}

/// The net stability modifier an equipped loadout contributes.
///
/// Summed across the items' archetype profiles and their explicit
/// [`EffectKind::Stability`] effects, which add alongside the profiles; may
/// be negative when stability reducers outweigh the adders.
#[must_use]
pub fn net_stability_modifier(items: &[Item]) -> i32 {
    let profiles: i32 = items
        .iter()
        .map(|item| balance::archetype_stability(item.archetype))
        .sum();
    let effects: i32 = items
        .iter()
        .flat_map(|item| &item.effects)
        .filter_map(|effect| match effect.kind {
            EffectKind::Stability(amount) => Some(amount),
            _ => None,
        })
        .sum();
    profiles + effects
}

/// The total weight an equipped loadout occupies.
#[must_use]
pub fn total_weight(items: &[Item]) -> i32 {
    items
        .iter()
        .map(|item| balance::archetype_weight(item.archetype))
        .sum()
}

/// The total energy pressure an equipped loadout contributes.
#[must_use]
pub fn total_pressure(items: &[Item]) -> i32 {
    items
        .iter()
        .map(|item| balance::archetype_pressure(item.archetype))
        .sum()
}

/// The stability the corruption and uniqueness checks should use.
///
/// The character's base stability plus the loadout's net modifier, floored
/// at [`balance::MIN_EFFECTIVE_STABILITY`] so stability reducers cannot
/// drive the comparison below zero.
#[must_use]
pub fn effective_stability(base_stability: i32, items: &[Item]) -> i32 {
    (base_stability + net_stability_modifier(items)).max(balance::MIN_EFFECTIVE_STABILITY)
}

/// The stability the corruption and uniqueness checks should use with innate
/// grants folded in.
///
/// [`effective_stability`] plus the total innate stability: an innate ability
/// shifts the corruption line through the same fold the equipped loadout
/// uses, rather than through a new math path of its own.
#[must_use]
pub fn effective_stability_with_innates(
    base_stability: i32,
    items: &[Item],
    innates: &[InnateAbility],
) -> i32 {
    (base_stability + net_stability_modifier(items) + reward::innate_stability(innates))
        .max(balance::MIN_EFFECTIVE_STABILITY)
}

/// Whether `candidate` fits the loadout `items` without exceeding the weight
/// capacity for `base_stability`.
#[must_use]
pub fn can_equip(items: &[Item], candidate: &Item, base_stability: i32) -> bool {
    total_weight(items) + balance::archetype_weight(candidate.archetype)
        <= balance::weight_capacity(base_stability)
}

/// The bonus the equipped set's matching affinity grants, or `None` when no
/// affinity matches.
///
/// Balanced Alignment: one physical and one magic/energy item equipped
/// together — the matter and energy pairing the Solar-Lunar Alignment vision
/// describes. More affinities can join without changing how this resolves.
#[must_use]
pub fn affinity_bonus(items: &[Item]) -> Option<AffinityBonus> {
    let physical = items
        .iter()
        .any(|item| item.archetype == ItemArchetype::Physical);
    let magic = items
        .iter()
        .any(|item| item.archetype == ItemArchetype::Magic);
    (physical && magic).then_some(AffinityBonus {
        name: "Balanced Alignment",
        potency_permilles: balance::BALANCED_ALIGNMENT_PERMILLES,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::ItemEffect;

    fn item(archetype: ItemArchetype) -> Item {
        Item::new(0, archetype)
    }

    /// A magic item carrying one effect, so the effect's own contribution is
    /// isolated from the archetype profile (magic contributes none).
    fn item_with(kind: EffectKind) -> Item {
        Item {
            archetype: ItemArchetype::Magic,
            condition: 100,
            effects: vec![ItemEffect { kind, when: None }],
            energy_modifier: 0,
        }
    }

    #[test]
    fn an_empty_loadout_contributes_nothing() {
        assert_eq!(net_stability_modifier(&[]), 0);
        assert_eq!(total_weight(&[]), 0);
        assert_eq!(total_pressure(&[]), 0);
        assert_eq!(effective_stability(40, &[]), 40);
        assert_eq!(affinity_bonus(&[]), None);
    }

    #[test]
    fn physical_gear_anchors_stability() {
        let items = vec![item(ItemArchetype::Physical)];
        // Physical gear anchors stability and occupies weight...
        assert!(net_stability_modifier(&items) > 0);
        assert!(total_weight(&items) > 0);
        // ...but contributes no energy pressure.
        assert_eq!(total_pressure(&items), 0);
    }

    #[test]
    fn magic_gear_is_light_but_pressurized() {
        let items = vec![item(ItemArchetype::Magic)];
        // Magic gear contributes pressure...
        assert!(total_pressure(&items) > 0);
        // ...is lighter than physical gear, and does not anchor stability.
        assert!(total_weight(&items) < total_weight(&[item(ItemArchetype::Physical)]));
        assert_eq!(net_stability_modifier(&items), 0);
    }

    #[test]
    fn artifacts_swing_stability_and_pressure_hard() {
        let items = vec![item(ItemArchetype::Artifact)];
        // A large negative stability swing...
        assert!(net_stability_modifier(&items) < 0);
        // ...and a pressure swing bigger than either other archetype's.
        assert!(total_pressure(&items) > total_pressure(&[item(ItemArchetype::Magic)]));
        assert!(total_pressure(&items) > total_pressure(&[item(ItemArchetype::Physical)]));
    }

    #[test]
    fn modifiers_stack_across_the_loadout() {
        let items = vec![
            item(ItemArchetype::Physical),
            item(ItemArchetype::Magic),
            item(ItemArchetype::Artifact),
        ];
        assert_eq!(
            net_stability_modifier(&items),
            balance::PHYSICAL_STABILITY + balance::MAGIC_STABILITY + balance::ARTIFACT_STABILITY
        );
        assert_eq!(
            total_weight(&items),
            balance::PHYSICAL_WEIGHT + balance::MAGIC_WEIGHT + balance::ARTIFACT_WEIGHT
        );
        assert_eq!(
            total_pressure(&items),
            balance::PHYSICAL_PRESSURE + balance::MAGIC_PRESSURE + balance::ARTIFACT_PRESSURE
        );
    }

    #[test]
    fn capacity_rises_with_stability() {
        assert_eq!(balance::weight_capacity(0), balance::BASE_WEIGHT_CAPACITY);
        assert!(balance::weight_capacity(50) > balance::weight_capacity(0));
        // Every CAPACITY_PER_STABILITY points of stability grant one more
        // weight of capacity.
        assert_eq!(
            balance::weight_capacity(balance::CAPACITY_PER_STABILITY),
            balance::BASE_WEIGHT_CAPACITY + 1
        );
    }

    #[test]
    fn an_overweight_candidate_is_rejected() {
        // Base stability 0: capacity is the base 10.
        let heavy = vec![
            item(ItemArchetype::Physical),
            item(ItemArchetype::Physical),
            item(ItemArchetype::Physical),
        ]; // 9 weight.
        assert!(can_equip(&heavy, &item(ItemArchetype::Magic), 0)); // 9 + 1 = 10.
        assert!(!can_equip(&heavy, &item(ItemArchetype::Artifact), 0)); // 9 + 2 = 11.
    }

    #[test]
    fn stability_reducers_floor_effective_stability() {
        // 3 base against an artifact's -6 would be -3; the floor holds it.
        assert_eq!(
            effective_stability(3, &[item(ItemArchetype::Artifact)]),
            balance::MIN_EFFECTIVE_STABILITY
        );
        // Positive base stays above the floor and takes the modifier.
        assert_eq!(
            effective_stability(40, &[item(ItemArchetype::Artifact)]),
            40 + balance::ARTIFACT_STABILITY
        );
    }

    #[test]
    fn only_a_matched_set_grants_an_affinity_bonus() {
        // Neither half alone, and artifacts are neither half...
        assert_eq!(affinity_bonus(&[item(ItemArchetype::Physical)]), None);
        assert_eq!(affinity_bonus(&[item(ItemArchetype::Magic)]), None);
        assert_eq!(
            affinity_bonus(&[item(ItemArchetype::Artifact), item(ItemArchetype::Magic)]),
            None
        );
        // ...but physical plus magic together matches Balanced Alignment.
        assert_eq!(
            affinity_bonus(&[item(ItemArchetype::Physical), item(ItemArchetype::Magic)]),
            Some(AffinityBonus {
                name: "Balanced Alignment",
                potency_permilles: balance::BALANCED_ALIGNMENT_PERMILLES,
            })
        );
    }

    #[test]
    fn a_stability_effect_adds_to_the_net_modifier() {
        // A magic item carries no archetype stability, so the whole
        // contribution is the effect's...
        let items = vec![item_with(EffectKind::Stability(10))];
        assert_eq!(net_stability_modifier(&items), 10);
        // ...and effective stability picks it up for the corruption and
        // uniqueness comparisons.
        assert_eq!(effective_stability(70, &items), 80);
    }

    #[test]
    fn stability_effects_stack_with_profiles_and_each_other() {
        let items = vec![
            item(ItemArchetype::Physical), // +5 profile
            item_with(EffectKind::Stability(10)),
            item_with(EffectKind::Stability(5)),
        ];
        // Effects add alongside the archetype profiles.
        assert_eq!(
            net_stability_modifier(&items),
            balance::PHYSICAL_STABILITY + 10 + 5
        );
        // A negative effect drags the modifier down the same way.
        let reducers = vec![item_with(EffectKind::Stability(-5))];
        assert_eq!(net_stability_modifier(&reducers), -5);
        assert_eq!(effective_stability(70, &reducers), 65);
    }

    #[test]
    fn an_innate_stability_grant_shifts_the_corruption_line() {
        // The innate grant joins the same fold the loadout uses: base plus
        // the loadout's net modifier plus the innate's total, floored alike.
        let innate = InnateAbility {
            blurb: "+8 stability",
            name: "Test Anchor",
            potency_permilles: 0,
            stability: 8,
        };
        assert_eq!(effective_stability_with_innates(60, &[], &[innate]), 68);
        // It stacks with gear and with other grants...
        let items = vec![item(ItemArchetype::Physical)]; // +5 profile
        assert_eq!(
            effective_stability_with_innates(60, &items, &[innate, innate]),
            81
        );
        // ...and an empty grant set leaves the plain fold untouched.
        assert_eq!(effective_stability_with_innates(60, &[], &[]), 60);
        // The floor holds with innate reducers too.
        let drain = InnateAbility {
            blurb: "-9 stability",
            name: "Test Drain",
            potency_permilles: 0,
            stability: -9,
        };
        assert_eq!(
            effective_stability_with_innates(3, &[], &[drain]),
            balance::MIN_EFFECTIVE_STABILITY
        );
    }
}
