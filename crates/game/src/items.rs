//! Item combat effects: what an equipped or carried item does in a fight.
//!
//! An [`ItemEffect`] pairs an [`EffectKind`] with an optional [`Condition`].
//! An effect with no condition fires every round; a condition defers it until
//! the condition holds. Effects resolve automatically, once per round, with no
//! player input.
//!
//! The passive kinds — [`EffectKind::Potency`], [`EffectKind::Resistance`] and
//! [`EffectKind::GrantAttack`] — shape the player continuously and are folded
//! into the existing combat resolution by [`crate::battle`]: they join the
//! loadout, the per-mille potency modifier, and the resistance profile rather
//! than opening a new math path. The triggered kinds —
//! [`EffectKind::RebuildShield`] and [`EffectKind::ApplyPoison`] — fire in the
//! round's item phase. Two further kinds fold outside combat:
//! [`EffectKind::Stability`] joins the loadout's stability modifier in
//! [`crate::itemization`], and [`EffectKind::Purify`] marks an equipped charm
//! that cleanses corruption during state progression in [`crate::rules`].
//!
//! Magnitudes are item data. The only global tuning is the cap on stacked
//! potency in [`crate::balance`]; stacking across items is additive.

use crate::balance;
use crate::battle::{
    Attack, BattleCombatant, DamageResponse, DamageType, PoisonStatus, Resistances,
};
use crate::components::Item;

/// Which of a combatant's shields an effect targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldKind {
    /// The shield that absorbs solar and lunar damage.
    Magical,
    /// The shield that absorbs physical damage.
    Physical,
}

/// A gate on when an item effect fires.
///
/// An effect carrying no condition is ungated and fires every round. The set
/// is deliberately small; more conditions can be added without changing how
/// effects resolve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    /// The named shield sits below `threshold` points.
    ShieldBelow {
        /// Points the shield must be below.
        threshold: i32,
        /// Which shield is checked.
        which: ShieldKind,
    },
}

impl Condition {
    /// Whether this condition holds for `combatant`.
    #[must_use]
    pub const fn holds(&self, combatant: &BattleCombatant) -> bool {
        match *self {
            Self::ShieldBelow { threshold, which } => {
                let shield = match which {
                    ShieldKind::Magical => combatant.magical_shield,
                    ShieldKind::Physical => combatant.physical_shield,
                };
                shield.current < threshold
            }
        }
    }
}

/// What an item effect does.
///
/// Passive kinds shape the combatant for as long as the item is equipped;
/// triggered kinds fire in the round's item phase. [`EffectKind::is_triggered`]
/// tells the two apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectKind {
    /// Afflicts the target with a poison status, giving the player a poison
    /// source it does not carry innately.
    ApplyPoison(PoisonStatus),
    /// Adds an attack to the player's loadout, fired with the volley.
    GrantAttack(Attack),
    /// Raises the player's attack power by `potency` per-mille.
    Potency(i32),
    /// Marks a purification charm: a corrupted character carrying such an
    /// item — equipped or in the backpack — is cleansed during state
    /// progression (see [`crate::rules::purify_equipped`]). Purification is
    /// binary — the effect carries no magnitude and no condition.
    Purify,
    /// Restores `amount` points to one of the player's own shields, never
    /// past its maximum.
    RebuildShield {
        /// Shield points to restore, capped at the shield's maximum.
        amount: i32,
        /// Which shield is rebuilt.
        which: ShieldKind,
    },
    /// Reduces incoming damage of one type by `amount`, added to the player's
    /// effective resistance for that type.
    Resistance {
        /// Flat points removed from an incoming hit of this type.
        amount: i32,
        /// The damage type the item resists.
        damage_type: DamageType,
    },
    /// Raises the loadout's net stability modifier by `amount`, folded into
    /// [`crate::itemization::net_stability_modifier`] alongside the archetype
    /// profiles — a picked lever on the corruption line.
    Stability(i32),
}

impl EffectKind {
    /// Whether this kind fires in the round's item phase.
    ///
    /// The passive kinds shape the combatant continuously and are folded into
    /// the existing resolution instead, so the item phase has nothing to fire
    /// for them.
    #[must_use]
    pub const fn is_triggered(&self) -> bool {
        matches!(self, Self::ApplyPoison(_) | Self::RebuildShield { .. })
    }
}

/// One effect an item grants while equipped.
///
/// `when` is the trigger: `None` means the effect fires every round, a `Some`
/// condition defers it to the rounds where the condition holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemEffect {
    /// What the effect does.
    pub kind: EffectKind,
    /// When the effect fires. `None` means every round.
    pub when: Option<Condition>,
}

impl ItemEffect {
    /// Whether this effect fires for `combatant` this round.
    ///
    /// An effect with no condition is ungated and always fires.
    #[must_use]
    pub fn fires(&self, combatant: &BattleCombatant) -> bool {
        self.when.as_ref().is_none_or(|when| when.holds(combatant))
    }
}

/// The attacks the given items add to the player's loadout, in item order.
///
/// Takes any iterator of items so the same fold covers an equipped loadout,
/// a carried pack, or both chained together: a granted attack folds the same
/// way whether it rides a slot or a carry aura (design decision 3,
/// `backpack`).
#[must_use]
pub fn granted_attacks<'a>(items: impl IntoIterator<Item = &'a Item>) -> Vec<Attack> {
    items
        .into_iter()
        .flat_map(|item| &item.effects)
        .filter_map(|effect| match effect.kind {
            EffectKind::GrantAttack(attack) => Some(attack),
            _ => None,
        })
        .collect()
}

/// The per-mille potency bonus the given items stack to, capped by
/// [`balance::MAX_ITEM_POTENCY_PERMILLES`].
///
/// Takes any iterator of items, so equipped and carried items stack into the
/// same capped total when chained (see [`granted_attacks`]).
#[must_use]
pub fn potency_bonus<'a>(items: impl IntoIterator<Item = &'a Item>) -> i32 {
    items
        .into_iter()
        .flat_map(|item| &item.effects)
        .filter_map(|effect| match effect.kind {
            EffectKind::Potency(potency) => Some(potency),
            _ => None,
        })
        .sum::<i32>()
        .min(balance::MAX_ITEM_POTENCY_PERMILLES)
}

/// Adds `amount` flat resistance to one damage type's response.
///
/// Stacking is additive. Immunity is left alone: it already removes the whole
/// hit, so a bonus on top of it changes nothing. Shared by the item effect
/// fold ([`apply_resistance`]) and the set-bonus fold
/// ([`crate::catalog::apply_set_resistance`]).
pub const fn add_resistance(resistances: &mut Resistances, damage_type: DamageType, amount: i32) {
    let reinforced = match resistances.response(damage_type) {
        DamageResponse::Immune => return,
        DamageResponse::Resistant(reduction) => DamageResponse::Resistant(reduction + amount),
    };
    match damage_type {
        DamageType::Lunar => resistances.lunar = reinforced,
        DamageType::Physical => resistances.physical = reinforced,
        DamageType::Poison => resistances.poison = reinforced,
        DamageType::Solar => resistances.solar = reinforced,
    }
}

/// Adds the given items' resistance bonuses to a resistance profile.
///
/// Stacking across items is additive. Immunity is left alone: it already
/// removes the whole hit, so a bonus on top of it changes nothing. Takes any
/// iterator of items, so equipped and carried items fold into the same
/// profile when chained (see [`granted_attacks`]).
pub fn apply_resistance<'a>(
    items: impl IntoIterator<Item = &'a Item>,
    resistances: &mut Resistances,
) {
    for effect in items.into_iter().flat_map(|item| &item.effects) {
        let EffectKind::Resistance {
            amount,
            damage_type,
        } = effect.kind
        else {
            continue;
        };
        add_resistance(resistances, damage_type, amount);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::Shield;
    use crate::components::{ItemArchetype, SetId, Slot};

    fn combatant(physical: i32, magical: i32) -> BattleCombatant {
        let mut combatant = BattleCombatant::new(20, magical, physical, 0);
        combatant.physical_shield = Shield::new(physical);
        combatant.magical_shield = Shield::new(magical);
        combatant
    }

    fn item_with(kind: EffectKind) -> Item {
        Item {
            // Singularity never completes (threshold 0), so the fixture
            // stays out of set-bonus math.
            set: SetId::Singularity,
            archetype: ItemArchetype::Physical,
            condition: 100,
            effects: vec![ItemEffect { kind, when: None }],
            energy_modifier: 0,
            slot: Some(Slot::Body),
            two_handed: false,
        }
    }

    fn potency_items(amount: i32, count: usize) -> Vec<Item> {
        (0..count)
            .map(|_| item_with(EffectKind::Potency(amount)))
            .collect()
    }

    #[test]
    fn a_shield_below_condition_tracks_the_shield_it_names() {
        let combatant = combatant(6, 2);
        let physical = Condition::ShieldBelow {
            threshold: 8,
            which: ShieldKind::Physical,
        };
        let not_yet = Condition::ShieldBelow {
            threshold: 4,
            which: ShieldKind::Physical,
        };
        assert!(physical.holds(&combatant));
        assert!(!not_yet.holds(&combatant));
        // The condition watches the shield it names, not the other one.
        let magical = Condition::ShieldBelow {
            threshold: 4,
            which: ShieldKind::Magical,
        };
        assert!(magical.holds(&combatant));
    }

    #[test]
    fn an_ungated_effect_fires_every_round() {
        let effect = ItemEffect {
            kind: EffectKind::RebuildShield {
                amount: 3,
                which: ShieldKind::Physical,
            },
            when: None,
        };
        // Nothing gates it, so it fires whatever the shields are doing.
        assert!(effect.fires(&combatant(0, 0)));
    }

    #[test]
    fn a_gated_effect_fires_only_while_its_condition_holds() {
        let effect = ItemEffect {
            kind: EffectKind::RebuildShield {
                amount: 3,
                which: ShieldKind::Physical,
            },
            when: Some(Condition::ShieldBelow {
                threshold: 4,
                which: ShieldKind::Physical,
            }),
        };
        assert!(effect.fires(&combatant(3, 8)));
        assert!(!effect.fires(&combatant(8, 8)));
    }

    #[test]
    fn only_the_triggered_kinds_fire_in_the_item_phase() {
        assert!(
            EffectKind::ApplyPoison(PoisonStatus {
                damage_per_tick: 1,
                rounds: 1,
            })
            .is_triggered()
        );
        assert!(
            EffectKind::RebuildShield {
                amount: 1,
                which: ShieldKind::Magical,
            }
            .is_triggered()
        );
        assert!(
            !EffectKind::GrantAttack(Attack {
                damage_type: DamageType::Solar,
                potency: 1,
            })
            .is_triggered()
        );
        assert!(!EffectKind::Potency(1).is_triggered());
        assert!(
            !EffectKind::Resistance {
                amount: 1,
                damage_type: DamageType::Poison,
            }
            .is_triggered()
        );
    }

    #[test]
    fn granted_attacks_join_the_loadout_in_item_order() {
        let items = vec![
            item_with(EffectKind::Potency(100)),
            item_with(EffectKind::GrantAttack(Attack {
                damage_type: DamageType::Lunar,
                potency: 4,
            })),
            item_with(EffectKind::GrantAttack(Attack {
                damage_type: DamageType::Solar,
                potency: 6,
            })),
        ];
        assert_eq!(
            granted_attacks(&items),
            vec![
                Attack {
                    damage_type: DamageType::Lunar,
                    potency: 4,
                },
                Attack {
                    damage_type: DamageType::Solar,
                    potency: 6,
                },
            ]
        );
        // An item carrying no combat effects grants nothing.
        assert_eq!(
            granted_attacks(&[Item::new(
                0,
                ItemArchetype::Physical,
                SetId::Singularity,
                Some(Slot::Body)
            )]),
            Vec::new()
        );
    }

    #[test]
    fn stacked_potency_is_additive_and_capped() {
        assert_eq!(potency_bonus(&potency_items(100, 2)), 200);
        // Stacking past the cap stops at it rather than growing unbounded.
        assert_eq!(
            potency_bonus(&potency_items(balance::MAX_ITEM_POTENCY_PERMILLES, 2)),
            balance::MAX_ITEM_POTENCY_PERMILLES
        );
        assert_eq!(
            potency_bonus(&[Item::new(
                0,
                ItemArchetype::Physical,
                SetId::Singularity,
                Some(Slot::Body)
            )]),
            0
        );
    }

    #[test]
    fn resistance_adds_to_the_profile_and_leaves_immunity_alone() {
        let items = vec![
            item_with(EffectKind::Resistance {
                amount: 3,
                damage_type: DamageType::Physical,
            }),
            item_with(EffectKind::Resistance {
                amount: 5,
                damage_type: DamageType::Physical,
            }),
            item_with(EffectKind::Resistance {
                amount: 9,
                damage_type: DamageType::Solar,
            }),
        ];
        let mut resistances = Resistances::neutral();
        resistances.solar = DamageResponse::Immune;
        apply_resistance(&items, &mut resistances);

        // Additive across items on the type both cover...
        assert_eq!(
            resistances.response(DamageType::Physical),
            DamageResponse::Resistant(8)
        );
        // ...unchanged where the profile is already immune...
        assert_eq!(
            resistances.response(DamageType::Solar),
            DamageResponse::Immune
        );
        // ...and untouched for a type no item covers.
        assert_eq!(
            resistances.response(DamageType::Poison),
            DamageResponse::Resistant(balance::DEFAULT_RESISTANCE)
        );
        // An empty loadout changes nothing at all.
        let mut plain = Resistances::neutral();
        apply_resistance(&[], &mut plain);
        for damage_type in [
            DamageType::Lunar,
            DamageType::Physical,
            DamageType::Poison,
            DamageType::Solar,
        ] {
            assert_eq!(
                plain.response(damage_type),
                DamageResponse::Resistant(balance::DEFAULT_RESISTANCE)
            );
        }
    }
}
