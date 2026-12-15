//! The active-use potion layer (`active-potion-use`): a typed consumable,
//! the belt that carries it, and the pure use rules.
//!
//! A potion is its own typed [`PotionId`] consumable — not an
//! [`Item`](crate::components::Item)
//! (design decision 1): it occupies no equipment slot, never enters the
//! backpack's aura fold, and rides a dedicated count-capped
//! [`PotionBelt`]. [`potion_definition`] is the compile-time anchor, the
//! [`crate::meta`] pattern: a new [`PotionId`] variant without a definition
//! arm there cannot compile.
//!
//! The use rules are pure functions over plain data — [`heal`] restores
//! Health capped at the maximum, purification reuses [`crate::rules::purify`]
//! at the call site, and the potency buff is an attack-power bonus for the
//! rest of the battle folded where combat reads it (see [`crate::battle`]).
//! The auto-drink policy ([`should_auto_drink`]) is a pure function of the
//! battle state and the carried potions, so the combat core stays
//! deterministic.

use crate::balance;
use crate::components::Health;

/// Every potion, in a stable order (the spend menu's numbering and the offer
/// pool's draw order follow it).
pub const ALL_POTIONS: [PotionId; 3] = [PotionId::Healing, PotionId::Purifying, PotionId::Potency];

/// A potion identity: the typed effect it carries when used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PotionId {
    /// Restores Health, capped at the maximum (the auto-drink target).
    Healing,
    /// Cleanses the corrupted state, via [`crate::rules::purify`].
    Purifying,
    /// A rest-of-battle attack-power bonus, with no round-decay timer.
    Potency,
}

/// What a potion is: the display name and blurb, the shard cost in the
/// sanctum shop, and (through [`PotionId`]) its effect.
#[derive(Debug, Clone, Copy)]
pub struct PotionDefinition {
    /// One-line effect description, for the offer card and the spend menu.
    pub blurb: &'static str,
    /// Shard cost in the sanctum shop (design decision 4).
    pub cost: i32,
    /// Display name.
    pub name: &'static str,
}

/// The definition of one potion: the compile-time anchor — a new [`PotionId`]
/// variant without an arm here cannot compile. The blurbs mirror the balance
/// constants they describe; a re-tune edits both.
#[must_use]
pub const fn potion_definition(potion: PotionId) -> PotionDefinition {
    match potion {
        PotionId::Healing => PotionDefinition {
            blurb: "restores 20 Health",
            cost: 1,
            name: "Healing Potion",
        },
        PotionId::Potency => PotionDefinition {
            blurb: "+20% attack potency, one battle",
            cost: 1,
            name: "Draught of Potency",
        },
        PotionId::Purifying => PotionDefinition {
            blurb: "cleanses corruption",
            cost: 1,
            name: "Purifying Potion",
        },
    }
}

/// A carried consumable potion: its typed effect and its use count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Potion {
    /// The typed effect this potion carries.
    pub id: PotionId,
    /// Uses remaining; a potion with none is removed from the belt.
    pub uses: u32,
}

impl Potion {
    /// A fresh potion of `id`, holding one use.
    #[must_use]
    pub const fn new(id: PotionId) -> Self {
        Self { id, uses: 1 }
    }
}

/// The potion belt: carried potions as a count-capped list.
///
/// The belt is plain `Vec<Potion>` data capped by
/// [`balance::POTION_BELT_CAPACITY`]; [`carry`] is the capacity gate, so the
/// cap lives in one place.
pub type PotionBelt = Vec<Potion>;

/// The fixed starting kit every run begins with: one healing and one
/// purifying potion (design decision 4). The kit leaves a belt position
/// open, so reward-lane and shop potions can ride from wave one.
#[must_use]
pub fn starting_kit() -> PotionBelt {
    vec![
        Potion::new(PotionId::Healing),
        Potion::new(PotionId::Purifying),
    ]
}

/// Carries `potion` on the belt when it has room, and reports whether it
/// took: a full belt rejects further potions, and the offer's routing
/// leaves the potion behind (mirroring the pack rule).
#[must_use]
pub fn carry(belt: &mut PotionBelt, potion: Potion) -> bool {
    if belt.len() >= balance::POTION_BELT_CAPACITY {
        return false;
    }
    belt.push(potion);
    true
}

/// Restores `amount` Health, capped at the maximum, and returns how much
/// was actually restored: a potion used at full Health spends itself for
/// nothing, and one past full never overshoots.
#[must_use]
pub fn heal(health: &mut Health, amount: i32) -> i32 {
    let standing = health.current;
    health.current = (standing + amount).min(health.max);
    health.current - standing
}

/// Consumes one use of the potion at `index`, removing it once its last use
/// is spent. Reports whether a potion was there to consume.
pub fn consume(belt: &mut PotionBelt, index: usize) -> bool {
    let Some(potion) = belt.get_mut(index) else {
        return false;
    };
    potion.uses = potion.uses.saturating_sub(1);
    if potion.uses == 0 {
        belt.remove(index);
    }
    true
}

/// The belt index of the first healing potion — the auto-drink target.
#[must_use]
pub fn find_healing(belt: &PotionBelt) -> Option<usize> {
    belt.iter()
        .position(|potion| potion.id == PotionId::Healing)
}

/// Whether the autobattler drinks before the enemy phase (design decision 5,
/// `active-potion-use`).
///
/// The policy: autobattling is enabled, a healing potion is carried, and
/// Health is below the threshold — a per-mille fraction of the maximum. A
/// pure function of the battle state and the belt, so the combat core stays
/// deterministic.
#[must_use]
pub fn should_auto_drink(health: &Health, belt: &PotionBelt, autobattle: bool) -> bool {
    if !autobattle {
        return false;
    }
    let carried = belt.iter().any(|potion| potion.id == PotionId::Healing);
    carried
        && health.current * 1000
            < health
                .max
                .saturating_mul(balance::AUTO_DRINK_HEALTH_PERMILLES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::Health;

    #[test]
    fn the_belt_accepts_up_to_its_capacity_and_rejects_beyond() {
        // Arrange: an empty belt at the balance capacity.
        let mut belt = PotionBelt::new();
        let capacity = balance::POTION_BELT_CAPACITY;
        // Act + Assert: the first `capacity` potions take; the next is
        // rejected and leaves the belt unchanged.
        for _ in 0..capacity {
            assert!(carry(&mut belt, Potion::new(PotionId::Healing)));
        }
        assert_eq!(belt.len(), capacity);
        assert!(!carry(&mut belt, Potion::new(PotionId::Potency)));
        assert_eq!(belt.len(), capacity);
    }

    #[test]
    fn a_use_consumes_one_and_a_spent_potion_is_removed() {
        // Arrange: a two-use potion beside a one-use one.
        let mut belt = vec![
            Potion {
                id: PotionId::Healing,
                uses: 2,
            },
            Potion::new(PotionId::Purifying),
        ];
        // Act: consume the first potion once.
        assert!(consume(&mut belt, 0));
        // Assert: the use count drops and the potion stays.
        assert_eq!(belt.len(), 2);
        assert_eq!(belt.first().expect("the potion").uses, 1);
        // Act: consume the two-use potion's last use.
        assert!(consume(&mut belt, 0));
        // Assert: the spent potion is removed and the other shifts up.
        assert_eq!(belt.len(), 1);
        assert_eq!(belt.first().expect("the survivor").id, PotionId::Purifying);
        // Consuming past the end reports no potion.
        assert!(!consume(&mut belt, 5));
    }

    #[test]
    fn healing_restores_up_to_the_maximum() {
        // Arrange: a wounded character with room, and one at full Health.
        let mut wounded = Health {
            current: 30,
            max: 60,
        };
        let mut full = Health::new(60);
        // Act + Assert: the restore closes the gap up to the maximum...
        assert_eq!(heal(&mut wounded, balance::HEALING_POTION_RESTORE), 20);
        assert_eq!(wounded.current, 50);
        // ...and never overshoots it.
        assert_eq!(heal(&mut full, balance::HEALING_POTION_RESTORE), 0);
        assert_eq!(full.current, 60);
    }

    #[test]
    fn the_starting_kit_fits_the_belt_and_offers_both_safe_effects() {
        // Arrange + Act: the fixed kit.
        let kit = starting_kit();
        // Assert: it rides the belt, and holds one healing and one purifying
        // potion — the auto-drink target and the corruption answer.
        assert!(kit.len() <= balance::POTION_BELT_CAPACITY);
        assert_eq!(find_healing(&kit), Some(0));
        assert!(kit.iter().any(|potion| potion.id == PotionId::Purifying));
    }

    #[test]
    fn the_auto_drink_policy_reads_health_belt_and_setting() {
        // Arrange: a 60-budget character; the threshold is 300 per-mille,
        // so a drink fires below 18 Health.
        let belt = starting_kit();
        let near_death = Health {
            current: 17,
            max: 60,
        };
        let above = Health {
            current: 18,
            max: 60,
        };
        // Assert: below the threshold with a potion and the setting on...
        assert!(should_auto_drink(&near_death, &belt, true));
        // ...at or above it, without a healing potion, or with autobattling
        // off, nothing drinks.
        assert!(!should_auto_drink(&above, &belt, true));
        assert!(!should_auto_drink(
            &near_death,
            &vec![Potion::new(PotionId::Purifying)],
            true
        ));
        assert!(!should_auto_drink(&near_death, &belt, false));
    }

    #[test]
    fn every_potion_has_a_definition() {
        // The anchor covers the whole catalog, with sane names and costs.
        for potion in ALL_POTIONS {
            let definition = potion_definition(potion);
            assert_ne!(definition.name, "");
            assert_ne!(definition.blurb, "");
            assert!(definition.cost > 0, "{} has no cost", definition.name);
        }
    }
}
