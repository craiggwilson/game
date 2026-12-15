//! Post-victory reward choice: the seeded offer generator, the offer pool,
//! and innate abilities.
//!
//! A victory presents [`balance::REWARD_OFFER_COUNT`] distinct options —
//! pick 1-of-3 every wave. The offers come from the core's seeded PRNG
//! ([`crate::rng`]): [`offer_rewards`] is a pure function of the run seed,
//! the wave index, and the unlocked relic set ([`crate::meta`],
//! `meta-progression`), so the same triple always replays the same offers.
//! Wave generation ([`crate::wave`]) stays RNG-free.
//!
//! The pool is the forty-eight catalog items — the demo catalog's eighteen
//! plus the content phase's first batch of twenty-four (`catalog-expansion`,
//! design decision 8) plus the chance batch of six (`combat-rng`, design
//! D10, Rare-only by Craig's 2026-12-14 experiment, re-confirmed by
//! `balance-tuning`) — mapped to rarity tiers: Common and Uncommon at
//! ordinary waves, Rare joining at milestones — plus the three potions at
//! Common weight (`active-potion-use`) and innate abilities, permanent grants
//! presented at every other milestone. Discovered era
//! relics (`meta-progression`) join the milestone pool at Rare weight once
//! unlocked; locked relics are never offered. Several catalog items
//! are slotless: they carry in the backpack and fold their effects as an aura
//! (see [`crate::components::Backpack`]). An innate ability is not an item: it
//! occupies no weight, has no condition, and never degrades; it folds into
//! the same potency and stability aggregation points items use (see
//! [`crate::battle`] and [`crate::itemization`]).

use crate::balance;
use crate::battle::{Attack, DamageType, PoisonStatus};
use crate::components::{Item, ItemArchetype, SetId, Slot};
use crate::items::{EffectKind, ItemEffect, ShieldKind};
use crate::meta::{self, RelicId};
use crate::potions::{self, PotionId};
use crate::rng::{self, Rng};

/// A permanent stat grant, awakened at some milestones rather than equipped.
///
/// Innate abilities are not items: they occupy no weight, have no condition,
/// and are never degraded by corruption. They fold into the character's
/// existing potency and stability aggregation points — the same folds the
/// equipped loadout uses — so they affect combat and corruption through the
/// existing rules rather than a new math path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InnateAbility {
    /// One-line description, for the log and the offer card.
    pub blurb: &'static str,
    /// Display name.
    pub name: &'static str,
    /// Innate attack potency, in per-mille, folded with the item potency at
    /// the same point in [`crate::battle`].
    pub potency_permilles: i32,
    /// Innate stability, folded into the loadout's net stability modifier.
    pub stability: i32,
}

/// One entry of the offer pool: a choice and the weight it draws with.
struct PoolEntry {
    choice: RewardChoice,
    weight: i32,
}

/// The rarity tier an item offer draws from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rarity {
    /// The everyday tier, present at ordinary waves.
    Common,
    /// The sturdier tier, present at ordinary waves.
    Uncommon,
    /// The milestone tier, joining the pool only at milestones.
    Rare,
}

/// One post-victory reward option: an item to equip, or an innate ability to
/// awaken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewardChoice {
    /// One-line description, for the log and the offer card.
    pub blurb: &'static str,
    /// Display name.
    pub name: &'static str,
    /// The rarity tier shown on the offer; `None` for an innate ability,
    /// which is a grant rather than a tiered item.
    pub rarity: Option<Rarity>,
    /// What picking this choice grants.
    pub reward: RewardKind,
}

/// What picking a [`RewardChoice`] grants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RewardKind {
    /// An item, applied through the equip check like any drop.
    Item(Item),
    /// An innate ability, granted permanently.
    Innate(InnateAbility),
    /// A potion, added to the belt — left behind when the belt is full,
    /// mirroring the pack rule (design decision 1, `active-potion-use`).
    Potion(PotionId),
}

/// The total innate attack potency granted, in per-mille.
#[must_use]
pub fn innate_potency(innates: &[InnateAbility]) -> i32 {
    innates
        .iter()
        .map(|ability| ability.potency_permilles)
        .sum()
}

/// The total innate stability granted.
#[must_use]
pub fn innate_stability(innates: &[InnateAbility]) -> i32 {
    innates.iter().map(|ability| ability.stability).sum()
}

/// Whether `wave_index` is a reward milestone: every
/// [`balance::REWARD_MILESTONE_EVERY`] waves, presenting the fuller pool
/// including Rare-tier options.
#[must_use]
pub const fn is_milestone(wave_index: i32) -> bool {
    wave_index > 0 && wave_index % balance::REWARD_MILESTONE_EVERY == 0
}

/// Generates the reward choices presented after a victory at `wave_index`.
///
/// Pure and deterministic: the same run seed, wave, unlocked-relic set, and
/// luck total always produce the same options (design decision 10,
/// `meta-progression`; design D8, `combat-rng`), and every offer holds
/// exactly [`balance::REWARD_OFFER_COUNT`] distinct options. Ordinary waves
/// draw from the Common and Uncommon tiers; milestone waves draw the fuller
/// pool including Rare; every other milestone (waves 10, 20, ...) also
/// presents an innate ability. Unlocked relics join the milestone pool at
/// Rare weight; locked relics are never offered; the base pool is unaffected
/// by unlocks. The loadout's luck adds to the Rare tier's draw weight
/// uncapped (stacked luck is a legitimate exploit); ordinary waves offer no
/// Rare tier, so luck is inert there. Offers may repeat items the player
/// already carries — distinctness is only within an offer.
#[must_use]
pub fn offer_rewards(
    run_seed: u64,
    wave_index: i32,
    unlocked_relics: &[RelicId],
    luck_permille: i32,
) -> Vec<RewardChoice> {
    let mut rng = Rng::new(offer_seed(run_seed, wave_index));
    let mut choices = Vec::new();
    if offers_innate(wave_index) {
        choices.push(innate_choice(&mut rng));
    }
    let pool = offer_pool(is_milestone(wave_index), unlocked_relics, luck_permille);
    for choice in draw_items(&mut rng, &pool, balance::REWARD_OFFER_COUNT - choices.len()) {
        choices.push(choice);
    }
    // Rotating keeps the auto-pick from always landing on the same slot.
    let offset = rng.below(choices.len());
    choices.rotate_left(offset);
    choices
}

/// The deterministic per-wave seed: the run seed mixed with the wave index,
/// so a run always replays the same offers and different waves draw from
/// unrelated parts of the stream.
fn offer_seed(run_seed: u64, wave_index: i32) -> u64 {
    let wave = u64::try_from(wave_index.max(1)).unwrap_or_default();
    rng::mix64(run_seed ^ wave.wrapping_mul(rng::SPLITMIX_GOLDEN))
}

/// Whether the milestone at `wave_index` also presents innate abilities:
/// every [`balance::REWARD_INNATE_EVERY`] milestones (waves 10, 20, ...).
#[must_use]
pub const fn offers_innate(wave_index: i32) -> bool {
    is_milestone(wave_index)
        && wave_index / balance::REWARD_MILESTONE_EVERY % balance::REWARD_INNATE_EVERY == 0
}

/// Draws one innate ability from the catalog, uniformly.
///
/// The catalog is a non-empty constant, so the lookup never misses; the
/// fallback exists only because `get` reports the miss as an `Option`.
fn innate_choice(rng: &mut Rng) -> RewardChoice {
    let ability = INNATE_CATALOG
        .get(rng.below(INNATE_CATALOG.len()))
        .copied()
        .unwrap_or(DAWNMARK);
    RewardChoice {
        blurb: ability.blurb,
        name: ability.name,
        rarity: None,
        reward: RewardKind::Innate(ability),
    }
}

/// The offer pool for a wave: the Common and Uncommon tiers always, with the
/// Rare tier joining at milestones. Forty-eight catalog items in all (design
/// decision 8, `catalog-expansion`; the chance batch of `combat-rng`, design
/// D10), plus the three potions at Common weight (`active-potion-use`):
/// offers stay purely random, so the pool growth shifts the draw
/// composition. Unlocked era relics join the milestone pool at Rare weight
/// (design decision 10, `meta-progression`), iterated in canonical order so
/// the draw is a pure function of the unlocked set, not its order. The
/// loadout's luck adds to the Rare tier's weight, uncapped (design D8,
/// `combat-rng`) — a milestone pool's draw modulus and the whole stream
/// downstream of it shift with it, while an ordinary pool carries no Rare
/// tier and stays inert.
fn offer_pool(milestone: bool, unlocked_relics: &[RelicId], luck_permille: i32) -> Vec<PoolEntry> {
    let mut entries = base_entries();
    if milestone {
        // Luck adds to the Rare tier's weight, uncapped: stacked luck can
        // come to dominate milestone offers, and that exploit surface is
        // the player's to take (design D8, `combat-rng`).
        let rare_weight = balance::OFFER_WEIGHT_RARE + luck_permille / balance::LUCK_WEIGHT_DIVISOR;
        entries.push(entry(chaos_orb(), rare_weight));
        entries.push(entry(riftheart(), rare_weight));
        // The chance batch (`combat-rng`, design D10) rides the Rare tier
        // only: Craig's 2026-12-14 experiment — the ordinary-wave pool
        // stays byte-identical to the pre-change one, so the early-arc
        // draws do not shift, and only milestones see the expanded pool.
        // The final rarities and weights are the balance lane's:
        // `balance-tuning` probed moving Wispwind Cloak to Uncommon (design
        // D2 knob 3) and reverted it — the ordinary-pool growth shifts the
        // whole offer stream, and on seed 0x55 the shifted stream broke the
        // run's attrition shape (D1). Rare-only stands.
        entries.push(entry(sunforge_brand(), rare_weight));
        entries.push(entry(wayfinders_edge(), rare_weight));
        entries.push(entry(wispwind_cloak(), rare_weight));
        entries.push(entry(thunder_maul(), rare_weight));
        entries.push(entry(thornbed_buckler(), rare_weight));
        entries.push(entry(lunar_coin(), rare_weight));
        for relic in meta::ALL_RELICS {
            if unlocked_relics.contains(&relic) {
                entries.push(entry(relic_choice(relic), rare_weight));
            }
        }
    }
    entries
}

/// The ordinary-wave pool: the Common and Uncommon tiers plus the potions.
/// Catalog order keeps the draw stable.
fn base_entries() -> Vec<PoolEntry> {
    let mut entries = vec![
        entry(iron_sword(), balance::OFFER_WEIGHT_COMMON),
        entry(arcane_focus(), balance::OFFER_WEIGHT_COMMON),
        entry(rift_edge(), balance::OFFER_WEIGHT_COMMON),
        entry(lunar_signet(), balance::OFFER_WEIGHT_COMMON),
        entry(venom_vial(), balance::OFFER_WEIGHT_COMMON),
        entry(abyssal_charm(), balance::OFFER_WEIGHT_COMMON),
        entry(petrified_plate(), balance::OFFER_WEIGHT_COMMON),
        entry(granite_signet(), balance::OFFER_WEIGHT_COMMON),
        entry(plaguecharm(), balance::OFFER_WEIGHT_COMMON),
        entry(cinderfall_edge(), balance::OFFER_WEIGHT_COMMON),
        entry(cindertouch_charm(), balance::OFFER_WEIGHT_COMMON),
        entry(moonveil_plate(), balance::OFFER_WEIGHT_COMMON),
        entry(veiled_signet(), balance::OFFER_WEIGHT_COMMON),
        entry(nightsky_helm(), balance::OFFER_WEIGHT_COMMON),
        entry(moonmist_charm(), balance::OFFER_WEIGHT_COMMON),
        entry(stillwater_signet(), balance::OFFER_WEIGHT_COMMON),
        entry(calmstone_boots(), balance::OFFER_WEIGHT_COMMON),
        entry(still_charm(), balance::OFFER_WEIGHT_COMMON),
        entry(adderfocus(), balance::OFFER_WEIGHT_COMMON),
        entry(cinderward_signet(), balance::OFFER_WEIGHT_COMMON),
        entry(emberward_charm(), balance::OFFER_WEIGHT_COMMON),
        entry(wardstone(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(lodestone(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(tidebound_ring(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(stonebound_charm(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(blight_ring(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(era_6_elixir(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(deep_sea_charm(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(riftwrath_focus(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(emberlash_focus(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(emberwrath_sigil(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(ashen_signet(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(umbral_wardstone(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(vigil_plate(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(purifying_locket(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(regal_venom(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(venomsoak_band(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(toadstone_sigil(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(emberguard_plate(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(aegis_of_embers(), balance::OFFER_WEIGHT_UNCOMMON),
    ];
    entries.extend(potion_entries());
    entries
}

/// Draws `count` distinct choices from `pool`, each entry drawing with its
/// weight. Distinctness is within the offer only.
///
/// The pool is expanded by weight so the draw is a plain uniform pick; the
/// loop only ends early if the pool is smaller than `count`, which no wave
/// ever presents.
fn draw_items(rng: &mut Rng, pool: &[PoolEntry], count: usize) -> Vec<RewardChoice> {
    let expanded: Vec<usize> = pool
        .iter()
        .enumerate()
        .flat_map(|(index, entry)| {
            std::iter::repeat_n(index, usize::try_from(entry.weight).unwrap_or_default())
        })
        .collect();
    let mut choices = Vec::new();
    while choices.len() < count {
        let Some(candidate) = expanded.get(rng.below(expanded.len())) else {
            break;
        };
        let Some(entry) = pool.get(*candidate) else {
            break;
        };
        let choice = entry.choice.clone();
        if !choices
            .iter()
            .any(|seen: &RewardChoice| seen.name == choice.name)
        {
            choices.push(choice);
        }
    }
    choices
}

/// The potency item that opened the scripted growth curve. Two-handed: the
/// classic big sword, occupying both hand positions. A Massive Rift member.
fn iron_sword() -> RewardChoice {
    item_choice(
        "Iron Sword",
        "+15% attack potency",
        Rarity::Common,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::Potency(150))],
            0,
            Some(Slot::Hand),
            SetId::MassiveRift,
        )
        .with_two_handed(),
    )
}

/// The magic item that grants a solar strike, lighting the Balanced
/// Alignment affinity once a physical item is also equipped. A Massive Rift
/// member.
fn arcane_focus() -> RewardChoice {
    item_choice(
        "Arcane Focus",
        "grants a solar strike",
        Rarity::Common,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::GrantAttack(Attack {
                damage_type: DamageType::Solar,
                potency: 6,
            }))],
            20,
            Some(Slot::Hand),
            SetId::MassiveRift,
        ),
    )
}

/// The magic item that poisons whatever the volley strikes. The base poison
/// of the Blightbound spread.
fn venom_vial() -> RewardChoice {
    item_choice(
        "Venom Vial",
        "poisons the front enemy",
        Rarity::Common,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::ApplyPoison(PoisonStatus {
                damage_per_tick: balance::POISON_DAMAGE_PER_TICK,
                rounds: balance::POISON_ROUNDS,
            }))],
            0,
            Some(Slot::Hand),
            SetId::Blightbound,
        ),
    )
}

/// The physical item that blunts incoming physical blows. A Petrificant
/// Guard member.
fn wardstone() -> RewardChoice {
    item_choice(
        "Wardstone",
        "+3 physical resistance",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::Resistance {
                amount: 3,
                damage_type: DamageType::Physical,
            })],
            0,
            Some(Slot::Necklace),
            SetId::Petrificant,
        ),
    )
}

/// The physical item that anchors the corruption line with explicit
/// stability — the picked alternative to carrying the charm. A Deep Sea
/// Connection member.
fn lodestone() -> RewardChoice {
    item_choice(
        "Lodestone",
        "+10 stability",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::Stability(10))],
            0,
            Some(Slot::Body),
            SetId::DeepSea,
        ),
    )
}

/// The magic item that purifies corruption while equipped — the save moment.
/// A ring: the "ring of purification" trope. The single member of the Era 6
/// Relics set: its save is its own power, no set bonus.
fn era_6_elixir() -> RewardChoice {
    item_choice(
        "Era 6 Elixir",
        "purifies corruption",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::Purify)],
            0,
            Some(Slot::Ring),
            SetId::Era6Relics,
        ),
    )
}

/// The roster's first carry item: slotless, folded as a carry aura. The
/// stability effect shifts the corruption line while packed, and the pack
/// contributes no loadout identity (design decision 6, `backpack`). A Deep
/// Sea Connection member — carried, so it never completes its set.
fn deep_sea_charm() -> RewardChoice {
    item_choice(
        "Deep Sea Charm",
        "+6 stability",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::Stability(6))],
            0,
            None,
            SetId::DeepSea,
        ),
    )
}

/// The destabilizing potency artifact, the Rare tier. The single member of
/// the Singularity set: its power is its own, no set bonus.
fn chaos_orb() -> RewardChoice {
    item_choice(
        "Chaos Orb",
        "+25% attack potency, destabilizing",
        Rarity::Rare,
        forged(
            ItemArchetype::Artifact,
            vec![effect(EffectKind::Potency(250))],
            30,
            Some(Slot::Hand),
            SetId::Singularity,
        ),
    )
}

/// The rift blade: a one-handed physical grant of a solar strike, sharper
/// than the Arcane Focus's. A Massive Rift member.
fn rift_edge() -> RewardChoice {
    item_choice(
        "Rift Edge",
        "grants a solar strike",
        Rarity::Common,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::GrantAttack(Attack {
                damage_type: DamageType::Solar,
                potency: 8,
            }))],
            0,
            Some(Slot::Hand),
            SetId::MassiveRift,
        ),
    )
}

/// The moon ring: a lunar strike from a ring slot, the Massive Rift set's
/// off-hand answer to the hand-slot focuses.
fn lunar_signet() -> RewardChoice {
    item_choice(
        "Lunar Signet",
        "grants a lunar strike",
        Rarity::Common,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::GrantAttack(Attack {
                damage_type: DamageType::Lunar,
                potency: 5,
            }))],
            0,
            Some(Slot::Ring),
            SetId::MassiveRift,
        ),
    )
}

/// The stronger hand-slot focus: the Massive Rift set's Uncommon solar
/// strike, out-scaling the Arcane Focus and the Rift Edge.
fn riftwrath_focus() -> RewardChoice {
    item_choice(
        "Riftwrath Focus",
        "grants a potent solar strike",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::GrantAttack(Attack {
                damage_type: DamageType::Solar,
                potency: 10,
            }))],
            0,
            Some(Slot::Hand),
            SetId::MassiveRift,
        ),
    )
}

/// The tide ring: explicit stability in a ring slot, the Deep Sea
/// Connection set's middle parameter (3/5/6/10).
fn tidebound_ring() -> RewardChoice {
    item_choice(
        "Tidebound Ring",
        "+5 stability",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::Stability(5))],
            0,
            Some(Slot::Ring),
            SetId::DeepSea,
        ),
    )
}

/// The cheapest carry aura: slotless stability for the pack, a Deep Sea
/// Connection member that never completes its set.
fn abyssal_charm() -> RewardChoice {
    item_choice(
        "Abyssal Charm",
        "+3 stability",
        Rarity::Common,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::Stability(3))],
            0,
            None,
            SetId::DeepSea,
        ),
    )
}

/// The body armor of the Petrificant Guard set: the cheapest physical
/// resistance, in the body slot.
fn petrified_plate() -> RewardChoice {
    item_choice(
        "Petrified Plate",
        "+2 physical resistance",
        Rarity::Common,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::Resistance {
                amount: 2,
                damage_type: DamageType::Physical,
            })],
            0,
            Some(Slot::Body),
            SetId::Petrificant,
        ),
    )
}

/// The ring of stone: physical resistance in a ring slot, the Petrificant
/// Guard set's paired-slot answer.
fn granite_signet() -> RewardChoice {
    item_choice(
        "Granite Signet",
        "+2 physical resistance",
        Rarity::Common,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::Resistance {
                amount: 2,
                damage_type: DamageType::Physical,
            })],
            0,
            Some(Slot::Ring),
            SetId::Petrificant,
        ),
    )
}

/// The carry aura of stone: slotless physical resistance, a Petrificant
/// Guard member that never completes its set.
fn stonebound_charm() -> RewardChoice {
    item_choice(
        "Stonebound Charm",
        "+3 physical resistance",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::Resistance {
                amount: 3,
                damage_type: DamageType::Physical,
            })],
            0,
            None,
            SetId::Petrificant,
        ),
    )
}

/// The stronger poison: one tick above the Venom Vial's, in a ring slot. A
/// Blightbound member.
fn blight_ring() -> RewardChoice {
    item_choice(
        "Blight Ring",
        "poisons the front enemy",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::ApplyPoison(PoisonStatus {
                damage_per_tick: balance::POISON_DAMAGE_PER_TICK + 1,
                rounds: balance::POISON_ROUNDS,
            }))],
            0,
            Some(Slot::Ring),
            SetId::Blightbound,
        ),
    )
}

/// The weaker poison: a tick below the Venom Vial's, as a carry aura. A
/// Blightbound member that never completes its set.
fn plaguecharm() -> RewardChoice {
    item_choice(
        "Plaguecharm",
        "poisons the front enemy",
        Rarity::Common,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::ApplyPoison(PoisonStatus {
                damage_per_tick: balance::POISON_DAMAGE_PER_TICK - 1,
                rounds: balance::POISON_ROUNDS,
            }))],
            0,
            None,
            SetId::Blightbound,
        ),
    )
}

// The content phase's first batch (`catalog-expansion`, design decision 8):
// six new sets, twenty-four items. Poison and shield effects are triggered,
// so those items live in equipped slots; carry items carry passive effects
// only (design decision 3).

/// The Cinderfall Edge: a one-handed physical grant of a solar strike, the
/// Cinderfall Pact set's Common hand-slot answer.
fn cinderfall_edge() -> RewardChoice {
    item_choice(
        "Cinderfall Edge",
        "grants a solar strike",
        Rarity::Common,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::GrantAttack(Attack {
                damage_type: DamageType::Solar,
                potency: 7,
            }))],
            0,
            Some(Slot::Hand),
            SetId::CinderfallPact,
        ),
    )
}

/// The Cindertouch Charm: the pure-solar aura — slotless potency for the
/// pack. A Cinderfall Pact member that never completes its set.
fn cindertouch_charm() -> RewardChoice {
    item_choice(
        "Cindertouch Charm",
        "+8% attack potency",
        Rarity::Common,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::Potency(80))],
            0,
            None,
            SetId::CinderfallPact,
        ),
    )
}

/// The Emberlash Focus: the set's Uncommon solar strike, sharper than the
/// Cinderfall Edge's. A Cinderfall Pact member.
fn emberlash_focus() -> RewardChoice {
    item_choice(
        "Emberlash Focus",
        "grants a solar strike",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::GrantAttack(Attack {
                damage_type: DamageType::Solar,
                potency: 9,
            }))],
            0,
            Some(Slot::Hand),
            SetId::CinderfallPact,
        ),
    )
}

/// The Emberwrath Sigil: explicit potency in the body slot, the Cinderfall
/// Pact set's mitigation-free capstone.
fn emberwrath_sigil() -> RewardChoice {
    item_choice(
        "Emberwrath Sigil",
        "+12% attack potency",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::Potency(120))],
            0,
            Some(Slot::Body),
            SetId::CinderfallPact,
        ),
    )
}

/// The Ashen Signet: the set's lightest solar strike, in a ring slot. A
/// Cinderfall Pact member.
fn ashen_signet() -> RewardChoice {
    item_choice(
        "Ashen Signet",
        "grants a solar strike",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::GrantAttack(Attack {
                damage_type: DamageType::Solar,
                potency: 5,
            }))],
            0,
            Some(Slot::Ring),
            SetId::CinderfallPact,
        ),
    )
}

/// The Moonveil Plate: the cheapest lunar resistance, in the body slot. A
/// Moonveil Wards member.
fn moonveil_plate() -> RewardChoice {
    item_choice(
        "Moonveil Plate",
        "+2 lunar resistance",
        Rarity::Common,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::Resistance {
                amount: 2,
                damage_type: DamageType::Lunar,
            })],
            0,
            Some(Slot::Body),
            SetId::MoonveilWards,
        ),
    )
}

/// The Veiled Signet: lunar resistance in a ring slot, the Moonveil Wards
/// set's paired-slot answer.
fn veiled_signet() -> RewardChoice {
    item_choice(
        "Veiled Signet",
        "+2 lunar resistance",
        Rarity::Common,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::Resistance {
                amount: 2,
                damage_type: DamageType::Lunar,
            })],
            0,
            Some(Slot::Ring),
            SetId::MoonveilWards,
        ),
    )
}

/// The Nightsky Helm: the catalog's first helmet item — lunar resistance
/// under the head. A Moonveil Wards member.
fn nightsky_helm() -> RewardChoice {
    item_choice(
        "Nightsky Helm",
        "+2 lunar resistance",
        Rarity::Common,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::Resistance {
                amount: 2,
                damage_type: DamageType::Lunar,
            })],
            0,
            Some(Slot::Helmet),
            SetId::MoonveilWards,
        ),
    )
}

/// The Umbral Wardstone: the strongest lunar resistance item, in the
/// necklace slot. A Moonveil Wards member.
fn umbral_wardstone() -> RewardChoice {
    item_choice(
        "Umbral Wardstone",
        "+3 lunar resistance",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::Resistance {
                amount: 3,
                damage_type: DamageType::Lunar,
            })],
            0,
            Some(Slot::Necklace),
            SetId::MoonveilWards,
        ),
    )
}

/// The Moonmist Charm: the lunar aura — slotless resistance for the pack. A
/// Moonveil Wards member that never completes its set.
fn moonmist_charm() -> RewardChoice {
    item_choice(
        "Moonmist Charm",
        "+1 lunar resistance",
        Rarity::Common,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::Resistance {
                amount: 1,
                damage_type: DamageType::Lunar,
            })],
            0,
            None,
            SetId::MoonveilWards,
        ),
    )
}

/// The Stillwater Signet: explicit stability in a ring slot, the Stillwater
/// Vigil set's middle parameter.
fn stillwater_signet() -> RewardChoice {
    item_choice(
        "Stillwater Signet",
        "+4 stability",
        Rarity::Common,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::Stability(4))],
            0,
            Some(Slot::Ring),
            SetId::StillwaterVigil,
        ),
    )
}

/// The Calmstone Boots: the catalog's first boots item — stability under the
/// feet. A Stillwater Vigil member.
fn calmstone_boots() -> RewardChoice {
    item_choice(
        "Calmstone Boots",
        "+3 stability",
        Rarity::Common,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::Stability(3))],
            0,
            Some(Slot::Boots),
            SetId::StillwaterVigil,
        ),
    )
}

/// The Vigil Plate: the set's strongest explicit stability, in the body
/// slot. A Stillwater Vigil member.
fn vigil_plate() -> RewardChoice {
    item_choice(
        "Vigil Plate",
        "+6 stability",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::Stability(6))],
            0,
            Some(Slot::Body),
            SetId::StillwaterVigil,
        ),
    )
}

/// The Purifying Locket: the set's second save — a purify beside the Era 6
/// Elixir's. A Stillwater Vigil member.
fn purifying_locket() -> RewardChoice {
    item_choice(
        "Purifying Locket",
        "purifies corruption",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::Purify)],
            0,
            Some(Slot::Necklace),
            SetId::StillwaterVigil,
        ),
    )
}

/// The Still Charm: the sustain aura — slotless stability for the pack. A
/// Stillwater Vigil member that never completes its set.
fn still_charm() -> RewardChoice {
    item_choice(
        "Still Charm",
        "+2 stability",
        Rarity::Common,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::Stability(2))],
            0,
            None,
            SetId::StillwaterVigil,
        ),
    )
}

/// The Adderfocus: the Venomsoak Regalia set's Common poison, one tick below
/// the Regal Venom's.
fn adderfocus() -> RewardChoice {
    item_choice(
        "Adderfocus",
        "poisons the front enemy",
        Rarity::Common,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::ApplyPoison(PoisonStatus {
                damage_per_tick: 2,
                rounds: 3,
            }))],
            0,
            Some(Slot::Hand),
            SetId::VenomsoakRegalia,
        ),
    )
}

/// The Regal Venom: the set's capstone poison — the strongest tick, the
/// longest rounds. A Venomsoak Regalia member.
fn regal_venom() -> RewardChoice {
    item_choice(
        "Regal Venom",
        "poisons the front enemy",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::ApplyPoison(PoisonStatus {
                damage_per_tick: 3,
                rounds: 4,
            }))],
            0,
            Some(Slot::Hand),
            SetId::VenomsoakRegalia,
        ),
    )
}

/// The Venomsoak Band: the heavy poison in a ring slot. A Venomsoak Regalia
/// member.
fn venomsoak_band() -> RewardChoice {
    item_choice(
        "Venomsoak Band",
        "poisons the front enemy",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::ApplyPoison(PoisonStatus {
                damage_per_tick: 3,
                rounds: 3,
            }))],
            0,
            Some(Slot::Ring),
            SetId::VenomsoakRegalia,
        ),
    )
}

/// The Toadstone Sigil: the long-rounds poison, a tick lighter than the
/// Regal Venom's. A Venomsoak Regalia member.
fn toadstone_sigil() -> RewardChoice {
    item_choice(
        "Toadstone Sigil",
        "poisons the front enemy",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::ApplyPoison(PoisonStatus {
                damage_per_tick: 2,
                rounds: 4,
            }))],
            0,
            Some(Slot::Body),
            SetId::VenomsoakRegalia,
        ),
    )
}

/// The Cinderward Signet: solar resistance in a ring slot, the Emberguard
/// Aegis set's paired-slot answer.
fn cinderward_signet() -> RewardChoice {
    item_choice(
        "Cinderward Signet",
        "+2 solar resistance",
        Rarity::Common,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::Resistance {
                amount: 2,
                damage_type: DamageType::Solar,
            })],
            0,
            Some(Slot::Ring),
            SetId::EmberguardAegis,
        ),
    )
}

/// The Emberward Charm: the solar aura — slotless resistance for the pack. An
/// Emberguard Aegis member that never completes its set.
fn emberward_charm() -> RewardChoice {
    item_choice(
        "Emberward Charm",
        "+1 solar resistance",
        Rarity::Common,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::Resistance {
                amount: 1,
                damage_type: DamageType::Solar,
            })],
            0,
            None,
            SetId::EmberguardAegis,
        ),
    )
}

/// The Emberguard Plate: the set's strongest solar resistance, in the body
/// slot. An Emberguard Aegis member.
fn emberguard_plate() -> RewardChoice {
    item_choice(
        "Emberguard Plate",
        "+2 solar resistance",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::Resistance {
                amount: 2,
                damage_type: DamageType::Solar,
            })],
            0,
            Some(Slot::Body),
            SetId::EmberguardAegis,
        ),
    )
}

/// The Aegis of Embers: the catalog's first shield rebuild — the set's
/// utility piece, equipped-only like all triggered effects. An Emberguard
/// Aegis member.
fn aegis_of_embers() -> RewardChoice {
    item_choice(
        "Aegis of Embers",
        "rebuilds the physical shield",
        Rarity::Uncommon,
        forged(
            ItemArchetype::Artifact,
            vec![effect(EffectKind::RebuildShield {
                amount: 4,
                which: ShieldKind::Physical,
            })],
            0,
            Some(Slot::Hand),
            SetId::EmberguardAegis,
        ),
    )
}

/// The Riftheart: the new Rare-tier single-item powerhouse — the second
/// super-rare beside the Chaos Orb. Its effects are the set: no set bonus,
/// the destabilizing energy modifier the price.
fn riftheart() -> RewardChoice {
    item_choice(
        "Riftheart",
        "+30% attack potency, destabilizing",
        Rarity::Rare,
        forged(
            ItemArchetype::Artifact,
            vec![effect(EffectKind::Potency(300))],
            40,
            Some(Slot::Hand),
            SetId::Riftheart,
        ),
    )
}

// The chance batch (`combat-rng`, design D10): one item per mechanic, so
// each mechanic is reachable in play. The values were placeholders — the
// balance lane owns the numbers — and each rides the Singularity
// single-item-set pattern: no set bonus, its power is its own. Craig's
// 2026-12-14 experiment moves the whole batch to the Rare tier only: the
// ordinary-wave pool stays byte-identical, so the early arc does not
// shift, and only milestone waves see the expanded pool. The final
// rarities and weights are the balance lane's: `balance-tuning` probed
// the Uncommon reachability move (design D2 knob 3) and reverted it — the
// ordinary-pool growth shifts the whole offer stream, and on seed 0x55 the
// shifted stream broke the run's attrition shape (D1). Rare-only stands.
// The combat chances were halved by the balance tuning (`balance-tuning`,
// design D2 knob 2 — Craig's "way too high" flag); Luck stays at 100‰
// because it feeds offer weights, not combat math.

/// The crit-chance blade: the physical hand-slot answer for a player shaping
/// their volley around crits.
fn wayfinders_edge() -> RewardChoice {
    item_choice(
        "Wayfinder's Edge",
        "+7.5% crit chance",
        Rarity::Rare,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::CritChance(75))],
            0,
            Some(Slot::Hand),
            SetId::Singularity,
        ),
    )
}

/// The crit-damage brand: the milestone-tier Rare grant that scales a
/// crit's power before mitigation.
fn sunforge_brand() -> RewardChoice {
    item_choice(
        "Sunforge Brand",
        "+15% crit damage",
        Rarity::Rare,
        forged(
            ItemArchetype::Magic,
            vec![effect(EffectKind::CritDamage(150))],
            0,
            Some(Slot::Hand),
            SetId::Singularity,
        ),
    )
}

/// The dodge cloak: the cheapest defensive chance, carried as an artifact
/// aura or worn in the body slot.
fn wispwind_cloak() -> RewardChoice {
    item_choice(
        "Wispwind Cloak",
        "+5% dodge",
        Rarity::Rare,
        forged(
            ItemArchetype::Artifact,
            vec![effect(EffectKind::Dodge(50))],
            0,
            Some(Slot::Body),
            SetId::Singularity,
        ),
    )
}

/// The stun maul: the physical hand-slot answer for a player shaping their
/// volley around stuns.
fn thunder_maul() -> RewardChoice {
    item_choice(
        "Thunder Maul",
        "+5% stun chance",
        Rarity::Rare,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::StunChance(50))],
            0,
            Some(Slot::Hand),
            SetId::Singularity,
        ),
    )
}

/// The counter buckler: answers landed strikes with the volley's first
/// attack.
fn thornbed_buckler() -> RewardChoice {
    item_choice(
        "Thornbed Buckler",
        "+5% counter chance",
        Rarity::Rare,
        forged(
            ItemArchetype::Physical,
            vec![effect(EffectKind::CounterChance(50))],
            0,
            Some(Slot::Hand),
            SetId::Singularity,
        ),
    )
}

/// The luck coin: the run layer's lever — its luck feeds offer generation,
/// shifting the milestone pool's Rare weight (design D8).
fn lunar_coin() -> RewardChoice {
    item_choice(
        "Lunar Coin",
        "+10% luck",
        Rarity::Rare,
        forged(
            ItemArchetype::Artifact,
            vec![effect(EffectKind::Luck(100))],
            0,
            Some(Slot::Necklace),
            SetId::Singularity,
        ),
    )
}

/// An unlocked era relic as a milestone offer: discovered at Rare tier, its
/// definition lives in [`crate::meta`] (name, blurb, item, shard cost).
fn relic_choice(relic: RelicId) -> RewardChoice {
    let definition = meta::relic_definition(relic);
    item_choice(
        definition.name,
        definition.blurb,
        Rarity::Rare,
        definition.item,
    )
}

/// A potion as an offer: its definition lives in [`crate::potions`] (name,
/// blurb, shard cost), and it rides the Common draw weight.
const fn potion_choice(potion: PotionId) -> RewardChoice {
    let definition = potions::potion_definition(potion);
    RewardChoice {
        blurb: definition.blurb,
        name: definition.name,
        rarity: Some(Rarity::Common),
        reward: RewardKind::Potion(potion),
    }
}

/// The potion offers joining the pool at Common weight (design decision 4,
/// `active-potion-use`): consumables widen the offer stream without touching
/// the item tiers' draw composition. Catalog order keeps the draw stable.
fn potion_entries() -> Vec<PoolEntry> {
    potions::ALL_POTIONS
        .into_iter()
        .map(|potion| entry(potion_choice(potion), balance::OFFER_WEIGHT_COMMON))
        .collect()
}

/// The awakened potency: the first catalog innate ability, and the fallback
/// when the draw cannot resolve (an empty catalog would make that possible
/// but never does).
pub(crate) const DAWNMARK: InnateAbility = InnateAbility {
    blurb: "+10% attack potency",
    name: "Dawnmark",
    potency_permilles: balance::INNATE_POTENCY_PERMILLES,
    stability: 0,
};

/// The awakened anchor: innate stability against the corruption line.
pub(crate) const STILLHEART: InnateAbility = InnateAbility {
    blurb: "+8 stability",
    name: "Stillheart",
    potency_permilles: 0,
    stability: balance::INNATE_STABILITY,
};

/// The awakened balance: half of each grant, the hybrid of the other two.
pub(crate) const EMBERSTONE: InnateAbility = InnateAbility {
    blurb: "+5% attack potency, +4 stability",
    name: "Emberstone",
    potency_permilles: balance::INNATE_POTENCY_PERMILLES / 2,
    stability: balance::INNATE_STABILITY / 2,
};

/// The innate ability catalog, drawn uniformly at innate milestones.
const INNATE_CATALOG: [InnateAbility; 3] = [DAWNMARK, STILLHEART, EMBERSTONE];

/// Builds an item offer.
const fn item_choice(
    name: &'static str,
    blurb: &'static str,
    rarity: Rarity,
    item: Item,
) -> RewardChoice {
    RewardChoice {
        blurb,
        name,
        rarity: Some(rarity),
        reward: RewardKind::Item(item),
    }
}

/// Builds a pool entry.
const fn entry(choice: RewardChoice, weight: i32) -> PoolEntry {
    PoolEntry { choice, weight }
}

/// Builds an item effect with no trigger gate (fires every round).
pub(crate) const fn effect(kind: EffectKind) -> ItemEffect {
    ItemEffect { kind, when: None }
}

/// Builds an item from its archetype, effects, energy modifier, slot
/// (`None` for a slotless carry item), and set membership. Crate-visible:
/// [`crate::meta`] forges the era relics on this same pattern.
pub(crate) const fn forged(
    archetype: ItemArchetype,
    effects: Vec<ItemEffect>,
    energy: i32,
    slot: Option<Slot>,
    set: SetId,
) -> Item {
    Item {
        archetype,
        condition: 100,
        effects,
        energy_modifier: energy,
        set,
        slot,
        two_handed: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::{DamageResponse, Resistances};
    use crate::components::{ItemArchetype, SetId};
    use crate::itemization;
    use crate::items;

    /// The tier an offer carries, for the tier assertions below.
    fn tier_of(offer: &RewardChoice) -> Option<Rarity> {
        offer.rarity
    }

    /// Whether the offer is an innate ability.
    fn is_innate(offer: &RewardChoice) -> bool {
        matches!(offer.reward, RewardKind::Innate(_))
    }

    /// The display names of an offer set.
    fn names(offers: &[RewardChoice]) -> Vec<&str> {
        offers.iter().map(|offer| offer.name).collect()
    }

    /// The committed pre-move stream baseline: the first eight draws of
    /// `Rng::new(offer_seed(0x55, wave))` for waves 1..10, captured before
    /// the `Rng` move (task 1.1, `combat-rng`). The pool is the offer
    /// stream's input, so the pool-growth batch (task 6.1) shifts the
    /// offered names by design — the raw stream is what the move had to
    /// preserve, and it is what this pin guards from then on.
    const BASELINE_STREAM: [[u64; 8]; 10] = [
        [
            1556_4542_4165_9471_9046,
            208_6907_9555_5411_7588,
            466_9686_3401_7768_6227,
            404_0327_7893_5316_6523,
            957_9318_0660_0767_3400,
            1065_4974_7538_3628_7628,
            1341_5690_6226_7911_9224,
            1417_8497_8509_5986_4659,
        ],
        [
            157_3244_5632_4826_4194,
            99_6712_8462_5948_5246,
            807_1024_7660_5953_9478,
            1329_2568_8127_6614_0964,
            268_6697_0226_3153_5651,
            1221_3174_2171_2728_7556,
            294_6909_3394_0537_7364,
            1229_4415_7544_9137_6297,
        ],
        [
            221_9533_1886_7285_2195,
            1444_3856_4072_0579_0187,
            807_3898_0585_6578_1938,
            1643_7207_6848_4092_6096,
            831_6314_2813_4328_6769,
            590_1446_8471_1992_1925,
            772_3000_9698_4545_3811,
            1634_6374_0803_3310_2288,
        ],
        [
            1336_2980_7060_1828_3049,
            324_1475_6618_6502_6353,
            1376_9592_0915_6312_4806,
            836_7707_0762_8939_6904,
            741_5870_7809_4206_5986,
            1589_0416_5297_9810_7884,
            1643_2064_7552_4615_6603,
            1209_3256_6970_3827_1861,
        ],
        [
            1776_2004_0043_5009_6130,
            148_8730_6588_2790_2365,
            401_1936_3343_2925_2529,
            442_4236_2944_9222_6413,
            995_7324_6331_4691_4131,
            1059_9264_9613_6397_5828,
            84_6763_8960_5172_1513,
            880_9797_8484_5188_1179,
        ],
        [
            1110_6022_6861_4771_2076,
            293_6068_3485_3125_4828,
            1348_2761_5462_8343_1587,
            810_4091_2496_5520_4097,
            916_5172_1432_7919_2012,
            628_3400_6708_9415_7784,
            1165_4170_5504_3179_7331,
            1704_6061_7431_3846_5710,
        ],
        [
            1792_8897_2060_6282_2617,
            64_0231_1474_0616_6151,
            1633_9665_1015_4812_4150,
            70_2951_9562_5454_8001,
            506_3404_7685_3308_4596,
            249_9670_9361_6209_9337,
            637_3032_8926_2213_4512,
            426_4030_2339_3191_1725,
        ],
        [
            1433_6665_1688_4571_8206,
            11_6856_6986_3531_3731,
            1413_3663_7251_6386_8252,
            448_9420_1537_5215_6243,
            448_7768_0193_2787_5624,
            1313_1823_1964_3767_1897,
            49_1039_9156_7562_5499,
            456_3893_0250_9325_1252,
        ],
        [
            406_3058_4292_5631_3795,
            1174_8497_0870_1278_7521,
            934_7016_7436_5217_2012,
            451_4054_8710_8846_4666,
            1106_3350_8598_6355_1267,
            1689_1592_9836_1511_1104,
            393_2006_9856_6141_0244,
            1514_5414_2209_6613_2088,
        ],
        [
            1833_0609_6808_3331_6128,
            44_2693_3328_9292_1422,
            721_7021_6996_8392_5588,
            1005_4443_1426_8929_3728,
            274_4275_2758_6642_3443,
            217_2381_8410_9918_5973,
            283_2466_4531_0245_7058,
            1491_7171_0195_2926_3074,
        ],
    ];

    #[test]
    fn the_move_preserved_the_offer_stream_bit_for_bit() {
        // The `Rng` move out of `reward.rs` changed nothing the offers see:
        // the per-wave stream replays the committed baseline draws exactly.
        for (offset, expected) in BASELINE_STREAM.into_iter().enumerate() {
            let wave = i32::try_from(offset + 1).unwrap_or_default();
            let mut rng = Rng::new(offer_seed(0x55, wave));
            for (draw, draw_expected) in expected.into_iter().enumerate() {
                assert_eq!(
                    rng.next_u64(),
                    draw_expected,
                    "wave {wave} draw {draw} drifted"
                );
            }
        }
    }

    #[test]
    fn luck_shifts_milestone_offers_and_leaves_ordinary_ones_alone() {
        // Design D8, `combat-rng`: stacked luck shifts the milestone pool's
        // Rare weight — across the seed sweep, a heavily stacked loadout
        // changes what milestones present — while ordinary waves offer no
        // Rare tier, so their offers are identical at any luck.
        let stacked = 10_000;
        let mut milestone_shifted = false;
        for seed in 0..100u64 {
            let plain = offer_rewards(seed, 5, &[], 0);
            let lucky = offer_rewards(seed, 5, &[], stacked);
            assert_eq!(offer_rewards(seed, 5, &[], stacked), lucky);
            milestone_shifted |= plain != lucky;
        }
        assert!(milestone_shifted, "luck never shifted a milestone offer");
        for seed in 0..100u64 {
            for wave in [1, 2, 3, 4] {
                assert_eq!(
                    offer_rewards(seed, wave, &[], 0),
                    offer_rewards(seed, wave, &[], stacked),
                    "wave {wave} seed {seed} drifted on an ordinary wave"
                );
            }
        }
    }

    #[test]
    fn the_same_seed_and_wave_always_yield_the_same_offers() {
        let first = offer_rewards(0x2026_1207, 4, &[], 0);
        let second = offer_rewards(0x2026_1207, 4, &[], 0);
        assert_eq!(names(&first), names(&second));
        assert_eq!(first, second);
    }

    #[test]
    fn offers_vary_across_waves_and_seeds() {
        // The same seed at different waves draws different offers.
        let wave_two = offer_rewards(0x2026_1207, 2, &[], 0);
        let wave_five = offer_rewards(0x2026_1207, 5, &[], 0);
        assert_ne!(names(&wave_two), names(&wave_five));
        // Different seeds at the same wave draw different offers (the odds
        // of a collision across a 100-seed sweep are negligible).
        let differing = (0..100u64)
            .any(|seed| offer_rewards(seed, 3, &[], 0) != offer_rewards(0x2026_1207, 3, &[], 0));
        assert!(differing);
    }

    #[test]
    fn an_offer_holds_exactly_three_distinct_options() {
        for seed in 0..40u64 {
            for wave in 1..=12 {
                let offers = offer_rewards(seed, wave, &[], 0);
                assert_eq!(offers.len(), 3);
                let distinct = names(&offers);
                let mut unique = distinct.clone();
                unique.sort_unstable();
                unique.dedup();
                assert_eq!(distinct.len(), unique.len(), "duplicate in {distinct:?}");
            }
        }
    }

    #[test]
    fn ordinary_waves_never_offer_the_rare_tier() {
        for seed in 0..40u64 {
            for wave in [1, 2, 3, 4, 6, 7, 8, 9, 11] {
                let offers = offer_rewards(seed, wave, &[], 0);
                assert!(
                    offers
                        .iter()
                        .all(|offer| tier_of(offer) != Some(Rarity::Rare)),
                    "wave {wave} seed {seed} offered a Rare item"
                );
            }
        }
    }

    #[test]
    fn milestone_waves_draw_the_fuller_pool() {
        // The Rare tier never shows at ordinary waves but does show at
        // milestones across the seed sweep.
        let mut rare_seen = false;
        for seed in 0..200u64 {
            let offers = offer_rewards(seed, 5, &[], 0);
            if offers
                .iter()
                .any(|offer| tier_of(offer) == Some(Rarity::Rare))
            {
                rare_seen = true;
                break;
            }
        }
        assert!(rare_seen, "no milestone wave ever offered a Rare item");
    }

    #[test]
    fn every_other_milestone_presents_an_innate_ability() {
        // Waves 10 and 20 present an innate ability at every seed; wave 5
        // and the ordinary waves never do.
        for seed in 0..40u64 {
            for wave in [10, 20] {
                let offers = offer_rewards(seed, wave, &[], 0);
                assert!(
                    offers.iter().any(is_innate),
                    "wave {wave} seed {seed} offered no innate ability"
                );
            }
            for wave in [5, 1, 2, 3, 4] {
                let offers = offer_rewards(seed, wave, &[], 0);
                assert!(
                    offers.iter().all(|offer| !is_innate(offer)),
                    "wave {wave} seed {seed} offered an innate outside its cadence"
                );
            }
        }
    }

    #[test]
    fn potions_join_the_offered_pool() {
        // Potions can appear in the seeded offers (design decision 4,
        // `active-potion-use`): across the seed sweep all three show up,
        // and the determinism guarantee holds over the widened pool — the
        // same seed, wave, and unlocks replay the same offers.
        let mut seen_healing = false;
        let mut seen_purifying = false;
        let mut seen_potency = false;
        for seed in 0..200u64 {
            for wave in 1..=9 {
                let offers = offer_rewards(seed, wave, &[], 0);
                assert_eq!(offer_rewards(seed, wave, &[], 0), offers);
                for offer in &offers {
                    let RewardKind::Potion(potion) = &offer.reward else {
                        continue;
                    };
                    match potion {
                        PotionId::Healing => seen_healing = true,
                        PotionId::Purifying => seen_purifying = true,
                        PotionId::Potency => seen_potency = true,
                    }
                }
            }
        }
        assert!(seen_healing, "no wave ever offered a healing potion");
        assert!(seen_purifying, "no wave ever offered a purifying potion");
        assert!(seen_potency, "no wave ever offered a potency potion");
    }

    #[test]
    fn the_innate_catalog_grants_match_the_balance_constants() {
        assert_eq!(
            innate_potency(&[DAWNMARK]),
            balance::INNATE_POTENCY_PERMILLES
        );
        assert_eq!(innate_stability(&[STILLHEART]), balance::INNATE_STABILITY);
        assert_eq!(innate_potency(&[]), 0);
        assert_eq!(innate_stability(&[]), 0);
        assert_eq!(
            innate_potency(&[DAWNMARK, STILLHEART]),
            balance::INNATE_POTENCY_PERMILLES
        );
        assert_eq!(
            innate_stability(&[DAWNMARK, STILLHEART]),
            balance::INNATE_STABILITY
        );
    }

    #[test]
    fn the_pool_holds_slotless_carry_items() {
        // The pack needs carry items or it never appears in the arc (design
        // decision 6, `backpack`): across the seed sweep, the catalog's
        // slotless members show up — and they are the only slotless offers.
        let carry_names = [
            "Abyssal Charm",
            "Deep Sea Charm",
            "Plaguecharm",
            "Stonebound Charm",
            "Cindertouch Charm",
            "Moonmist Charm",
            "Still Charm",
            "Emberward Charm",
        ];
        let mut seen_deep_sea_charm = false;
        for seed in 0..200u64 {
            for wave in 1..=9 {
                for offer in offer_rewards(seed, wave, &[], 0) {
                    let RewardKind::Item(item) = &offer.reward else {
                        continue;
                    };
                    if item.slot.is_none() {
                        assert!(
                            carry_names.contains(&offer.name),
                            "unexpected slotless offer {}",
                            offer.name
                        );
                        seen_deep_sea_charm |= offer.name == "Deep Sea Charm";
                    }
                }
            }
        }
        // The original carry item still shows up across the sweep.
        assert!(
            seen_deep_sea_charm,
            "no wave ever offered the Deep Sea Charm"
        );
    }

    /// The pool's item with the given name, if any.
    fn pool_item(name: &str) -> Option<Item> {
        offer_pool(true, &[], 0)
            .into_iter()
            .find(|entry| entry.choice.name == name)
            .and_then(|entry| match entry.choice.reward {
                RewardKind::Item(item) => Some(item),
                RewardKind::Innate(_) | RewardKind::Potion(_) => None,
            })
    }

    #[test]
    fn the_new_carry_auras_fold_while_packed() {
        // Design decision 3, `catalog-expansion`: the new carry items are
        // slotless auras with passive effects only — a carried triggered
        // effect would be inert in the pack — and each folds through the
        // shared folds the equipped items use.
        let cindertouch = pool_item("Cindertouch Charm").expect("in the pool");
        let still = pool_item("Still Charm").expect("in the pool");
        let moonmist = pool_item("Moonmist Charm").expect("in the pool");
        let emberward = pool_item("Emberward Charm").expect("in the pool");
        for item in [&cindertouch, &still, &moonmist, &emberward] {
            assert!(item.slot.is_none(), "carry item is slotless");
            assert!(
                item.effects
                    .iter()
                    .all(|effect| !effect.kind.is_triggered()),
                "carry auras carry passive effects only"
            );
        }
        // The potency aura rides the item potency fold...
        assert_eq!(items::potency_bonus(std::iter::once(&cindertouch)), 80);
        // ...the stability aura the pack's stability fold...
        assert_eq!(itemization::pack_stability(std::slice::from_ref(&still)), 2);
        // ...and the resistance auras the resistance profile, each on its
        // own damage type.
        let mut lunar = Resistances::neutral();
        items::apply_resistance(std::iter::once(&moonmist), &mut lunar);
        assert_eq!(
            lunar.response(DamageType::Lunar),
            DamageResponse::Resistant(1)
        );
        let mut solar = Resistances::neutral();
        items::apply_resistance(std::iter::once(&emberward), &mut solar);
        assert_eq!(
            solar.response(DamageType::Solar),
            DamageResponse::Resistant(1)
        );
    }

    #[test]
    fn the_pool_holds_the_full_catalog() {
        // Design decision 8, `catalog-expansion`: the items at ordinary
        // waves, the Rare-tier powerhouses joining at milestones, and the
        // three potions at Common weight (`active-potion-use`). Every
        // catalog item appears exactly once. The chance batch (`combat-rng`,
        // design D10) adds six more — Rare-only by Craig's 2026-12-14
        // experiment, re-confirmed by `balance-tuning`, so the ordinary
        // pool is the pre-change one.
        assert_eq!(offer_pool(false, &[], 0).len(), 43);
        let full = offer_pool(true, &[], 0);
        assert_eq!(full.len(), 51);
        let names: Vec<&str> = full.iter().map(|entry| entry.choice.name).collect();
        for name in [
            "Iron Sword",
            "Arcane Focus",
            "Rift Edge",
            "Lunar Signet",
            "Riftwrath Focus",
            "Deep Sea Charm",
            "Lodestone",
            "Tidebound Ring",
            "Abyssal Charm",
            "Wardstone",
            "Petrified Plate",
            "Granite Signet",
            "Stonebound Charm",
            "Venom Vial",
            "Blight Ring",
            "Plaguecharm",
            "Chaos Orb",
            "Era 6 Elixir",
            // The content phase's first batch.
            "Cinderfall Edge",
            "Cindertouch Charm",
            "Emberlash Focus",
            "Emberwrath Sigil",
            "Ashen Signet",
            "Moonveil Plate",
            "Veiled Signet",
            "Nightsky Helm",
            "Umbral Wardstone",
            "Moonmist Charm",
            "Vigil Plate",
            "Purifying Locket",
            "Stillwater Signet",
            "Calmstone Boots",
            "Still Charm",
            "Regal Venom",
            "Venomsoak Band",
            "Toadstone Sigil",
            "Adderfocus",
            "Emberguard Plate",
            "Aegis of Embers",
            "Cinderward Signet",
            "Emberward Charm",
            "Riftheart",
            // The chance batch.
            "Wayfinder's Edge",
            "Sunforge Brand",
            "Wispwind Cloak",
            "Thunder Maul",
            "Thornbed Buckler",
            "Lunar Coin",
        ] {
            assert!(names.contains(&name), "{name} missing from the pool");
        }
    }

    #[test]
    fn every_set_is_represented_in_the_pool() {
        // The pool's set membership matches the tables (tasks 1.2, 2.2):
        // five Massive Rift, four Deep Sea Connection, four Petrificant
        // Guard, three Blightbound, the two demo single-item sets, and the
        // first batch's five each for Cinderfall/Moonveil/Stillwater, four
        // each for Venomsoak/Emberguard, and one Riftheart.
        let full = offer_pool(true, &[], 0);
        let members = |set: SetId| {
            full.iter()
                .filter(|entry| {
                    matches!(&entry.choice.reward, RewardKind::Item(item) if item.set == set)
                })
                .count()
        };
        assert_eq!(members(SetId::MassiveRift), 5);
        assert_eq!(members(SetId::DeepSea), 4);
        assert_eq!(members(SetId::Petrificant), 4);
        assert_eq!(members(SetId::Blightbound), 3);
        // The chance batch rides the single-item-set pattern: six more
        // Singularity members whose power is their own.
        assert_eq!(members(SetId::Singularity), 7);
        assert_eq!(members(SetId::Era6Relics), 1);
        assert_eq!(members(SetId::CinderfallPact), 5);
        assert_eq!(members(SetId::MoonveilWards), 5);
        assert_eq!(members(SetId::StillwaterVigil), 5);
        assert_eq!(members(SetId::VenomsoakRegalia), 4);
        assert_eq!(members(SetId::EmberguardAegis), 4);
        assert_eq!(members(SetId::Riftheart), 1);
    }

    #[test]
    fn a_chosen_item_still_faces_the_weight_check() {
        // Picked items go through the same equip check drops always did:
        // the pool's items are ordinary `Item`s, so a loadout that cannot
        // hold them — over capacity — leaves them behind.
        let capacity_stability = 60; // capacity 16
        // Singularity never completes, so the fixture stays out of
        // set-bonus math; the test varies weight alone.
        let candidate = Item::new(
            0,
            ItemArchetype::Physical,
            SetId::Singularity,
            Some(Slot::Helmet),
        ); // weight 3
        assert!(itemization::can_equip(&[], &candidate, capacity_stability));
        // Five physical items in distinct slots weigh 15; the candidate in
        // the free helmet slot would push the loadout to 18, past capacity.
        let heavy = vec![
            Item::new(
                0,
                ItemArchetype::Physical,
                SetId::Singularity,
                Some(Slot::Body),
            ),
            Item::new(
                0,
                ItemArchetype::Physical,
                SetId::Singularity,
                Some(Slot::Boots),
            ),
            Item::new(
                0,
                ItemArchetype::Physical,
                SetId::Singularity,
                Some(Slot::Hand),
            ),
            Item::new(
                0,
                ItemArchetype::Physical,
                SetId::Singularity,
                Some(Slot::Ring),
            ),
            Item::new(
                0,
                ItemArchetype::Physical,
                SetId::Singularity,
                Some(Slot::Necklace),
            ),
        ];
        assert_eq!(
            itemization::equip_rejection(&heavy, &candidate, capacity_stability),
            Some(itemization::EquipRejection::Overweight)
        );
        assert!(!itemization::can_equip(
            &heavy,
            &candidate,
            capacity_stability
        ));
    }

    /// The display names of every relic, in canonical order.
    fn relic_names() -> Vec<&'static str> {
        meta::ALL_RELICS
            .iter()
            .map(|relic| meta::relic_definition(*relic).name)
            .collect()
    }

    #[test]
    fn locked_relics_are_never_offered() {
        // With an empty unlock set — a fresh save's first run — no wave ever
        // presents a relic, at any tier (design decision 10).
        let relics = relic_names();
        for seed in 0..100u64 {
            for wave in 1..=20 {
                for offer in offer_rewards(seed, wave, &[], 0) {
                    assert!(
                        !relics.contains(&offer.name),
                        "wave {wave} seed {seed} offered locked relic {}",
                        offer.name
                    );
                }
            }
        }
    }

    #[test]
    fn unlocked_relics_join_milestone_offers_at_the_rare_tier() {
        // Across the seed sweep at milestone waves, every unlocked relic
        // shows up — presented at Rare, the tier the discoveries ride.
        let all = &meta::ALL_RELICS;
        let mut seen: Vec<&'static str> = Vec::new();
        for seed in 0..300u64 {
            for wave in [5, 10, 15, 20] {
                for offer in offer_rewards(seed, wave, all, 0) {
                    if relic_names().contains(&offer.name) {
                        assert_eq!(
                            offer.rarity,
                            Some(Rarity::Rare),
                            "{} offered outside Rare",
                            offer.name
                        );
                        seen.push(offer.name);
                    }
                }
            }
        }
        for name in relic_names() {
            assert!(seen.contains(&name), "{name} never offered once unlocked");
        }
    }

    #[test]
    fn unlocked_relics_never_appear_outside_milestones() {
        // Relics join the *milestone* pool: ordinary waves never present
        // them, even fully unlocked.
        let all = &meta::ALL_RELICS;
        let relics = relic_names();
        for seed in 0..100u64 {
            for wave in [1, 2, 3, 4, 6, 7, 8, 9, 11] {
                for offer in offer_rewards(seed, wave, all, 0) {
                    assert!(
                        !relics.contains(&offer.name),
                        "wave {wave} seed {seed} offered relic {} outside a milestone",
                        offer.name
                    );
                }
            }
        }
    }

    #[test]
    fn the_same_seed_wave_and_unlocks_always_yield_the_same_offers() {
        // The determinism guarantee survives unlocks: the same triple
        // replays the same offers (design decision 10), and a different
        // unlock set can change them.
        let all = &meta::ALL_RELICS;
        for wave in [5, 10] {
            let first = offer_rewards(0x2026_1207, wave, all, 0);
            let second = offer_rewards(0x2026_1207, wave, all, 0);
            assert_eq!(first, second);
        }
        let differing = (0..100u64)
            .any(|seed| offer_rewards(seed, 5, &[], 0) != offer_rewards(seed, 5, all, 0));
        assert!(differing, "unlocks never changed the pool");
    }

    #[test]
    fn an_empty_unlock_set_leaves_the_base_pool_untouched() {
        // The committed arc's invariant: with no unlocks, the pool is
        // exactly the base pool at milestones, potions included. The
        // chance batch rides the Rare tier only, so the ordinary pool is
        // byte-identical to the pre-change one.
        assert_eq!(offer_pool(false, &[], 0).len(), 43);
        assert_eq!(offer_pool(true, &[], 0).len(), 51);
        assert_eq!(offer_pool(true, &meta::ALL_RELICS, 0).len(), 57);
    }

    #[test]
    fn the_chance_batch_is_reachable_at_the_milestone_tier_only() {
        // Craig's 2026-12-14 experiment: the whole batch rides the Rare
        // tier, so it surfaces at milestones across the seed sweep — and
        // never at an ordinary wave, whose pool is the pre-change one.
        // `balance-tuning` probed moving Wispwind Cloak to the Uncommon
        // tier (design D2 knob 3) and reverted it: the ordinary-pool growth
        // shifts the whole offer stream, and on seed 0x55 the shifted stream
        // broke the run's attrition shape (D1). The claim below is the
        // reverted placement, pinned as tightly as before.
        let names = [
            "Wayfinder's Edge",
            "Sunforge Brand",
            "Wispwind Cloak",
            "Thunder Maul",
            "Thornbed Buckler",
            "Lunar Coin",
        ];
        let mut seen = std::collections::HashSet::new();
        // A wide sweep: at Rare weight one point in a ~200-weight expanded
        // pool, a single item's per-seed chance is small, and reachability
        // is the claim under test.
        for seed in 0..1200u64 {
            for offer in offer_rewards(seed, 5, &[], 0) {
                if names.contains(&offer.name) {
                    assert_eq!(
                        offer.rarity,
                        Some(Rarity::Rare),
                        "{} offered outside Rare",
                        offer.name
                    );
                    seen.insert(offer.name);
                }
            }
            for wave in [1, 2, 3, 4, 6, 7, 8, 9] {
                for offer in offer_rewards(seed, wave, &[], 0) {
                    assert!(
                        !names.contains(&offer.name),
                        "{} offered at ordinary wave {wave}",
                        offer.name
                    );
                }
            }
        }
        for name in names {
            assert!(seen.contains(&name), "{name} never surfaced at a milestone");
        }
    }

    #[test]
    fn each_chance_item_folds_its_effect_end_to_end() {
        // The pool's chance items carry the effects the profile fold reads
        // (task 3.1's helper): each item's single effect lands on its slot.
        for (name, expected) in [
            ("Wayfinder's Edge", 75),
            ("Sunforge Brand", 150),
            ("Wispwind Cloak", 50),
            ("Thunder Maul", 50),
            ("Thornbed Buckler", 50),
            ("Lunar Coin", 100),
        ] {
            let item = pool_item(name).unwrap_or_else(|| panic!("{name} missing from the pool"));
            let profile = items::chances(std::iter::once(&item));
            let folded = match name {
                "Wayfinder's Edge" => profile.crit_chance,
                "Sunforge Brand" => profile.crit_damage,
                "Wispwind Cloak" => profile.dodge,
                "Thunder Maul" => profile.stun_chance,
                "Thornbed Buckler" => profile.counter_chance,
                "Lunar Coin" => profile.luck,
                other => panic!("{other} is not a chance item"),
            };
            assert_eq!(folded, expected, "{name} folded wrong");
            // And the item's effects are passive: nothing fires in the
            // item phase.
            assert!(
                item.effects
                    .iter()
                    .all(|effect| !effect.kind.is_triggered()),
                "{name} carries a triggered effect"
            );
        }
    }
}
