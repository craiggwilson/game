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
//!   [`equip_rejection`], alongside each slot's [`balance::slot_capacity`]
//!   cap; [`can_equip`] wraps that fold.
//!
//! [`affinity_bonus`] is the pairing bonus: an elemental pairing (physical +
//! magic) grants a potency bonus. The catalog's set bonuses fold in alongside
//! it — stability shapes join [`net_stability_modifier`], the rest fold at
//! their own aggregation points (see [`crate::catalog`]).
//!
//! The backpack folds in alongside the loadout: [`effective_stability`] and
//! [`effective_stability_with_innates`] take the pack's stability aura
//! ([`pack_stability`]) as well, [`can_pack`] guards the count capacity, and
//! [`EquipRejection::NoSlot`] keeps slotless items out of the equip fold.
//! Weight, pressure, and affinity stay equipped-only: carried items
//! contribute no loadout identity (design decision 3, `backpack`).

use crate::balance;
use crate::catalog;
use crate::components::{Item, ItemArchetype, Slot};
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

/// Why an item cannot be equipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquipRejection {
    /// The candidate carries no slot: slotless items are carried in the
    /// backpack, not equipped (design decision 7, `backpack`).
    NoSlot,
    /// The candidate's slot already holds its maximum.
    SlotFull(Slot),
    /// Equipping the candidate would push the loadout past its weight
    /// capacity.
    Overweight,
}

/// The net stability modifier an equipped loadout contributes.
///
/// Summed across the items' archetype profiles, their explicit
/// [`EffectKind::Stability`] effects, and the completed sets' stability
/// bonuses ([`crate::catalog::set_stability_bonus`]), which add alongside
/// the profiles; may be negative when stability reducers outweigh the adders.
#[must_use]
pub fn net_stability_modifier(items: &[Item]) -> i32 {
    let profiles: i32 = items
        .iter()
        .map(|item| balance::archetype_stability(item.archetype))
        .sum();
    profiles + stability_effects(items) + catalog::set_stability_bonus(items)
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
/// The character's base stability, plus the equipped loadout's net modifier
/// and the pack's stability aura ([`pack_stability`]), floored at
/// [`balance::MIN_EFFECTIVE_STABILITY`] so stability reducers cannot drive
/// the comparison below zero.
#[must_use]
pub fn effective_stability(base_stability: i32, equipped: &[Item], pack: &[Item]) -> i32 {
    (base_stability + net_stability_modifier(equipped) + pack_stability(pack))
        .max(balance::MIN_EFFECTIVE_STABILITY)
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
    equipped: &[Item],
    pack: &[Item],
    innates: &[InnateAbility],
) -> i32 {
    (base_stability
        + net_stability_modifier(equipped)
        + pack_stability(pack)
        + reward::innate_stability(innates))
    .max(balance::MIN_EFFECTIVE_STABILITY)
}

/// The reason `candidate` cannot join the loadout `items`, or `None` when it
/// fits — the single source of truth for equip eligibility.
///
/// Three constraints, checked in order: the candidate must carry a slot
/// (a slotless candidate is [`EquipRejection::NoSlot`], not a fall-through),
/// its slot must still hold a free position at its [`balance::slot_capacity`]
/// — occupancy counts positions via [`slot_positions`], so a two-handed
/// candidate needs both hand positions free — and the total weight must stay
/// within [`balance::weight_capacity`] for `base_stability`.
#[must_use]
pub fn equip_rejection(
    items: &[Item],
    candidate: &Item,
    base_stability: i32,
) -> Option<EquipRejection> {
    let Some(slot) = candidate.slot else {
        return Some(EquipRejection::NoSlot);
    };
    let taken = slot_positions(items, slot);
    let needed: usize = if candidate.two_handed { 2 } else { 1 };
    if taken + needed > balance::slot_capacity(slot) {
        return Some(EquipRejection::SlotFull(slot));
    }
    let carried = total_weight(items) + balance::archetype_weight(candidate.archetype);
    (carried > balance::weight_capacity(base_stability)).then_some(EquipRejection::Overweight)
}

/// Whether `candidate` fits the loadout `items`: its slot has a free
/// position and the total weight stays within the capacity for
/// `base_stability`. Wraps [`equip_rejection`], which reports which
/// constraint failed.
#[must_use]
pub fn can_equip(items: &[Item], candidate: &Item, base_stability: i32) -> bool {
    equip_rejection(items, candidate, base_stability).is_none()
}

/// The number of slot positions `slot` occupies in the loadout: a
/// two-handed item counts as two.
///
/// Occupancy derives from the equipped items — nothing unequips today, so
/// the count cannot drift — and frontends show it in slot-full messages
/// like "hand slots full (2/2)". Carried items (no slot) occupy nothing.
#[must_use]
pub fn slot_positions(items: &[Item], slot: Slot) -> usize {
    items
        .iter()
        .filter(|item| item.slot == Some(slot))
        .map(|item| if item.two_handed { 2 } else { 1 })
        .sum()
}

/// Whether `pack` has room for another item: the pack carries by count,
/// capped at [`balance::pack_capacity`]. Weight does not apply.
#[must_use]
pub const fn can_pack(pack: &[Item]) -> bool {
    pack.len() < balance::pack_capacity()
}

/// The stability aura a carried item pack contributes.
///
/// Only the items' explicit [`EffectKind::Stability`] effects fold — the
/// archetype profiles do not (design decision 3, `backpack`: carried items
/// contribute no loadout identity), so a carried physical item anchors no
/// stability while a carried charm's effect counts at full strength.
#[must_use]
pub fn pack_stability(pack: &[Item]) -> i32 {
    stability_effects(pack)
}

/// The total of the items' explicit [`EffectKind::Stability`] effects,
/// without any archetype profiles.
fn stability_effects(items: &[Item]) -> i32 {
    items
        .iter()
        .flat_map(|item| &item.effects)
        .filter_map(|effect| match effect.kind {
            EffectKind::Stability(amount) => Some(amount),
            _ => None,
        })
        .sum()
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
    use crate::components::SetId;
    use crate::items::ItemEffect;

    fn item(archetype: ItemArchetype) -> Item {
        // Singularity never completes (threshold 0), so the fixtures stay
        // out of set-bonus math.
        Item::new(0, archetype, SetId::Singularity, Some(Slot::Body))
    }

    /// An item in a specific slot, for the tests that steer occupancy.
    fn item_in(archetype: ItemArchetype, slot: Slot) -> Item {
        Item::new(0, archetype, SetId::Singularity, Some(slot))
    }

    /// A two-handed hand item, for the two-handed tests.
    fn two_handed(archetype: ItemArchetype) -> Item {
        Item::new(0, archetype, SetId::Singularity, Some(Slot::Hand)).with_two_handed()
    }

    /// A magic item carrying one effect, so the effect's own contribution is
    /// isolated from the archetype profile (magic contributes none).
    fn item_with(kind: EffectKind) -> Item {
        Item {
            archetype: ItemArchetype::Magic,
            condition: 100,
            effects: vec![ItemEffect { kind, when: None }],
            energy_modifier: 0,
            set: SetId::Singularity,
            slot: Some(Slot::Body),
            two_handed: false,
        }
    }

    /// A Deep Sea Connection member with no effects of its own, for the
    /// set-bonus test: magic contributes no profile, so a completed pair's
    /// whole stability contribution is the set's bonus.
    fn deep_sea_member() -> Item {
        Item::new(0, ItemArchetype::Magic, SetId::DeepSea, Some(Slot::Ring))
    }

    #[test]
    fn an_empty_loadout_contributes_nothing() {
        assert_eq!(net_stability_modifier(&[]), 0);
        assert_eq!(total_weight(&[]), 0);
        assert_eq!(total_pressure(&[]), 0);
        assert_eq!(effective_stability(40, &[], &[]), 40);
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
        // Base stability 0: capacity is the base 10. Each item holds its own
        // slot, so the rejection is weight alone.
        let heavy = vec![
            item_in(ItemArchetype::Physical, Slot::Body),
            item_in(ItemArchetype::Physical, Slot::Hand),
            item_in(ItemArchetype::Physical, Slot::Necklace),
        ]; // 9 weight.
        assert!(can_equip(
            &heavy,
            &item_in(ItemArchetype::Magic, Slot::Helmet),
            0
        )); // 9 + 1 = 10.
        assert!(!can_equip(
            &heavy,
            &item_in(ItemArchetype::Artifact, Slot::Boots),
            0
        )); // 9 + 2 = 11.
    }

    #[test]
    fn a_full_slot_rejects_with_weight_room() {
        // Weight 2 of 10 against the candidate: the slot alone rejects.
        let equipped = vec![item_in(ItemArchetype::Magic, Slot::Body)];
        let candidate = item_in(ItemArchetype::Magic, Slot::Body);
        assert_eq!(
            equip_rejection(&equipped, &candidate, 0),
            Some(EquipRejection::SlotFull(Slot::Body))
        );
        assert!(!can_equip(&equipped, &candidate, 0));
        // A different slot is unaffected by the full one.
        assert!(can_equip(
            &equipped,
            &item_in(ItemArchetype::Magic, Slot::Helmet),
            0
        ));
    }

    #[test]
    fn hand_slots_hold_two_items_and_reject_the_third() {
        let candidate = item_in(ItemArchetype::Magic, Slot::Hand);
        // One hand item equipped: the second fits (interchangeable — any two
        // hand items share the two positions).
        let one = vec![item_in(ItemArchetype::Physical, Slot::Hand)];
        assert_eq!(equip_rejection(&one, &candidate, 0), None);
        // Two equipped: the third is rejected with weight room (2 + 1 of 10).
        let two = vec![
            item_in(ItemArchetype::Physical, Slot::Hand),
            item_in(ItemArchetype::Magic, Slot::Hand),
        ];
        assert_eq!(
            equip_rejection(&two, &candidate, 0),
            Some(EquipRejection::SlotFull(Slot::Hand))
        );
        assert!(!can_equip(&two, &candidate, 0));
    }

    #[test]
    fn ring_slots_hold_two_items_and_reject_the_third() {
        let candidate = item_in(ItemArchetype::Magic, Slot::Ring);
        let one = vec![item_in(ItemArchetype::Magic, Slot::Ring)];
        assert_eq!(equip_rejection(&one, &candidate, 0), None);
        let two = vec![
            item_in(ItemArchetype::Magic, Slot::Ring),
            item_in(ItemArchetype::Magic, Slot::Ring),
        ];
        assert_eq!(
            equip_rejection(&two, &candidate, 0),
            Some(EquipRejection::SlotFull(Slot::Ring))
        );
        assert!(!can_equip(&two, &candidate, 0));
    }

    #[test]
    fn a_two_handed_item_blocks_the_other_hand() {
        // The two-handed item occupies both hand positions, so a one-handed
        // candidate finds nothing free — with weight room (3 + 1 of 10).
        let equipped = vec![two_handed(ItemArchetype::Physical)];
        let candidate = item_in(ItemArchetype::Magic, Slot::Hand);
        assert_eq!(
            equip_rejection(&equipped, &candidate, 0),
            Some(EquipRejection::SlotFull(Slot::Hand))
        );
        assert!(!can_equip(&equipped, &candidate, 0));
        // Other slot types are unaffected by the full hands.
        assert!(can_equip(
            &equipped,
            &item_in(ItemArchetype::Magic, Slot::Ring),
            0
        ));
    }

    #[test]
    fn a_two_handed_item_is_rejected_against_a_filled_hand() {
        // One hand position taken: the two-handed candidate needs both free.
        let equipped = vec![item_in(ItemArchetype::Magic, Slot::Hand)];
        let candidate = two_handed(ItemArchetype::Physical);
        assert_eq!(
            equip_rejection(&equipped, &candidate, 0),
            Some(EquipRejection::SlotFull(Slot::Hand))
        );
        assert!(!can_equip(&equipped, &candidate, 0));
    }

    #[test]
    fn two_handed_and_dual_wield_are_alternatives() {
        let sword = two_handed(ItemArchetype::Physical);
        let first = item_in(ItemArchetype::Physical, Slot::Hand);
        let second = item_in(ItemArchetype::Magic, Slot::Hand);
        let three = item_in(ItemArchetype::Magic, Slot::Hand);
        // Both hand positions free: either one two-handed item...
        assert_eq!(equip_rejection(&[], &sword, 0), None);
        // ...or two one-handed items, and no third.
        assert_eq!(equip_rejection(&[], &first, 0), None);
        assert_eq!(
            equip_rejection(&[item_in(ItemArchetype::Physical, Slot::Hand)], &second, 0),
            None
        );
        assert_eq!(
            equip_rejection(
                &[
                    item_in(ItemArchetype::Physical, Slot::Hand),
                    item_in(ItemArchetype::Magic, Slot::Hand),
                ],
                &three,
                0
            ),
            Some(EquipRejection::SlotFull(Slot::Hand))
        );
        // ...but not a mix: a two-handed item leaves the other hand no room
        // for a one-handed one.
        assert_eq!(
            equip_rejection(&[two_handed(ItemArchetype::Physical)], &first, 0),
            Some(EquipRejection::SlotFull(Slot::Hand))
        );
    }

    #[test]
    fn slot_limits_are_independent_per_slot_type() {
        // Hands and rings both full (4 weight of 10)...
        let equipped = vec![
            item_in(ItemArchetype::Magic, Slot::Hand),
            item_in(ItemArchetype::Magic, Slot::Hand),
            item_in(ItemArchetype::Magic, Slot::Ring),
            item_in(ItemArchetype::Magic, Slot::Ring),
        ];
        assert_eq!(
            equip_rejection(&equipped, &item_in(ItemArchetype::Magic, Slot::Hand), 0),
            Some(EquipRejection::SlotFull(Slot::Hand))
        );
        assert_eq!(
            equip_rejection(&equipped, &item_in(ItemArchetype::Magic, Slot::Ring), 0),
            Some(EquipRejection::SlotFull(Slot::Ring))
        );
        // ...but other slot types remain equippable.
        assert_eq!(
            equip_rejection(&equipped, &item_in(ItemArchetype::Magic, Slot::Necklace), 0),
            None
        );
        assert_eq!(
            equip_rejection(&equipped, &item_in(ItemArchetype::Physical, Slot::Body), 0),
            None
        );
    }

    #[test]
    fn can_equip_agrees_with_equip_rejection() {
        let loads = [
            vec![],
            vec![item(ItemArchetype::Physical)],
            vec![two_handed(ItemArchetype::Physical)],
            vec![
                item_in(ItemArchetype::Magic, Slot::Hand),
                item_in(ItemArchetype::Magic, Slot::Hand),
            ],
            vec![
                item_in(ItemArchetype::Physical, Slot::Ring),
                item_in(ItemArchetype::Physical, Slot::Ring),
            ],
        ];
        let candidates = [
            item_in(ItemArchetype::Physical, Slot::Body),
            item_in(ItemArchetype::Magic, Slot::Hand),
            two_handed(ItemArchetype::Artifact),
            item_in(ItemArchetype::Magic, Slot::Ring),
            item_in(ItemArchetype::Artifact, Slot::Necklace),
            item_in(ItemArchetype::Magic, Slot::Helmet),
        ];
        for load in &loads {
            for candidate in &candidates {
                for stability in [0, 60] {
                    assert_eq!(
                        can_equip(load, candidate, stability),
                        equip_rejection(load, candidate, stability).is_none(),
                    );
                }
            }
        }
    }

    #[test]
    fn stability_reducers_floor_effective_stability() {
        // 3 base against an artifact's -6 would be -3; the floor holds it.
        assert_eq!(
            effective_stability(3, &[item(ItemArchetype::Artifact)], &[]),
            balance::MIN_EFFECTIVE_STABILITY
        );
        // Positive base stays above the floor and takes the modifier.
        assert_eq!(
            effective_stability(40, &[item(ItemArchetype::Artifact)], &[]),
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

    /// A slotless item: carried in the backpack, equipable nowhere.
    fn carried(kind: EffectKind) -> Item {
        Item {
            slot: None,
            ..item_with(kind)
        }
    }

    #[test]
    fn a_slotless_candidate_is_rejected_as_no_slot() {
        // The fold stays total: a slotless candidate is rejected as
        // not-equipable rather than falling through the slot logic
        // (design decision 7, `backpack`).
        let charm = carried(EffectKind::Stability(6));
        assert_eq!(
            equip_rejection(&[], &charm, 0),
            Some(EquipRejection::NoSlot)
        );
        // ...so a slotless item never equips, even against an empty loadout.
        assert!(!can_equip(&[], &charm, 0));
    }

    #[test]
    fn the_pack_accepts_items_up_to_its_capacity() {
        // The pack carries by count: every item is one position, weight
        // does not apply (design decision 1, `backpack`).
        let capacity = balance::pack_capacity();
        assert_eq!(capacity, 4);
        let roomy: Vec<Item> = (0..capacity - 1)
            .map(|_| Item::new(0, ItemArchetype::Magic, SetId::Singularity, None))
            .collect();
        let full: Vec<Item> = (0..capacity)
            .map(|_| Item::new(0, ItemArchetype::Magic, SetId::Singularity, None))
            .collect();
        assert!(can_pack(&roomy));
        assert!(!can_pack(&full));
        // An empty pack has room.
        assert!(can_pack(&[]));
    }

    #[test]
    fn a_carried_stability_item_shifts_effective_stability() {
        // The charm folds through the same corruption line: base plus the
        // pack's aura, with the floor holding.
        let pack = vec![carried(EffectKind::Stability(6))];
        assert_eq!(pack_stability(&pack), 6);
        assert_eq!(effective_stability(70, &[], &pack), 76);
        // The pack aura joins the innate fold the same way.
        assert_eq!(effective_stability_with_innates(70, &[], &pack, &[]), 76);
        // Carried items contribute no archetype profile: a carried physical
        // item anchors no stability while packed.
        let physical = Item::new(0, ItemArchetype::Physical, SetId::Singularity, None);
        assert_eq!(pack_stability(&[physical]), 0);
    }

    #[test]
    fn a_stability_effect_adds_to_the_net_modifier() {
        // A magic item carries no archetype stability, so the whole
        // contribution is the effect's...
        let items = vec![item_with(EffectKind::Stability(10))];
        assert_eq!(net_stability_modifier(&items), 10);
        // ...and effective stability picks it up for the corruption and
        // uniqueness comparisons.
        assert_eq!(effective_stability(70, &items, &[]), 80);
    }

    #[test]
    fn a_completed_stability_set_shifts_the_corruption_line() {
        // Two Deep Sea members complete the set: its bonus joins the net
        // modifier alongside the profiles and effects. Magic members
        // contribute no profile, so the whole lift is the set's...
        let items = vec![deep_sea_member(), deep_sea_member()];
        assert_eq!(net_stability_modifier(&items), balance::DEEP_SEA_STABILITY);
        // ...and effective stability picks it up for the corruption and
        // uniqueness comparisons.
        assert_eq!(
            effective_stability(60, &items, &[]),
            60 + balance::DEEP_SEA_STABILITY
        );
        // One member completes nothing.
        let single = vec![deep_sea_member()];
        assert_eq!(net_stability_modifier(&single), 0);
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
        assert_eq!(effective_stability(70, &reducers, &[]), 65);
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
        assert_eq!(
            effective_stability_with_innates(60, &[], &[], &[innate]),
            68
        );
        // It stacks with gear and with other grants...
        let items = vec![item(ItemArchetype::Physical)]; // +5 profile
        assert_eq!(
            effective_stability_with_innates(60, &items, &[], &[innate, innate]),
            81
        );
        // ...and an empty grant set leaves the plain fold untouched.
        assert_eq!(effective_stability_with_innates(60, &[], &[], &[]), 60);
        // The floor holds with innate reducers too.
        let drain = InnateAbility {
            blurb: "-9 stability",
            name: "Test Drain",
            potency_permilles: 0,
            stability: -9,
        };
        assert_eq!(
            effective_stability_with_innates(3, &[], &[], &[drain]),
            balance::MIN_EFFECTIVE_STABILITY
        );
    }
}
