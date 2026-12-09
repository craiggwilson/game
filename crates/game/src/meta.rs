//! The between-run meta layer (`meta-progression`): Artifact Shards, the
//! save slot, and the spend lanes.
//!
//! Death resets the character (design decision 1); the save slot persists.
//! Deep runs discover **Artifact Shards** — a pure function of the waves
//! reached ([`shards_earned`]: the first drop at [`balance::SHARD_FIRST_DROP`],
//! then one every [`balance::SHARD_EVERY`] waves) — and shards spend between
//! runs on permanent unlocks: **era relics** that join the offer pool once
//! discovered ([`crate::reward::offer_rewards`]), and **starting perks** that
//! ride the existing innate machinery ([`crate::reward::InnateAbility`]) at
//! run start. The repeatable lane (design decision 4, `active-potion-use`)
//! buys **potions** ([`crate::potions`]) into the carry: unlike the unlocks,
//! potions are purchasable repeatedly, each purchase debiting its shard cost.
//!
//! The core stays pure: [`SaveSlot`] is plain data with no serde — the text
//! example owns the file (design decision 8). [`relic_definition`] and
//! [`perk_definition`] are the compile-time anchors, the
//! [`crate::catalog::definition`] pattern: a new [`RelicId`] or [`PerkId`]
//! variant without a definition arm here cannot compile.

use crate::balance;
use crate::battle::{Attack, DamageType, PoisonStatus};
use crate::components::{Item, ItemArchetype, SetId, Slot};
use crate::items::EffectKind;
use crate::potions::{self, PotionId};
use crate::reward::{self, InnateAbility};

/// Every unlockable relic, in a stable order (the spend menu's numbering and
/// the offer pool's draw order follow it).
pub const ALL_RELICS: [RelicId; 6] = [
    RelicId::Era1Keystone,
    RelicId::Era4Fang,
    RelicId::Era6Remedy,
    RelicId::Era7Sunfire,
    RelicId::Era8Tideheart,
    RelicId::Era9Moonglass,
];

/// Every unlockable perk, in a stable order (the spend menu's numbering
/// follows it).
pub const ALL_PERKS: [PerkId; 3] = [PerkId::Dawnmark, PerkId::Stillheart, PerkId::Emberstone];

/// A permanent unlock: a starting perk granted as an innate ability at run
/// start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerkId {
    /// +10% attack potency.
    Dawnmark,
    /// +8 stability.
    Stillheart,
    /// +5% attack potency, +4 stability.
    Emberstone,
}

/// What unlocking a perk grants: the existing innate ability (folded through
/// [`reward::innate_potency`] and [`reward::innate_stability`] at run start,
/// design decision 9) and the shard cost.
#[derive(Debug, Clone, Copy)]
pub struct PerkDefinition {
    /// Shard cost (design decision 6).
    pub cost: i32,
    /// The innate ability granted at run start.
    pub innate: InnateAbility,
}

/// A permanent unlock: a discovered era relic that joins the milestone offer
/// pool at Rare weight once unlocked (design decision 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelicId {
    /// Era 1 — the first stone: physical resistance in the body slot.
    Era1Keystone,
    /// Era 4 — the blight: a heavier poison in the hand slot.
    Era4Fang,
    /// Era 6 — the corruption: purify beside explicit stability, the ring
    /// slot.
    Era6Remedy,
    /// Era 7 — the rift fire: a potent solar strike in the hand slot.
    Era7Sunfire,
    /// Era 8 — the ocean layers: explicit stability in the necklace slot.
    Era8Tideheart,
    /// Era 9 — the veiled moon: lunar resistance in the ring slot.
    Era9Moonglass,
}

/// What unlocking a relic grants.
///
/// The display name and blurb (the era rides the name, design decision 12),
/// the shard cost (design decision 5), and the relic's item — a single-item
/// set, the item's effects are the set.
#[derive(Debug, Clone)]
pub struct RelicDefinition {
    /// One-line effect description, for the offer card and the spend menu.
    pub blurb: &'static str,
    /// Shard cost.
    pub cost: i32,
    /// The relic's item definition.
    pub item: Item,
    /// Display name.
    pub name: &'static str,
}

/// The save slot: the shard balance, the permanent unlocks, and the potions
/// carried between runs, persisted between runs (design decision 8 — plain
/// data; the example owns the file).
///
/// Death resets the character; the slot survives.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveSlot {
    /// The potions the shop sold into the carry: each run's belt takes what
    /// fits, and the rest stays for later runs.
    pub carried_potions: Vec<PotionId>,
    /// The Artifact Shard balance.
    pub shards: i32,
    /// The unlocked perks.
    pub unlocked_perks: Vec<PerkId>,
    /// The unlocked relics.
    pub unlocked_relics: Vec<RelicId>,
}

impl SaveSlot {
    /// A fresh save: no shards, nothing unlocked, no potions carried. The
    /// first run on a fresh save replays the committed arc — no unlocks to
    /// shift the offer pool.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            carried_potions: Vec::new(),
            shards: 0,
            unlocked_perks: Vec::new(),
            unlocked_relics: Vec::new(),
        }
    }
}

/// Whether a wave is an Artifact Shard drop wave.
///
/// The first at [`balance::SHARD_FIRST_DROP`], then one every
/// [`balance::SHARD_EVERY`] waves (8, 12, 16, ...). The example displays
/// discovery moments here — presentation, not state.
#[must_use]
pub const fn is_shard_drop(wave: i32) -> bool {
    wave >= balance::SHARD_FIRST_DROP
        && (wave - balance::SHARD_FIRST_DROP) % balance::SHARD_EVERY == 0
}

/// The Artifact Shards a run that reached `waves_reached` waves earns.
///
/// One per drop wave among the waves reached (design decision 7). The
/// typical current arc (dies at wave 12) earns 2 — enough to bootstrap
/// the meta.
#[must_use]
pub fn shards_earned(waves_reached: i32) -> i32 {
    let drops = (1..=waves_reached.max(0))
        .filter(|wave| is_shard_drop(*wave))
        .count();
    i32::try_from(drops).unwrap_or_default()
}

/// The definition of one perk: the compile-time anchor — a new [`PerkId`]
/// variant without an arm here cannot compile.
#[must_use]
pub const fn perk_definition(perk: PerkId) -> PerkDefinition {
    match perk {
        PerkId::Dawnmark => PerkDefinition {
            cost: 2,
            innate: reward::DAWNMARK,
        },
        PerkId::Emberstone => PerkDefinition {
            cost: 3,
            innate: reward::EMBERSTONE,
        },
        PerkId::Stillheart => PerkDefinition {
            cost: 2,
            innate: reward::STILLHEART,
        },
    }
}

/// The definition of one relic: the compile-time anchor — a new [`RelicId`]
/// variant without an arm here cannot compile.
#[must_use]
pub fn relic_definition(relic: RelicId) -> RelicDefinition {
    match relic {
        RelicId::Era1Keystone => era_1_keystone(),
        RelicId::Era4Fang => era_4_fang(),
        RelicId::Era6Remedy => era_6_remedy(),
        RelicId::Era7Sunfire => era_7_sunfire(),
        RelicId::Era8Tideheart => era_8_tideheart(),
        RelicId::Era9Moonglass => era_9_moonglass(),
    }
}

/// Spends shards to unlock `relic`, returning the updated slot.
///
/// `None` when the balance is short or the relic is already unlocked: a
/// spend requires an affordable balance, and each unlock is purchased at
/// most once.
#[must_use]
pub fn try_buy_relic(slot: &SaveSlot, relic: RelicId) -> Option<SaveSlot> {
    let cost = relic_definition(relic).cost;
    if slot.unlocked_relics.contains(&relic) || slot.shards < cost {
        return None;
    }
    let mut unlocked_relics = slot.unlocked_relics.clone();
    unlocked_relics.push(relic);
    Some(SaveSlot {
        carried_potions: slot.carried_potions.clone(),
        shards: slot.shards - cost,
        unlocked_perks: slot.unlocked_perks.clone(),
        unlocked_relics,
    })
}

/// Spends shards to unlock `perk`, returning the updated slot.
///
/// `None` when the balance is short or the perk is already unlocked: a
/// spend requires an affordable balance, and each unlock is purchased at
/// most once.
#[must_use]
pub fn try_buy_perk(slot: &SaveSlot, perk: PerkId) -> Option<SaveSlot> {
    let cost = perk_definition(perk).cost;
    if slot.unlocked_perks.contains(&perk) || slot.shards < cost {
        return None;
    }
    let mut unlocked_perks = slot.unlocked_perks.clone();
    unlocked_perks.push(perk);
    Some(SaveSlot {
        carried_potions: slot.carried_potions.clone(),
        shards: slot.shards - cost,
        unlocked_perks,
        unlocked_relics: slot.unlocked_relics.clone(),
    })
}

/// Spends shards to buy `potion`, returning the updated slot.
///
/// Potions are the repeatable lane (design decision 4, `active-potion-use`):
/// unlike the unlock lanes, an owned potion never blocks a purchase — each
/// buy debits the potion's shard cost and carries one more into the next
/// run's belt. `None` when the balance is short.
#[must_use]
pub fn try_buy_potion(slot: &SaveSlot, potion: PotionId) -> Option<SaveSlot> {
    let cost = potions::potion_definition(potion).cost;
    if slot.shards < cost {
        return None;
    }
    let mut carried_potions = slot.carried_potions.clone();
    carried_potions.push(potion);
    Some(SaveSlot {
        carried_potions,
        shards: slot.shards - cost,
        unlocked_perks: slot.unlocked_perks.clone(),
        unlocked_relics: slot.unlocked_relics.clone(),
    })
}

// The relic table (design decision 5): magnitudes sit above the catalog's
// averages — these are discoveries. Each relic is its own single-item set
// (threshold 0, no bonus — the Singularity/Riftheart pattern), forged on the
// same pattern as the offer pool's items.

/// Era 1 — the first stone: physical resistance in the body slot.
fn era_1_keystone() -> RelicDefinition {
    RelicDefinition {
        blurb: "+4 physical resistance",
        cost: 3,
        item: reward::forged(
            ItemArchetype::Physical,
            vec![reward::effect(EffectKind::Resistance {
                amount: 4,
                damage_type: DamageType::Physical,
            })],
            0,
            Some(Slot::Body),
            SetId::Era1Keystone,
        ),
        name: "Era 1 Keystone",
    }
}

/// Era 4 — the blight: a poison a tick above the Regal Venom's, in the hand
/// slot.
fn era_4_fang() -> RelicDefinition {
    RelicDefinition {
        blurb: "poisons the front enemy",
        cost: 4,
        item: reward::forged(
            ItemArchetype::Magic,
            vec![reward::effect(EffectKind::ApplyPoison(PoisonStatus {
                damage_per_tick: 4,
                rounds: 3,
            }))],
            0,
            Some(Slot::Hand),
            SetId::Era4Fang,
        ),
        name: "Era 4 Fang",
    }
}

/// Era 6 — the corruption: the catalog's first two-effect item — the save
/// beside explicit stability, in the ring slot (design decision 5).
fn era_6_remedy() -> RelicDefinition {
    RelicDefinition {
        blurb: "purifies corruption, +5 stability",
        cost: 4,
        item: reward::forged(
            ItemArchetype::Magic,
            vec![
                reward::effect(EffectKind::Purify),
                reward::effect(EffectKind::Stability(5)),
            ],
            0,
            Some(Slot::Ring),
            SetId::Era6Remedy,
        ),
        name: "Era 6 Remedy",
    }
}

/// Era 7 — the rift fire: the sharpest solar strike in the catalog, in the
/// hand slot, its essence gain the price's flip side.
fn era_7_sunfire() -> RelicDefinition {
    RelicDefinition {
        blurb: "grants a potent solar strike",
        cost: 5,
        item: reward::forged(
            ItemArchetype::Artifact,
            vec![reward::effect(EffectKind::GrantAttack(Attack {
                damage_type: DamageType::Solar,
                potency: 12,
            }))],
            10,
            Some(Slot::Hand),
            SetId::Era7Sunfire,
        ),
        name: "Era 7 Sunfire",
    }
}

/// Era 8 — the ocean layers: the strongest explicit stability item, in the
/// necklace slot.
fn era_8_tideheart() -> RelicDefinition {
    RelicDefinition {
        blurb: "+10 stability",
        cost: 5,
        item: reward::forged(
            ItemArchetype::Magic,
            vec![reward::effect(EffectKind::Stability(10))],
            0,
            Some(Slot::Necklace),
            SetId::Era8Tideheart,
        ),
        name: "Era 8 Tideheart",
    }
}

/// Era 9 — the veiled moon: the strongest lunar resistance item, in the
/// ring slot.
fn era_9_moonglass() -> RelicDefinition {
    RelicDefinition {
        blurb: "+4 lunar resistance",
        cost: 3,
        item: reward::forged(
            ItemArchetype::Magic,
            vec![reward::effect(EffectKind::Resistance {
                amount: 4,
                damage_type: DamageType::Lunar,
            })],
            0,
            Some(Slot::Ring),
            SetId::Era9Moonglass,
        ),
        name: "Era 9 Moonglass",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::DamageResponse;
    use crate::battle::Resistances;
    use crate::items;

    #[test]
    fn a_fresh_save_holds_nothing() {
        let slot = SaveSlot::new();
        assert_eq!(slot.shards, 0);
        assert_eq!(slot.carried_potions, Vec::new());
        assert_eq!(slot.unlocked_relics, Vec::new());
        assert_eq!(slot.unlocked_perks, Vec::new());
    }

    #[test]
    fn shard_drops_pace_the_first_drop_then_the_interval() {
        // Before the first drop: nothing. At 8: the first. Then every 4.
        assert!(!is_shard_drop(0));
        assert!(!is_shard_drop(7));
        assert!(is_shard_drop(balance::SHARD_FIRST_DROP));
        assert!(!is_shard_drop(balance::SHARD_FIRST_DROP + 1));
        assert!(is_shard_drop(
            balance::SHARD_FIRST_DROP + balance::SHARD_EVERY
        ));
        assert!(is_shard_drop(16));
        assert!(!is_shard_drop(17));
    }

    #[test]
    fn shards_earned_counts_the_drop_waves_reached() {
        // A shallow run earns nothing...
        assert_eq!(shards_earned(0), 0);
        assert_eq!(shards_earned(7), 0);
        // ...the first drop earns one...
        assert_eq!(shards_earned(8), 1);
        assert_eq!(shards_earned(11), 1);
        // ...and each further interval earns one more.
        assert_eq!(shards_earned(12), 2);
        assert_eq!(shards_earned(15), 2);
        assert_eq!(shards_earned(16), 3);
        // The typical current arc (dies at wave 12) earns 2: the bootstrap.
        assert_eq!(shards_earned(12), 2);
    }

    #[test]
    fn a_spend_debits_the_balance_and_records_the_unlock() {
        let slot = SaveSlot {
            carried_potions: Vec::new(),
            shards: 5,
            unlocked_perks: Vec::new(),
            unlocked_relics: Vec::new(),
        };
        let relic = meta_buy(&slot, RelicId::Era1Keystone);
        assert_eq!(relic.shards, 2);
        assert_eq!(relic.unlocked_relics, vec![RelicId::Era1Keystone]);
        let perk = meta_buy_perk(&slot, PerkId::Dawnmark);
        assert_eq!(perk.shards, 3);
        assert_eq!(perk.unlocked_perks, vec![PerkId::Dawnmark]);
        // The original slot is untouched: the spend returns a new slot.
        assert_eq!(slot.shards, 5);
        assert_eq!(slot.unlocked_relics, Vec::new());
    }

    #[test]
    fn an_unaffordable_spend_is_refused() {
        let slot = SaveSlot::new();
        assert!(try_buy_relic(&slot, RelicId::Era1Keystone).is_none());
        assert!(try_buy_perk(&slot, PerkId::Dawnmark).is_none());
        // A balance of exactly the cost affords it.
        let exact = SaveSlot {
            carried_potions: Vec::new(),
            shards: relic_definition(RelicId::Era9Moonglass).cost,
            unlocked_perks: Vec::new(),
            unlocked_relics: Vec::new(),
        };
        let bought = try_buy_relic(&exact, RelicId::Era9Moonglass);
        assert_eq!(bought.map(|slot| slot.shards), Some(0));
    }

    #[test]
    fn an_unlock_is_purchased_at_most_once() {
        let slot = SaveSlot {
            carried_potions: Vec::new(),
            shards: 10,
            unlocked_perks: Vec::new(),
            unlocked_relics: vec![RelicId::Era1Keystone],
        };
        assert!(try_buy_relic(&slot, RelicId::Era1Keystone).is_none());
        // The perk lane holds the same rule.
        let owned = SaveSlot {
            carried_potions: Vec::new(),
            shards: 10,
            unlocked_perks: vec![PerkId::Stillheart],
            unlocked_relics: Vec::new(),
        };
        assert!(try_buy_perk(&owned, PerkId::Stillheart).is_none());
    }

    #[test]
    fn a_potion_purchase_debits_the_balance_and_carries_repeatably() {
        // The repeatable lane (design decision 4, `active-potion-use`):
        // each purchase debits the potion's cost and carries one more, and
        // nothing blocks a second purchase of the same potion.
        let slot = SaveSlot {
            carried_potions: Vec::new(),
            shards: potions::potion_definition(PotionId::Healing).cost * 2,
            unlocked_perks: Vec::new(),
            unlocked_relics: Vec::new(),
        };
        let first = try_buy_potion(&slot, PotionId::Healing).expect("the spend succeeds");
        assert_eq!(first.shards, slot.shards - 1);
        assert_eq!(first.carried_potions, vec![PotionId::Healing]);
        let second = try_buy_potion(&first, PotionId::Healing).expect("repeatable");
        assert_eq!(second.shards, 0);
        assert_eq!(
            second.carried_potions,
            vec![PotionId::Healing, PotionId::Healing]
        );
        // The original slot is untouched: the spend returns a new slot.
        assert_eq!(slot.carried_potions, Vec::new());
    }

    #[test]
    fn an_unaffordable_potion_is_refused() {
        // A fresh save's empty balance buys nothing...
        let slot = SaveSlot::new();
        assert!(try_buy_potion(&slot, PotionId::Purifying).is_none());
        // ...while a balance of exactly the cost affords it.
        let exact = SaveSlot {
            carried_potions: Vec::new(),
            shards: potions::potion_definition(PotionId::Potency).cost,
            unlocked_perks: Vec::new(),
            unlocked_relics: Vec::new(),
        };
        let bought = try_buy_potion(&exact, PotionId::Potency);
        assert_eq!(bought.map(|slot| slot.shards), Some(0));
    }

    /// Buys a relic, failing the test when the spend is refused.
    fn meta_buy(slot: &SaveSlot, relic: RelicId) -> SaveSlot {
        try_buy_relic(slot, relic).expect("the spend succeeds")
    }

    /// Buys a perk, failing the test when the spend is refused.
    fn meta_buy_perk(slot: &SaveSlot, perk: PerkId) -> SaveSlot {
        try_buy_perk(slot, perk).expect("the spend succeeds")
    }

    #[test]
    fn every_relic_and_perk_has_a_definition() {
        // The anchors cover the whole catalog, with sane costs.
        for relic in ALL_RELICS {
            let definition = relic_definition(relic);
            assert_ne!(definition.name, "");
            assert_ne!(definition.blurb, "");
            assert!(definition.cost > 0, "{} has no cost", definition.name);
        }
        for perk in ALL_PERKS {
            let definition = perk_definition(perk);
            assert_ne!(definition.innate.name, "");
            assert!(
                definition.cost > 0,
                "{} has no cost",
                definition.innate.name
            );
        }
    }

    #[test]
    fn the_relic_table_matches_the_design() {
        // Design decision 5's table: each relic is a single-item set with
        // the listed slot and archetype, and a cost in 3..=5.
        let cases: [(RelicId, SetId, Option<Slot>, ItemArchetype, i32); 6] = [
            (
                RelicId::Era1Keystone,
                SetId::Era1Keystone,
                Some(Slot::Body),
                ItemArchetype::Physical,
                3,
            ),
            (
                RelicId::Era4Fang,
                SetId::Era4Fang,
                Some(Slot::Hand),
                ItemArchetype::Magic,
                4,
            ),
            (
                RelicId::Era6Remedy,
                SetId::Era6Remedy,
                Some(Slot::Ring),
                ItemArchetype::Magic,
                4,
            ),
            (
                RelicId::Era7Sunfire,
                SetId::Era7Sunfire,
                Some(Slot::Hand),
                ItemArchetype::Artifact,
                5,
            ),
            (
                RelicId::Era8Tideheart,
                SetId::Era8Tideheart,
                Some(Slot::Necklace),
                ItemArchetype::Magic,
                5,
            ),
            (
                RelicId::Era9Moonglass,
                SetId::Era9Moonglass,
                Some(Slot::Ring),
                ItemArchetype::Magic,
                3,
            ),
        ];
        for (relic, set, slot, archetype, cost) in cases {
            let definition = relic_definition(relic);
            assert_eq!(definition.item.set, set, "{}", definition.name);
            assert_eq!(definition.item.slot, slot, "{}", definition.name);
            assert_eq!(definition.item.archetype, archetype, "{}", definition.name);
            assert_eq!(definition.cost, cost, "{}", definition.name);
            // Single-item set: no bonus fires (the catalog's rule).
            assert!(crate::catalog::definition(set).bonus.is_none());
        }
    }

    #[test]
    fn era_6_remedy_is_the_catalogs_first_two_effect_item() {
        // The save beside explicit stability: two effects on one item — the
        // schema already carried `Vec<ItemEffect>`, so this is data
        // (design decision 5).
        let remedy = relic_definition(RelicId::Era6Remedy);
        assert_eq!(remedy.item.effects.len(), 2);
        assert!(
            remedy
                .item
                .effects
                .iter()
                .any(|effect| matches!(effect.kind, EffectKind::Purify)),
            "the remedy purifies"
        );
        // The stability folds through the pack/loadout stability fold.
        assert!(
            crate::itemization::net_stability_modifier(std::slice::from_ref(&remedy.item)) >= 5
        );
    }

    #[test]
    fn the_relic_effects_fold_through_the_existing_paths() {
        // Keystone's physical resistance...
        let keystone = relic_definition(RelicId::Era1Keystone);
        let mut resistances = Resistances::neutral();
        items::apply_resistance(std::iter::once(&keystone.item), &mut resistances);
        assert_eq!(
            resistances.response(DamageType::Physical),
            DamageResponse::Resistant(4)
        );
        // ...and Moonglass's lunar, each on the shared fold.
        let moonglass = relic_definition(RelicId::Era9Moonglass);
        let mut lunar = Resistances::neutral();
        items::apply_resistance(std::iter::once(&moonglass.item), &mut lunar);
        assert_eq!(
            lunar.response(DamageType::Lunar),
            DamageResponse::Resistant(4)
        );
    }

    #[test]
    fn perks_fold_through_the_innate_aggregation() {
        // Design decision 9: the perk grants ARE the existing innates, so
        // they fold through the same aggregation points — no new math path.
        assert_eq!(
            reward::innate_potency(&[perk_definition(PerkId::Dawnmark).innate]),
            balance::INNATE_POTENCY_PERMILLES
        );
        assert_eq!(
            reward::innate_stability(&[perk_definition(PerkId::Stillheart).innate]),
            balance::INNATE_STABILITY
        );
        // Emberstone is the hybrid: half of each grant.
        assert_eq!(
            reward::innate_potency(&[perk_definition(PerkId::Emberstone).innate]),
            balance::INNATE_POTENCY_PERMILLES / 2
        );
        assert_eq!(
            reward::innate_stability(&[perk_definition(PerkId::Emberstone).innate]),
            balance::INNATE_STABILITY / 2
        );
    }
}
