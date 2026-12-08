//! The item catalog: the named sets and the set-bonus fold.
//!
//! Every item belongs to exactly one [`SetId`], and equipping enough members
//! of a set completes it: the equipped count reaching the set's
//! [`SetDefinition`] threshold grants the bonus the definition carries. The
//! bonus shapes join the existing aggregation points rather than opening new
//! math paths (design decision 3, `item-sets`):
//!
//! - [`SetBonus::Potency`] rides the combat potency point alongside the
//!   affinity and innate grants ([`set_potency_bonus`], folded in
//!   [`crate::battle`]).
//! - [`SetBonus::Stability`] joins [`crate::itemization::net_stability_modifier`]
//!   ([`set_stability_bonus`]).
//! - [`SetBonus::Resistance`] folds into the resistance profile
//!   ([`apply_set_resistance`], folded in [`crate::battle::Battle::new`]).
//!
//! Completion counts equipped items only — carried members never complete a
//! set (design decision 6) — and single-item sets carry no bonus: their
//! member's own effects are the set's power (design decision 5). The demo
//! catalog's definitions live in [`definition`]; the content phases grow it
//! on this schema.

use std::fmt;

use crate::balance;
use crate::battle::{DamageType, Resistances};
use crate::components::{Item, SetId};
use crate::items;

/// Every set in the catalog, in a stable order. The fold iterates this
/// list; [`definition`] is the compile-time anchor — a new [`SetId`] variant
/// without a definition here cannot compile.
const ALL_SETS: [SetId; 18] = [
    SetId::Blightbound,
    SetId::CinderfallPact,
    SetId::DeepSea,
    SetId::EmberguardAegis,
    SetId::Era1Keystone,
    SetId::Era4Fang,
    SetId::Era6Relics,
    SetId::Era6Remedy,
    SetId::Era7Sunfire,
    SetId::Era8Tideheart,
    SetId::Era9Moonglass,
    SetId::MassiveRift,
    SetId::MoonveilWards,
    SetId::Petrificant,
    SetId::Riftheart,
    SetId::Singularity,
    SetId::StillwaterVigil,
    SetId::VenomsoakRegalia,
];

/// What a completed set grants.
///
/// Three shapes for v1 (design decision 3): offense, sustain, defense. Each
/// folds through an existing aggregation point; more variants join with
/// content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetBonus {
    /// Attack potency, in per-mille, folded at the combat potency point
    /// alongside the affinity and innate grants.
    Potency(i32),
    /// Stability points, folded into the loadout's net stability modifier.
    Stability(i32),
    /// Flat resistance of one damage type, folded into the resistance
    /// profile.
    Resistance {
        /// Flat points removed from an incoming hit of this type.
        amount: i32,
        /// The damage type the set resists.
        damage_type: DamageType,
    },
}

impl fmt::Display for SetBonus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Potency(permilles) => write!(f, "+{permilles}‰ potency"),
            Self::Stability(amount) => write!(f, "+{amount} stability"),
            Self::Resistance {
                amount,
                damage_type,
            } => {
                let name = format!("{damage_type:?}").to_lowercase();
                write!(f, "+{amount} {name} resistance")
            }
        }
    }
}

/// The definition of one named set: what it is called, how many equipped
/// members complete it, and what completing it grants.
#[derive(Debug, Clone, Copy)]
pub struct SetDefinition {
    /// The set's display name.
    pub name: &'static str,
    /// Equipped items needed to complete the set. `0` marks a single-item
    /// set, which carries no bonus.
    pub threshold: usize,
    /// What completing the set grants. `None` for a single-item set: the
    /// member item's own effects are its power (design decision 5).
    pub bonus: Option<SetBonus>,
}

/// The catalog's set definitions: nine themed sets at threshold 2, and the
/// single-item sets that carry no bonus — the three powerhouses plus the
/// six era relics (`meta-progression`).
#[must_use]
pub const fn definition(set: SetId) -> SetDefinition {
    match set {
        SetId::MassiveRift => completed_at_two(
            "Massive Rift",
            SetBonus::Potency(balance::MASSIVE_RIFT_POTENCY_PERMILLES),
        ),
        SetId::DeepSea => completed_at_two(
            "Deep Sea Connection",
            SetBonus::Stability(balance::DEEP_SEA_STABILITY),
        ),
        SetId::Petrificant => completed_at_two(
            "Petrificant Guard",
            SetBonus::Resistance {
                amount: balance::PETRIFICANT_RESISTANCE,
                damage_type: DamageType::Physical,
            },
        ),
        SetId::Blightbound => completed_at_two(
            "Blightbound",
            SetBonus::Potency(balance::BLIGHTBOUND_POTENCY_PERMILLES),
        ),
        SetId::CinderfallPact => completed_at_two(
            "Cinderfall Pact",
            SetBonus::Potency(balance::CINDERFALL_POTENCY_PERMILLES),
        ),
        SetId::MoonveilWards => completed_at_two(
            "Moonveil Wards",
            SetBonus::Resistance {
                amount: balance::MOONVEIL_RESISTANCE,
                damage_type: DamageType::Lunar,
            },
        ),
        SetId::StillwaterVigil => completed_at_two(
            "Stillwater Vigil",
            SetBonus::Stability(balance::STILLWATER_STABILITY),
        ),
        SetId::VenomsoakRegalia => completed_at_two(
            "Venomsoak Regalia",
            SetBonus::Potency(balance::VENOMSOAK_POTENCY_PERMILLES),
        ),
        SetId::EmberguardAegis => completed_at_two(
            "Emberguard Aegis",
            SetBonus::Resistance {
                amount: balance::EMBERGUARD_RESISTANCE,
                damage_type: DamageType::Solar,
            },
        ),
        // Single-item sets: the item's own power is the set, so nothing
        // fires — not even with two members equipped. The six era relics
        // (`meta-progression`) follow the Singularity/Riftheart pattern:
        // each relic's effects are its set.
        SetId::Singularity => single_item("Singularity"),
        SetId::Era6Relics => single_item("Era 6 Relics"),
        SetId::Riftheart => single_item("Riftheart"),
        SetId::Era1Keystone => single_item("Era 1 Keystone"),
        SetId::Era4Fang => single_item("Era 4 Fang"),
        SetId::Era6Remedy => single_item("Era 6 Remedy"),
        SetId::Era7Sunfire => single_item("Era 7 Sunfire"),
        SetId::Era8Tideheart => single_item("Era 8 Tideheart"),
        SetId::Era9Moonglass => single_item("Era 9 Moonglass"),
    }
}

/// A threshold-2 set definition: the nine multi-item sets share the shape —
/// two equipped members complete the set and grant the bonus.
const fn completed_at_two(name: &'static str, bonus: SetBonus) -> SetDefinition {
    SetDefinition {
        name,
        threshold: 2,
        bonus: Some(bonus),
    }
}

/// A single-item set definition: threshold 0 and no bonus — the member
/// item's own effects are the set's power (design decision 5).
const fn single_item(name: &'static str) -> SetDefinition {
    SetDefinition {
        name,
        threshold: 0,
        bonus: None,
    }
}

/// An active set bonus: a completed set and what its completion grants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveSetBonus {
    /// The completed set.
    pub set: SetId,
    /// The set's display name.
    pub name: &'static str,
    /// What the completion grants.
    pub bonus: SetBonus,
}

/// The set bonuses the equipped items complete.
///
/// Completion counts the equipped items only: a carried member (no slot)
/// never completes its set (design decision 6), and a single-item set
/// carries no bonus, so it never fires. One threshold per set in v1 (design
/// decision 4): the set either completes or it does not.
#[must_use]
pub fn set_bonuses(items: &[Item]) -> Vec<ActiveSetBonus> {
    let mut active = Vec::new();
    for set in ALL_SETS {
        let definition = definition(set);
        // Single-item sets carry no bonus, so there is nothing to fire.
        let Some(bonus) = definition.bonus else {
            continue;
        };
        let equipped = items
            .iter()
            .filter(|item| item.set == set && item.slot.is_some())
            .count();
        if equipped >= definition.threshold {
            active.push(ActiveSetBonus {
                set,
                name: definition.name,
                bonus,
            });
        }
    }
    active
}

/// The per-mille potency the completed sets grant, for the combat potency
/// point ([`crate::battle`]'s strike fold) to add alongside the affinity and
/// innate grants.
#[must_use]
pub fn set_potency_bonus(items: &[Item]) -> i32 {
    set_bonuses(items)
        .iter()
        .filter_map(|active| match active.bonus {
            SetBonus::Potency(permilles) => Some(permilles),
            _ => None,
        })
        .sum()
}

/// The stability points the completed sets grant, folded into
/// [`crate::itemization::net_stability_modifier`] alongside the archetype
/// profiles and the items' explicit stability effects.
#[must_use]
pub fn set_stability_bonus(items: &[Item]) -> i32 {
    set_bonuses(items)
        .iter()
        .filter_map(|active| match active.bonus {
            SetBonus::Stability(amount) => Some(amount),
            _ => None,
        })
        .sum()
}

/// Adds the completed sets' resistance bonuses to a resistance profile.
///
/// Follows the item resistance rule ([`items::add_resistance`]): a type that
/// is already immune stays immune — the bonus on top changes nothing.
pub fn apply_set_resistance(items: &[Item], resistances: &mut Resistances) {
    for active in set_bonuses(items) {
        let SetBonus::Resistance {
            amount,
            damage_type,
        } = active.bonus
        else {
            continue;
        };
        items::add_resistance(resistances, damage_type, amount);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::DamageResponse;
    use crate::components::{ItemArchetype, Slot};

    /// A member with no effects of its own, so a test varies membership and
    /// nothing else.
    fn member(set: SetId, slot: Option<Slot>) -> Item {
        Item::new(0, ItemArchetype::Physical, set, slot)
    }

    #[test]
    fn a_set_completes_at_its_threshold() {
        // One Massive Rift member is below the threshold of 2...
        assert_eq!(
            set_bonuses(&[member(SetId::MassiveRift, Some(Slot::Hand))]),
            Vec::new()
        );
        // ...two complete it, and the bonus is the set's own.
        let bonuses = set_bonuses(&[
            member(SetId::MassiveRift, Some(Slot::Hand)),
            member(SetId::MassiveRift, Some(Slot::Body)),
        ]);
        assert_eq!(bonuses.len(), 1);
        let active = bonuses.first().expect("one active bonus");
        assert_eq!(active.set, SetId::MassiveRift);
        assert_eq!(active.name, "Massive Rift");
        assert_eq!(
            active.bonus,
            SetBonus::Potency(balance::MASSIVE_RIFT_POTENCY_PERMILLES)
        );
    }

    #[test]
    fn multiple_completed_sets_each_fire() {
        let bonuses = set_bonuses(&[
            member(SetId::MassiveRift, Some(Slot::Hand)),
            member(SetId::MassiveRift, Some(Slot::Body)),
            member(SetId::DeepSea, Some(Slot::Ring)),
            member(SetId::DeepSea, Some(Slot::Necklace)),
        ]);
        assert_eq!(bonuses.len(), 2);
        assert_eq!(
            bonuses.iter().map(|active| active.set).collect::<Vec<_>>(),
            vec![SetId::DeepSea, SetId::MassiveRift]
        );
    }

    #[test]
    fn single_item_sets_never_fire() {
        // Singularity carries no bonus: even two members complete nothing —
        // the item's own power is the set (design decision 5).
        assert_eq!(
            set_bonuses(&[
                member(SetId::Singularity, Some(Slot::Hand)),
                member(SetId::Singularity, Some(Slot::Body)),
            ]),
            Vec::new()
        );
        // The other single-item set behaves the same.
        assert_eq!(
            set_bonuses(&[member(SetId::Era6Relics, Some(Slot::Ring))]),
            Vec::new()
        );
    }

    #[test]
    fn carried_members_never_complete_a_set() {
        // Design decision 6: a slotless member contributes no completion, so
        // one equipped and one carried completes nothing.
        assert_eq!(
            set_bonuses(&[
                member(SetId::MassiveRift, Some(Slot::Hand)),
                member(SetId::MassiveRift, None),
            ]),
            Vec::new()
        );
        // Two carried members complete nothing either.
        assert_eq!(
            set_bonuses(&[member(SetId::DeepSea, None), member(SetId::DeepSea, None)]),
            Vec::new()
        );
    }

    #[test]
    fn each_bonus_shape_folds_its_own_way() {
        // Potency sums for the combat potency point, and only potency...
        let rift = [
            member(SetId::MassiveRift, Some(Slot::Hand)),
            member(SetId::MassiveRift, Some(Slot::Body)),
        ];
        assert_eq!(
            set_potency_bonus(&rift),
            balance::MASSIVE_RIFT_POTENCY_PERMILLES
        );
        assert_eq!(set_stability_bonus(&rift), 0);
        // ...stability sums for the net stability modifier...
        let deep_sea = [
            member(SetId::DeepSea, Some(Slot::Ring)),
            member(SetId::DeepSea, Some(Slot::Ring)),
        ];
        assert_eq!(set_stability_bonus(&deep_sea), balance::DEEP_SEA_STABILITY);
        assert_eq!(set_potency_bonus(&deep_sea), 0);
        // ...and resistance lands on the profile.
        let petrificant = [
            member(SetId::Petrificant, Some(Slot::Body)),
            member(SetId::Petrificant, Some(Slot::Ring)),
        ];
        let mut resistances = Resistances::neutral();
        apply_set_resistance(&petrificant, &mut resistances);
        assert_eq!(
            resistances.response(DamageType::Physical),
            DamageResponse::Resistant(balance::PETRIFICANT_RESISTANCE)
        );
        // An incomplete set folds nothing at all.
        assert_eq!(set_potency_bonus(&[]), 0);
        assert_eq!(set_stability_bonus(&[]), 0);
    }

    #[test]
    fn every_set_has_a_definition() {
        // The fold's list covers the whole catalog: eighteen sets, each
        // resolving to a definition. (A new SetId variant without a
        // definition arm in `definition` cannot compile.)
        assert_eq!(ALL_SETS.len(), 18);
        for set in ALL_SETS {
            let definition = definition(set);
            assert_ne!(definition.name, "");
        }
    }

    #[test]
    fn the_potency_sets_complete_at_their_threshold() {
        // One member is below the threshold of 2...
        assert_eq!(
            set_potency_bonus(&[member(SetId::CinderfallPact, Some(Slot::Hand))]),
            0
        );
        // ...two complete Cinderfall Pact, granting its own potency.
        let cinderfall = [
            member(SetId::CinderfallPact, Some(Slot::Hand)),
            member(SetId::CinderfallPact, Some(Slot::Ring)),
        ];
        assert_eq!(
            set_potency_bonus(&cinderfall),
            balance::CINDERFALL_POTENCY_PERMILLES
        );
        // Venomsoak Regalia completes the same way, with its own bonus.
        let venomsoak = [
            member(SetId::VenomsoakRegalia, Some(Slot::Hand)),
            member(SetId::VenomsoakRegalia, Some(Slot::Ring)),
        ];
        assert_eq!(
            set_potency_bonus(&venomsoak),
            balance::VENOMSOAK_POTENCY_PERMILLES
        );
    }

    #[test]
    fn the_resistance_sets_fold_their_damage_type() {
        // Moonveil Wards folds lunar resistance onto the profile...
        let moonveil = [
            member(SetId::MoonveilWards, Some(Slot::Body)),
            member(SetId::MoonveilWards, Some(Slot::Helmet)),
        ];
        let mut resistances = Resistances::neutral();
        apply_set_resistance(&moonveil, &mut resistances);
        assert_eq!(
            resistances.response(DamageType::Lunar),
            DamageResponse::Resistant(balance::MOONVEIL_RESISTANCE)
        );
        // ...and Emberguard Aegis solar, on the same path.
        let emberguard = [
            member(SetId::EmberguardAegis, Some(Slot::Body)),
            member(SetId::EmberguardAegis, Some(Slot::Ring)),
        ];
        let mut resistances = Resistances::neutral();
        apply_set_resistance(&emberguard, &mut resistances);
        assert_eq!(
            resistances.response(DamageType::Solar),
            DamageResponse::Resistant(balance::EMBERGUARD_RESISTANCE)
        );
    }

    #[test]
    fn stillwater_completes_at_its_threshold() {
        assert_eq!(
            set_stability_bonus(&[member(SetId::StillwaterVigil, Some(Slot::Body))]),
            0
        );
        let stillwater = [
            member(SetId::StillwaterVigil, Some(Slot::Body)),
            member(SetId::StillwaterVigil, Some(Slot::Boots)),
        ];
        assert_eq!(
            set_stability_bonus(&stillwater),
            balance::STILLWATER_STABILITY
        );
    }

    #[test]
    fn riftheart_never_fires() {
        // The new single-item set carries no bonus: even two members
        // complete nothing — the item's own power is the set.
        assert_eq!(
            set_bonuses(&[
                member(SetId::Riftheart, Some(Slot::Hand)),
                member(SetId::Riftheart, Some(Slot::Ring)),
            ]),
            Vec::new()
        );
    }
}
