//! The presentation-layer catalog: the stable ids, display names, and
//! blurbs the HTML prototype's snapshot needs.
//!
//! The core's [`game::components::Item`] carries no identity of its own —
//! no id, name, or blurb — and the core catalog knows only the sets. The
//! UI-facing snapshot resolves those from this table, which mirrors the
//! offer pool's item rows ([`game::reward`]) one for one: the id is the
//! stable key the JS engine's catalog uses, and the row's `item` is forged
//! exactly as the core forges it, so a carried item resolves back to its
//! identity by structural match (condition excluded — degradation changes
//! condition, never identity).
//!
//! The table must grow with the core catalog: a core item that has no row
//! here snapshots with an empty id and a placeholder name (never a panic).

use std::sync::OnceLock;

use game::battle::{Attack, DamageType, PoisonStatus};
use game::catalog;
use game::components::{Item, ItemArchetype, SetId, Slot};
use game::items::{EffectKind, ItemEffect, ShieldKind};
use serde_json::{json, Value};

/// One catalog row: the stable id the UI keys items by, the display name
/// and blurb resolved at snapshot time, and the core `Item` the offer pool
/// forges for it.
pub struct Entry {
    /// The stable catalog id (the JS engine's catalog key).
    pub id: &'static str,
    /// The display name.
    pub name: &'static str,
    /// The one-line description.
    pub blurb: &'static str,
    /// The catalog rarity tier (the reward cards' gray/blue/gold palette).
    pub rarity: &'static str,
    /// The core item row, forged exactly as [`game::reward`] forges it.
    pub item: Item,
}

/// Every catalog row, in the offer pool's canonical order.
///
/// Built once on first use; the table is static data, so the laziness is
/// only to keep the wasm startup off the critical path.
pub fn all() -> &'static [Entry] {
    static CATALOG: OnceLock<Vec<Entry>> = OnceLock::new();
    CATALOG.get_or_init(build).as_slice()
}

/// Resolves the catalog row whose item matches `item`.
///
/// The match ignores condition (degradation never changes identity) and
/// takes the first row on a hypothetical duplicate. `None` when the core
/// offers an item this table has no row for — the snapshot falls back to a
/// placeholder rather than panicking, and the table grows with the core.
pub fn lookup(item: &Item) -> Option<&'static Entry> {
    all().iter().find(|entry| same_identity(&entry.item, item))
}

/// Whether two items are the same catalog row: every field except
/// condition, which degradation changes without changing identity.
fn same_identity(candidate: &Item, item: &Item) -> bool {
    candidate.archetype == item.archetype
        && candidate.effects == item.effects
        && candidate.energy_modifier == item.energy_modifier
        && candidate.set == item.set
        && candidate.slot == item.slot
        && candidate.two_handed == item.two_handed
}

/// The stable id string of a set: the JS catalog's key.
pub const fn set_id(set: SetId) -> &'static str {
    match set {
        SetId::Blightbound => "blightbound",
        SetId::CinderfallPact => "cinderfallPact",
        SetId::DeepSea => "deepSea",
        SetId::EmberguardAegis => "emberguardAegis",
        SetId::Era1Keystone => "era1Keystone",
        SetId::Era4Fang => "era4Fang",
        SetId::Era6Relics => "era6Relics",
        SetId::Era6Remedy => "era6Remedy",
        SetId::Era7Sunfire => "era7Sunfire",
        SetId::Era8Tideheart => "era8Tideheart",
        SetId::Era9Moonglass => "era9Moonglass",
        SetId::MassiveRift => "massiveRift",
        SetId::MoonveilWards => "moonveilWards",
        SetId::Petrificant => "petrificant",
        SetId::Riftheart => "riftheart",
        SetId::Singularity => "singularity",
        SetId::StillwaterVigil => "stillwaterVigil",
        SetId::VenomsoakRegalia => "venomsoakRegalia",
    }
}

/// The bonus's snapshot strings: the bonus kind's name and the formatted
/// blurb (null for a single-item set's absent bonus). Shared by the set
/// snapshot and the set progress rows so the strings never diverge.
pub fn bonus_strings(bonus: Option<game::catalog::SetBonus>) -> (Option<&'static str>, Option<String>) {
    match bonus {
        Some(game::catalog::SetBonus::Potency(amount)) => {
            (Some("potency"), Some(format!("+{amount}‰ potency")))
        }
        Some(game::catalog::SetBonus::Stability(amount)) => {
            (Some("stability"), Some(format!("+{amount} stability")))
        }
        Some(game::catalog::SetBonus::Resistance {
            amount,
            damage_type,
        }) => (
            Some("resistance"),
            Some(format!(
                "+{amount} {} resistance",
                damage_type_str(damage_type)
            )),
        ),
        None => (None, None),
    }
}

/// The snapshot's set object: id, name, threshold, and the bonus's name and
/// blurb (null for a single-item set's absent bonus).
pub fn set_snapshot(set: SetId) -> Value {
    let definition = catalog::definition(set);
    let (bonus_name, bonus_blurb) = bonus_strings(definition.bonus);
    json!({
        "bonusBlurb": bonus_blurb.map_or(Value::Null, Value::from),
        "bonusName": bonus_name.map_or(Value::Null, Value::from),
        "id": set_id(set),
        "name": definition.name,
        "threshold": definition.threshold,
    })
}

/// The archetype's snapshot string.
pub const fn archetype_str(archetype: ItemArchetype) -> &'static str {
    match archetype {
        ItemArchetype::Physical => "physical",
        ItemArchetype::Magic => "magic",
        ItemArchetype::Artifact => "artifact",
    }
}

/// The slot's snapshot string (null for a slotless carry item).
pub const fn slot_str(slot: Slot) -> &'static str {
    match slot {
        Slot::Body => "body",
        Slot::Boots => "boots",
        Slot::Hand => "hand",
        Slot::Helmet => "helmet",
        Slot::Necklace => "necklace",
        Slot::Ring => "ring",
    }
}

/// The damage type's snapshot string.
pub const fn damage_type_str(damage_type: DamageType) -> &'static str {
    match damage_type {
        DamageType::Lunar => "lunar",
        DamageType::Physical => "physical",
        DamageType::Poison => "poison",
        DamageType::Solar => "solar",
    }
}

/// The slot's display name, capitalized as the manage lists show it.
pub const fn slot_display(slot: Slot) -> &'static str {
    match slot {
        Slot::Body => "Body",
        Slot::Boots => "Boots",
        Slot::Hand => "Hand",
        Slot::Helmet => "Helmet",
        Slot::Necklace => "Necklace",
        Slot::Ring => "Ring",
    }
}

/// Forges a catalog row's item: the same construction [`game::reward`]
/// uses, so the structural match against a carried item holds.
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

/// Marks a forged item two-handed (the iron sword's classic big blade).
fn two_handed(item: Item) -> Item {
    Item {
        two_handed: true,
        ..item
    }
}

/// An ungated effect (the catalog's effects carry no condition gate).
const fn effect(kind: EffectKind) -> ItemEffect {
    ItemEffect { kind, when: None }
}

/// A solar strike grant.
const fn solar(potency: i32) -> EffectKind {
    EffectKind::GrantAttack(Attack {
        damage_type: DamageType::Solar,
        potency,
    })
}

/// A lunar strike grant.
const fn lunar(potency: i32) -> EffectKind {
    EffectKind::GrantAttack(Attack {
        damage_type: DamageType::Lunar,
        potency,
    })
}

/// A poison application.
const fn poison(damage_per_tick: i32, rounds: u32) -> EffectKind {
    EffectKind::ApplyPoison(PoisonStatus {
        damage_per_tick,
        rounds,
    })
}

/// A flat resistance bonus.
const fn resist(amount: i32, damage_type: DamageType) -> EffectKind {
    EffectKind::Resistance {
        amount,
        damage_type,
    }
}

/// A shield rebuild.
const fn rebuild(amount: i32, which: ShieldKind) -> EffectKind {
    EffectKind::RebuildShield { amount, which }
}

/// The table's 48 rows, transcribed from [`game::reward`]'s pool in its
/// canonical order. Every row matches the core's forged item exactly — the
/// match is structural, so a drift in either direction fails loudly in the
/// wasm test page's cross-check rather than silently mislabeling.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive static data table; splitting it would scatter the rows"
)]
fn build() -> Vec<Entry> {
    vec![
        row(
            "iron-sword",
            "Iron Sword",
            "+15% attack potency",
            "common",
            two_handed(forged(
                ItemArchetype::Physical,
                vec![effect(EffectKind::Potency(150))],
                0,
                Some(Slot::Hand),
                SetId::MassiveRift,
            )),
        ),
        row(
            "arcane-focus",
            "Arcane Focus",
            "grants a solar strike",
            "common",
            forged(
                ItemArchetype::Magic,
                vec![effect(solar(6))],
                20,
                Some(Slot::Hand),
                SetId::MassiveRift,
            ),
        ),
        row(
            "rift-edge",
            "Rift Edge",
            "grants a solar strike",
            "common",
            forged(
                ItemArchetype::Physical,
                vec![effect(solar(8))],
                0,
                Some(Slot::Hand),
                SetId::MassiveRift,
            ),
        ),
        row(
            "lunar-signet",
            "Lunar Signet",
            "grants a lunar strike",
            "common",
            forged(
                ItemArchetype::Magic,
                vec![effect(lunar(5))],
                0,
                Some(Slot::Ring),
                SetId::MassiveRift,
            ),
        ),
        row(
            "venom-vial",
            "Venom Vial",
            "poisons the front enemy",
            "common",
            forged(
                ItemArchetype::Magic,
                vec![effect(poison(2, 3))],
                0,
                Some(Slot::Hand),
                SetId::Blightbound,
            ),
        ),
        row(
            "abyssal-charm",
            "Abyssal Charm",
            "+3 stability",
            "common",
            forged(
                ItemArchetype::Magic,
                vec![effect(EffectKind::Stability(3))],
                0,
                None,
                SetId::DeepSea,
            ),
        ),
        row(
            "petrified-plate",
            "Petrified Plate",
            "+2 physical resistance",
            "common",
            forged(
                ItemArchetype::Physical,
                vec![effect(resist(2, DamageType::Physical))],
                0,
                Some(Slot::Body),
                SetId::Petrificant,
            ),
        ),
        row(
            "granite-signet",
            "Granite Signet",
            "+2 physical resistance",
            "common",
            forged(
                ItemArchetype::Physical,
                vec![effect(resist(2, DamageType::Physical))],
                0,
                Some(Slot::Ring),
                SetId::Petrificant,
            ),
        ),
        row(
            "plaguecharm",
            "Plaguecharm",
            "poisons the front enemy",
            "common",
            forged(
                ItemArchetype::Magic,
                vec![effect(poison(1, 3))],
                0,
                None,
                SetId::Blightbound,
            ),
        ),
        row(
            "cinderfall-edge",
            "Cinderfall Edge",
            "grants a solar strike",
            "common",
            forged(
                ItemArchetype::Physical,
                vec![effect(solar(7))],
                0,
                Some(Slot::Hand),
                SetId::CinderfallPact,
            ),
        ),
        row(
            "cindertouch-charm",
            "Cindertouch Charm",
            "+8% attack potency",
            "common",
            forged(
                ItemArchetype::Magic,
                vec![effect(EffectKind::Potency(80))],
                0,
                None,
                SetId::CinderfallPact,
            ),
        ),
        row(
            "moonveil-plate",
            "Moonveil Plate",
            "+2 lunar resistance",
            "common",
            forged(
                ItemArchetype::Physical,
                vec![effect(resist(2, DamageType::Lunar))],
                0,
                Some(Slot::Body),
                SetId::MoonveilWards,
            ),
        ),
        row(
            "veiled-signet",
            "Veiled Signet",
            "+2 lunar resistance",
            "common",
            forged(
                ItemArchetype::Physical,
                vec![effect(resist(2, DamageType::Lunar))],
                0,
                Some(Slot::Ring),
                SetId::MoonveilWards,
            ),
        ),
        row(
            "nightsky-helm",
            "Nightsky Helm",
            "+2 lunar resistance",
            "common",
            forged(
                ItemArchetype::Physical,
                vec![effect(resist(2, DamageType::Lunar))],
                0,
                Some(Slot::Helmet),
                SetId::MoonveilWards,
            ),
        ),
        row(
            "moonmist-charm",
            "Moonmist Charm",
            "+1 lunar resistance",
            "common",
            forged(
                ItemArchetype::Magic,
                vec![effect(resist(1, DamageType::Lunar))],
                0,
                None,
                SetId::MoonveilWards,
            ),
        ),
        row(
            "stillwater-signet",
            "Stillwater Signet",
            "+4 stability",
            "common",
            forged(
                ItemArchetype::Magic,
                vec![effect(EffectKind::Stability(4))],
                0,
                Some(Slot::Ring),
                SetId::StillwaterVigil,
            ),
        ),
        row(
            "calmstone-boots",
            "Calmstone Boots",
            "+3 stability",
            "common",
            forged(
                ItemArchetype::Physical,
                vec![effect(EffectKind::Stability(3))],
                0,
                Some(Slot::Boots),
                SetId::StillwaterVigil,
            ),
        ),
        row(
            "still-charm",
            "Still Charm",
            "+2 stability",
            "common",
            forged(
                ItemArchetype::Magic,
                vec![effect(EffectKind::Stability(2))],
                0,
                None,
                SetId::StillwaterVigil,
            ),
        ),
        row(
            "adderfocus",
            "Adderfocus",
            "poisons the front enemy",
            "common",
            forged(
                ItemArchetype::Magic,
                vec![effect(poison(2, 3))],
                0,
                Some(Slot::Hand),
                SetId::VenomsoakRegalia,
            ),
        ),
        row(
            "cinderward-signet",
            "Cinderward Signet",
            "+2 solar resistance",
            "common",
            forged(
                ItemArchetype::Physical,
                vec![effect(resist(2, DamageType::Solar))],
                0,
                Some(Slot::Ring),
                SetId::EmberguardAegis,
            ),
        ),
        row(
            "emberward-charm",
            "Emberward Charm",
            "+1 solar resistance",
            "common",
            forged(
                ItemArchetype::Magic,
                vec![effect(resist(1, DamageType::Solar))],
                0,
                None,
                SetId::EmberguardAegis,
            ),
        ),
        row(
            "wardstone",
            "Wardstone",
            "+3 physical resistance",
            "uncommon",
            forged(
                ItemArchetype::Physical,
                vec![effect(resist(3, DamageType::Physical))],
                0,
                Some(Slot::Necklace),
                SetId::Petrificant,
            ),
        ),
        row(
            "lodestone",
            "Lodestone",
            "+10 stability",
            "uncommon",
            forged(
                ItemArchetype::Physical,
                vec![effect(EffectKind::Stability(10))],
                0,
                Some(Slot::Body),
                SetId::DeepSea,
            ),
        ),
        row(
            "tidebound-ring",
            "Tidebound Ring",
            "+5 stability",
            "uncommon",
            forged(
                ItemArchetype::Magic,
                vec![effect(EffectKind::Stability(5))],
                0,
                Some(Slot::Ring),
                SetId::DeepSea,
            ),
        ),
        row(
            "stonebound-charm",
            "Stonebound Charm",
            "+3 physical resistance",
            "uncommon",
            forged(
                ItemArchetype::Physical,
                vec![effect(resist(3, DamageType::Physical))],
                0,
                None,
                SetId::Petrificant,
            ),
        ),
        row(
            "blight-ring",
            "Blight Ring",
            "poisons the front enemy",
            "uncommon",
            forged(
                ItemArchetype::Magic,
                vec![effect(poison(3, 3))],
                0,
                Some(Slot::Ring),
                SetId::Blightbound,
            ),
        ),
        row(
            "era-6-elixir",
            "Era 6 Elixir",
            "purifies corruption",
            "uncommon",
            forged(
                ItemArchetype::Magic,
                vec![effect(EffectKind::Purify)],
                0,
                Some(Slot::Ring),
                SetId::Era6Relics,
            ),
        ),
        row(
            "deep-sea-charm",
            "Deep Sea Charm",
            "+6 stability",
            "uncommon",
            forged(
                ItemArchetype::Magic,
                vec![effect(EffectKind::Stability(6))],
                0,
                None,
                SetId::DeepSea,
            ),
        ),
        row(
            "riftwrath-focus",
            "Riftwrath Focus",
            "grants a potent solar strike",
            "uncommon",
            forged(
                ItemArchetype::Magic,
                vec![effect(solar(10))],
                0,
                Some(Slot::Hand),
                SetId::MassiveRift,
            ),
        ),
        row(
            "emberlash-focus",
            "Emberlash Focus",
            "grants a solar strike",
            "uncommon",
            forged(
                ItemArchetype::Magic,
                vec![effect(solar(9))],
                0,
                Some(Slot::Hand),
                SetId::CinderfallPact,
            ),
        ),
        row(
            "emberwrath-sigil",
            "Emberwrath Sigil",
            "+12% attack potency",
            "uncommon",
            forged(
                ItemArchetype::Magic,
                vec![effect(EffectKind::Potency(120))],
                0,
                Some(Slot::Body),
                SetId::CinderfallPact,
            ),
        ),
        row(
            "ashen-signet",
            "Ashen Signet",
            "grants a solar strike",
            "uncommon",
            forged(
                ItemArchetype::Magic,
                vec![effect(solar(5))],
                0,
                Some(Slot::Ring),
                SetId::CinderfallPact,
            ),
        ),
        row(
            "umbral-wardstone",
            "Umbral Wardstone",
            "+3 lunar resistance",
            "uncommon",
            forged(
                ItemArchetype::Physical,
                vec![effect(resist(3, DamageType::Lunar))],
                0,
                Some(Slot::Necklace),
                SetId::MoonveilWards,
            ),
        ),
        row(
            "vigil-plate",
            "Vigil Plate",
            "+6 stability",
            "uncommon",
            forged(
                ItemArchetype::Physical,
                vec![effect(EffectKind::Stability(6))],
                0,
                Some(Slot::Body),
                SetId::StillwaterVigil,
            ),
        ),
        row(
            "purifying-locket",
            "Purifying Locket",
            "purifies corruption",
            "uncommon",
            forged(
                ItemArchetype::Magic,
                vec![effect(EffectKind::Purify)],
                0,
                Some(Slot::Necklace),
                SetId::StillwaterVigil,
            ),
        ),
        row(
            "regal-venom",
            "Regal Venom",
            "poisons the front enemy",
            "uncommon",
            forged(
                ItemArchetype::Magic,
                vec![effect(poison(3, 4))],
                0,
                Some(Slot::Hand),
                SetId::VenomsoakRegalia,
            ),
        ),
        row(
            "venomsoak-band",
            "Venomsoak Band",
            "poisons the front enemy",
            "uncommon",
            forged(
                ItemArchetype::Magic,
                vec![effect(poison(3, 3))],
                0,
                Some(Slot::Ring),
                SetId::VenomsoakRegalia,
            ),
        ),
        row(
            "toadstone-sigil",
            "Toadstone Sigil",
            "poisons the front enemy",
            "uncommon",
            forged(
                ItemArchetype::Magic,
                vec![effect(poison(2, 4))],
                0,
                Some(Slot::Body),
                SetId::VenomsoakRegalia,
            ),
        ),
        row(
            "emberguard-plate",
            "Emberguard Plate",
            "+2 solar resistance",
            "uncommon",
            forged(
                ItemArchetype::Physical,
                vec![effect(resist(2, DamageType::Solar))],
                0,
                Some(Slot::Body),
                SetId::EmberguardAegis,
            ),
        ),
        row(
            "aegis-of-embers",
            "Aegis of Embers",
            "rebuilds the physical shield",
            "uncommon",
            forged(
                ItemArchetype::Artifact,
                vec![effect(rebuild(4, ShieldKind::Physical))],
                0,
                Some(Slot::Hand),
                SetId::EmberguardAegis,
            ),
        ),
        row(
            "chaos-orb",
            "Chaos Orb",
            "+25% attack potency, destabilizing",
            "rare",
            forged(
                ItemArchetype::Artifact,
                vec![effect(EffectKind::Potency(250))],
                30,
                Some(Slot::Hand),
                SetId::Singularity,
            ),
        ),
        row(
            "riftheart",
            "Riftheart",
            "+30% attack potency, destabilizing",
            "rare",
            forged(
                ItemArchetype::Artifact,
                vec![effect(EffectKind::Potency(300))],
                40,
                Some(Slot::Hand),
                SetId::Riftheart,
            ),
        ),
        row(
            "sunforge-brand",
            "Sunforge Brand",
            "+15% crit damage",
            "rare",
            forged(
                ItemArchetype::Magic,
                vec![effect(EffectKind::CritDamage(150))],
                0,
                Some(Slot::Hand),
                SetId::Singularity,
            ),
        ),
        row(
            "wayfinder's-edge",
            "Wayfinder's Edge",
            "+7.5% crit chance",
            "rare",
            forged(
                ItemArchetype::Physical,
                vec![effect(EffectKind::CritChance(75))],
                0,
                Some(Slot::Hand),
                SetId::Singularity,
            ),
        ),
        row(
            "wispwind-cloak",
            "Wispwind Cloak",
            "+5% dodge",
            "rare",
            forged(
                ItemArchetype::Artifact,
                vec![effect(EffectKind::Dodge(50))],
                0,
                Some(Slot::Body),
                SetId::Singularity,
            ),
        ),
        row(
            "thunder-maul",
            "Thunder Maul",
            "+5% stun chance",
            "rare",
            forged(
                ItemArchetype::Physical,
                vec![effect(EffectKind::StunChance(50))],
                0,
                Some(Slot::Hand),
                SetId::Singularity,
            ),
        ),
        row(
            "thornbed-buckler",
            "Thornbed Buckler",
            "+5% counter chance",
            "rare",
            forged(
                ItemArchetype::Physical,
                vec![effect(EffectKind::CounterChance(50))],
                0,
                Some(Slot::Hand),
                SetId::Singularity,
            ),
        ),
        row(
            "lunar-coin",
            "Lunar Coin",
            "+10% luck",
            "rare",
            forged(
                ItemArchetype::Artifact,
                vec![effect(EffectKind::Luck(100))],
                0,
                Some(Slot::Necklace),
                SetId::Singularity,
            ),
        ),
    ]
}

/// A catalog row.
const fn row(
    id: &'static str,
    name: &'static str,
    blurb: &'static str,
    rarity: &'static str,
    item: Item,
) -> Entry {
    Entry {
        id,
        name,
        blurb,
        rarity,
        item,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::reward::{offer_rewards, Rarity, RewardKind};

    /// The offer's tier as the snapshot renders it.
    fn tier(rarity: Option<Rarity>) -> &'static str {
        match rarity {
            Some(Rarity::Common) => "common",
            Some(Rarity::Uncommon) => "uncommon",
            Some(Rarity::Rare) => "rare",
            None => "innate",
        }
    }

    /// The bridge table drift guard: every item the core offers resolves
    /// through [`lookup`] to the row with the same name and rarity, and a
    /// wide sweep offers every row at least once. A drift in either
    /// direction (a wrong archetype or effect breaking the structural
    /// match, a missing row, a wrong tier) fails here rather than
    /// mislabeling a snapshot.
    #[test]
    fn every_offered_item_resolves_to_its_row() {
        let mut seen: Vec<&'static str> = Vec::new();
        for seed in 0..300u64 {
            for wave in 1..=15i32 {
                for offer in offer_rewards(seed, wave, &[], 0) {
                    if let RewardKind::Item(item) = &offer.reward {
                        let entry = lookup(item).unwrap_or_else(|| {
                            panic!("the core offered {} but the bridge table has no row", offer.name)
                        });
                        assert_eq!(entry.name, offer.name, "row {} name drifted", entry.id);
                        assert_eq!(entry.rarity, tier(offer.rarity), "row {} rarity drifted", entry.id);
                        seen.push(entry.id);
                    }
                }
            }
        }
        for row in all() {
            assert!(seen.contains(&row.id), "row {} was never offered across the sweep", row.id);
        }
        assert_eq!(all().len(), 48, "the catalog has 48 items");
    }
}
