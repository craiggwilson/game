//! Post-victory reward choice: the seeded offer generator, the offer pool,
//! and innate abilities.
//!
//! A victory presents [`balance::REWARD_OFFER_COUNT`] distinct options —
//! pick 1-of-3 every wave. The offers come from the tiny seeded PRNG below,
//! the core's first randomness, confined to reward offers: [`offer_rewards`]
//! is a pure function of the run seed and the wave index, so the same seed
//! and wave always replay the same offers. Wave generation
//! ([`crate::wave`]) stays RNG-free.
//!
//! The pool is the eighteen catalog items — the roster's eight reassigned to
//! the demo sets plus ten new members (design decision 8, `item-sets`) —
//! mapped to rarity tiers: Common and Uncommon at ordinary waves, Rare
//! joining at milestones — plus innate abilities, permanent grants presented
//! at every other milestone. Several catalog items are slotless: they carry
//! in the backpack and fold their effects as an aura (see
//! [`crate::components::Backpack`]). An innate ability is not an item: it
//! occupies no weight, has no condition, and never degrades; it folds into
//! the same potency and stability aggregation points items use (see
//! [`crate::battle`] and [`crate::itemization`]).

use crate::balance;
use crate::battle::{Attack, DamageType, PoisonStatus};
use crate::components::{Item, ItemArchetype, SetId, Slot};
use crate::items::{EffectKind, ItemEffect};

/// The splitmix64 golden-ratio constant: advances the PRNG state and seeds
/// the per-wave offer seed.
const SPLITMIX_GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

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
}

/// A tiny deterministic PRNG (a splitmix64 stream) — the core's first
/// randomness, confined to reward offers.
///
/// Not cryptographic and not for gameplay simulation: it exists so offer
/// generation stays a pure, reproducible function of the run seed without
/// pulling in a dependency. A future swap to a seeded `rand` crate absorbs
/// into the same pure-function shape.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    /// Creates a stream from `seed`. A zero seed is kicked off with the
    /// golden-ratio constant so the stream never stalls at zero.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self(if seed == 0 { SPLITMIX_GOLDEN } else { seed })
    }

    /// The next value in the stream.
    pub const fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(SPLITMIX_GOLDEN);
        mix64(self.0)
    }

    /// A value in `0..bound`, or zero for a zero bound.
    ///
    /// The modulo bias is negligible at offer-pool sizes. The `try_from`
    /// guards 32-bit platforms, where a full `u64` would not fit a `usize`;
    /// the fallback keeps the draw in range there rather than panicking.
    pub fn below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        usize::try_from(self.next_u64()).unwrap_or_default() % bound
    }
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
/// Pure and deterministic: the same run seed and wave always produce the
/// same options, and every offer holds exactly [`balance::REWARD_OFFER_COUNT`]
/// distinct options. Ordinary waves draw from the Common and Uncommon tiers;
/// milestone waves draw the fuller pool including Rare; every other milestone
/// (waves 10, 20, ...) also presents an innate ability. Offers may repeat
/// items the player already carries — distinctness is only within an offer.
#[must_use]
pub fn offer_rewards(run_seed: u64, wave_index: i32) -> Vec<RewardChoice> {
    let mut rng = Rng::new(offer_seed(run_seed, wave_index));
    let mut choices = Vec::new();
    if offers_innate(wave_index) {
        choices.push(innate_choice(&mut rng));
    }
    let pool = offer_pool(is_milestone(wave_index));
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
    mix64(run_seed ^ wave.wrapping_mul(SPLITMIX_GOLDEN))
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
/// Rare tier joining at milestones. Eighteen catalog items in all (design
/// decision 10, `item-sets`): offers stay purely random, so the pool growth
/// shifts the draw composition.
fn offer_pool(milestone: bool) -> Vec<PoolEntry> {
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
        entry(wardstone(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(lodestone(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(tidebound_ring(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(stonebound_charm(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(blight_ring(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(era_6_elixir(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(deep_sea_charm(), balance::OFFER_WEIGHT_UNCOMMON),
        entry(riftwrath_focus(), balance::OFFER_WEIGHT_UNCOMMON),
    ];
    if milestone {
        entries.push(entry(chaos_orb(), balance::OFFER_WEIGHT_RARE));
    }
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

/// The awakened potency: the first catalog innate ability, and the fallback
/// when the draw cannot resolve (an empty catalog would make that possible
/// but never does).
const DAWNMARK: InnateAbility = InnateAbility {
    blurb: "+10% attack potency",
    name: "Dawnmark",
    potency_permilles: balance::INNATE_POTENCY_PERMILLES,
    stability: 0,
};

/// The awakened anchor: innate stability against the corruption line.
const STILLHEART: InnateAbility = InnateAbility {
    blurb: "+8 stability",
    name: "Stillheart",
    potency_permilles: 0,
    stability: balance::INNATE_STABILITY,
};

/// The awakened balance: half of each grant, the hybrid of the other two.
const EMBERSTONE: InnateAbility = InnateAbility {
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
const fn effect(kind: EffectKind) -> ItemEffect {
    ItemEffect { kind, when: None }
}

/// Builds an item from its archetype, effects, energy modifier, slot
/// (`None` for a slotless carry item), and set membership.
const fn forged(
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

/// The splitmix64 finalizer: avalanches every input bit into every output
/// bit, so nearby seeds draw from unrelated parts of the stream.
const fn mix64(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::{ItemArchetype, SetId};
    use crate::itemization;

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

    #[test]
    fn the_prng_stream_is_deterministic_and_in_range() {
        let mut first = Rng::new(42);
        let mut second = Rng::new(42);
        assert_eq!(first.next_u64(), second.next_u64());
        assert_eq!(first.next_u64(), second.next_u64());
        // Different seeds draw from unrelated streams.
        assert_ne!(Rng::new(1).next_u64(), Rng::new(2).next_u64());
        // A zero seed kicks off rather than stalling.
        let mut zeroed = Rng::new(0);
        assert_ne!(zeroed.next_u64(), zeroed.next_u64());
        // Draws stay inside the bound, including the zero edge.
        let mut rng = Rng::new(7);
        for bound in 1..=8 {
            assert!(rng.below(bound) < bound);
        }
        assert_eq!(rng.below(0), 0);
    }

    #[test]
    fn the_same_seed_and_wave_always_yield_the_same_offers() {
        let first = offer_rewards(0x2026_1207, 4);
        let second = offer_rewards(0x2026_1207, 4);
        assert_eq!(names(&first), names(&second));
        assert_eq!(first, second);
    }

    #[test]
    fn offers_vary_across_waves_and_seeds() {
        // The same seed at different waves draws different offers.
        let wave_two = offer_rewards(0x2026_1207, 2);
        let wave_five = offer_rewards(0x2026_1207, 5);
        assert_ne!(names(&wave_two), names(&wave_five));
        // Different seeds at the same wave draw different offers (the odds
        // of a collision across a 100-seed sweep are negligible).
        let differing =
            (0..100u64).any(|seed| offer_rewards(seed, 3) != offer_rewards(0x2026_1207, 3));
        assert!(differing);
    }

    #[test]
    fn an_offer_holds_exactly_three_distinct_options() {
        for seed in 0..40u64 {
            for wave in 1..=12 {
                let offers = offer_rewards(seed, wave);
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
                let offers = offer_rewards(seed, wave);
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
            let offers = offer_rewards(seed, 5);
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
                let offers = offer_rewards(seed, wave);
                assert!(
                    offers.iter().any(is_innate),
                    "wave {wave} seed {seed} offered no innate ability"
                );
            }
            for wave in [5, 1, 2, 3, 4] {
                let offers = offer_rewards(seed, wave);
                assert!(
                    offers.iter().all(|offer| !is_innate(offer)),
                    "wave {wave} seed {seed} offered an innate outside its cadence"
                );
            }
        }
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
        ];
        let mut seen_deep_sea_charm = false;
        for seed in 0..200u64 {
            for wave in 1..=9 {
                for offer in offer_rewards(seed, wave) {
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

    #[test]
    fn the_pool_holds_the_full_catalog() {
        // Design decision 8's table, `item-sets`: seventeen items at ordinary
        // waves, the Rare-tier Chaos Orb joining at milestones. Every
        // catalog item appears exactly once, each with its set (task 1.4).
        assert_eq!(offer_pool(false).len(), 17);
        let full = offer_pool(true);
        assert_eq!(full.len(), 18);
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
        ] {
            assert!(names.contains(&name), "{name} missing from the pool");
        }
        // ...and the membership matches the table: five Massive Rift, four
        // Deep Sea Connection, four Petrificant Guard, three Blightbound,
        // and the two single-item sets.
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
        assert_eq!(members(SetId::Singularity), 1);
        assert_eq!(members(SetId::Era6Relics), 1);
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
}
