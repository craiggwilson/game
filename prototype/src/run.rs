//! The scripted run: stage table, scripted drops, and carry-forward state.
//!
//! Ported from the text POC (`crates/game/examples/gameplay.rs`) so the window
//! tells the same story with the same numbers. Pure data and rules glue only —
//! no rendering, no pacing.

use game::balance;
use game::battle::{
    Attack, Battle, BattleCombatant, DamageType, EnemyEntry, PlayerCombatant, PoisonStatus,
};
use game::combat::effective_power_with_item_bonus;
use game::components::{Item, ItemArchetype, UniquenessState};
use game::itemization;
use game::items::{EffectKind, ItemEffect, potency_bonus};
use game::rules::CharacterStats;

/// Pacing: pause between individual strikes within a round, in milliseconds.
pub const STRIKE_PAUSE_MS: u64 = 300;
/// Pacing: pause after a full round resolves, in milliseconds.
pub const ROUND_PAUSE_MS: u64 = 700;
/// The player's starting Health, rebuilt fresh for every battle.
pub const START_HEALTH: i32 = 40;
/// The player's starting magical shield.
pub const START_MAGICAL_SHIELD: i32 = 6;
/// The player's starting physical shield.
pub const START_PHYSICAL_SHIELD: i32 = 6;
/// The player's base weapon potency before any item shapes it.
const BASE_POTENCY: i32 = 10;
/// Base stability, set high enough that the essence accrued across the run keeps
/// the player focused (the capped +25% energy factor) the whole way, so the
/// growth on display comes from items and not from energy swings.
const BASE_STABILITY: i32 = 100;
/// Mirrors the core's private `battle::PLAYER_NAME`, so strikes can be labeled
/// "You" instead of the raw source string.
pub const PLAYER_SOURCE: &str = "player";

/// One scripted item drop.
pub struct Loot {
    /// One-line description of what the item does, for the log.
    pub blurb: &'static str,
    /// The item itself.
    pub item: Item,
    /// Display name.
    pub name: &'static str,
}

/// One encounter: a formation and the item it drops on defeat.
pub struct Stage {
    /// Enemies in the formation, frontmost first.
    pub foes: Vec<EnemyEntry>,
    /// The item this encounter drops on victory, if any (the finale drops none).
    pub loot: Option<Loot>,
    /// Display name.
    pub name: &'static str,
}

/// The player state that carries from battle to battle.
///
/// The body (Health, shields, base attack) is rebuilt fresh for each fight; what
/// persists is the loadout, the accrued essence, and the lifecycle state.
pub struct Run {
    /// Names of the items acquired, in order, for the end-of-run summary.
    pub acquired: Vec<&'static str>,
    /// The equipped loadout.
    pub items: Vec<Item>,
    /// Lifecycle state carried between fights.
    pub state: UniquenessState,
    /// Accrued energy and base stability.
    pub stats: CharacterStats,
}

impl Run {
    /// A fresh run: no items, no essence, at base stability.
    pub const fn new() -> Self {
        Self {
            acquired: Vec::new(),
            items: Vec::new(),
            state: UniquenessState::Blank,
            stats: CharacterStats::new(0, 0, BASE_STABILITY),
        }
    }
}

/// Builds the player's battle state from the carried-over run.
///
/// The body is fresh (full Health and shields); the loadout, essence, and
/// lifecycle state carry over. Effective stability folds the loadout's
/// modifiers into the stats the combat math reads, mirroring the ECS systems.
pub fn player_combatant(run: &Run) -> PlayerCombatant {
    let combatant = BattleCombatant::new(
        START_HEALTH,
        START_MAGICAL_SHIELD,
        START_PHYSICAL_SHIELD,
        BASE_POTENCY,
    );
    let stats = CharacterStats::new(
        run.stats.solar,
        run.stats.lunar,
        itemization::effective_stability(run.stats.stability, &run.items),
    );
    PlayerCombatant {
        combatant,
        items: run.items.clone(),
        stats,
        state: run.state.clone(),
    }
}

/// Carries the post-battle player state back into the run.
///
/// Only solar/lunar essence and lifecycle state carry over; base stability is
/// left un-folded so effective stability is recomputed (not compounded) each
/// fight. Takes the battle by value so the loadout and state move across.
pub fn carry_back(run: &mut Run, battle: Battle) {
    run.stats.solar = battle.player.stats.solar;
    run.stats.lunar = battle.player.stats.lunar;
    run.state = battle.player.state;
    run.items = battle.player.items;
}

/// Adds the stage's loot to the loadout if it fits the weight capacity.
/// Returns the log line describing what happened.
pub fn grant_loot(run: &mut Run, loot: &Loot) -> String {
    let carried = itemization::total_weight(&run.items);
    let candidate = balance::archetype_weight(loot.item.archetype);
    let capacity = balance::weight_capacity(run.stats.stability);
    if carried + candidate > capacity {
        return format!(
            "acquired {} ({}) — too heavy ({}/{}), left behind",
            loot.name,
            loot.blurb,
            carried + candidate,
            capacity
        );
    }
    run.items.push(loot.item.clone());
    run.acquired.push(loot.name);
    format!(
        "acquired {} ({}) — equipped [{}/{} weight]",
        loot.name,
        loot.blurb,
        carried + candidate,
        capacity
    )
}

/// The power the player's base strike would land for with the current loadout.
///
/// A header preview of the growth: it re-runs the same per-mille fold the
/// combat uses (energy factor + item potency + affinity), so the number climbs
/// as items are equipped.
pub fn strike_preview(run: &Run) -> i32 {
    let stats = CharacterStats::new(
        run.stats.solar,
        run.stats.lunar,
        itemization::effective_stability(run.stats.stability, &run.items),
    );
    let bonus = potency_bonus(&run.items)
        + itemization::affinity_bonus(&run.items).map_or(0, |affinity| affinity.potency_permilles);
    effective_power_with_item_bonus(BASE_POTENCY, &stats, &run.state, bonus)
}

/// A one-line summary of the equipped loadout and its active affinity.
pub fn loadout_summary(run: &Run) -> String {
    let affinity = itemization::affinity_bonus(&run.items).map_or_else(
        || "none".to_owned(),
        |bonus| format!("{} (+{}‰)", bonus.name, bonus.potency_permilles),
    );
    format!("{} item(s) · affinity: {}", run.items.len(), affinity)
}

/// A one-line description of an enemy: name, Health, and leading attack.
pub fn foe_line(foe: &EnemyEntry) -> String {
    let potency = foe.attacks.first().map_or(0, |attack| attack.potency);
    format!("{} — {} hp, potency {}", foe.name, foe.health, potency)
}

/// Builds an enemy from its stat-table numbers.
fn foe(name: &'static str, health: i32, potency: i32) -> EnemyEntry {
    EnemyEntry::new(name, health, potency)
}

/// Builds an item effect with no trigger gate (fires every round).
const fn effect(kind: EffectKind) -> ItemEffect {
    ItemEffect { kind, when: None }
}

/// Builds an item from its archetype, effects, and energy modifier.
const fn forged(archetype: ItemArchetype, effects: Vec<ItemEffect>, energy: i32) -> Item {
    Item {
        archetype,
        condition: 100,
        effects,
        energy_modifier: energy,
    }
}

/// Builds a scripted drop.
fn drop(
    name: &'static str,
    blurb: &'static str,
    archetype: ItemArchetype,
    kind: EffectKind,
    energy: i32,
) -> Loot {
    Loot {
        blurb,
        item: forged(archetype, vec![effect(kind)], energy),
        name,
    }
}

/// The magic drop that grants a solar strike, lighting the Balanced Alignment
/// affinity once a physical item is also equipped.
fn arcane_focus() -> Loot {
    drop(
        "Arcane Focus",
        "grants a solar strike",
        ItemArchetype::Magic,
        EffectKind::GrantAttack(Attack {
            damage_type: DamageType::Solar,
            potency: 6,
        }),
        20,
    )
}

/// The physical drop that blunts incoming physical blows.
fn wardstone() -> Loot {
    drop(
        "Wardstone",
        "+3 physical resistance",
        ItemArchetype::Physical,
        EffectKind::Resistance {
            amount: 3,
            damage_type: DamageType::Physical,
        },
        0,
    )
}

/// The magic drop that poisons whatever the volley strikes.
fn venom_vial() -> Loot {
    drop(
        "Venom Vial",
        "poisons the front enemy",
        ItemArchetype::Magic,
        EffectKind::ApplyPoison(PoisonStatus {
            damage_per_tick: balance::POISON_DAMAGE_PER_TICK,
            rounds: balance::POISON_ROUNDS,
        }),
        0,
    )
}

/// The scripted run: five encounters that each drop one item, then a finale
/// fought with the full loadout.
///
/// The drop order is the growth curve: a potency item, then a granted attack
/// (which also lights the Balanced Alignment affinity), then a bigger potency
/// artifact, then resistance, then poison — so each battle hits harder or
/// survives better than the last, and the finale shows the peak.
pub fn stages() -> Vec<Stage> {
    vec![
        Stage {
            foes: vec![foe("Husk", 14, 3)],
            loot: Some(drop(
                "Iron Sword",
                "+15% attack potency",
                ItemArchetype::Physical,
                EffectKind::Potency(150),
                0,
            )),
            name: "Shore Camp",
        },
        Stage {
            foes: vec![foe("Snake", 18, 4), foe("Wisp", 10, 3)],
            loot: Some(arcane_focus()),
            name: "Bone Yard",
        },
        Stage {
            foes: vec![foe("Brute", 30, 7)],
            loot: Some(drop(
                "Chaos Orb",
                "+25% attack potency, destabilizing",
                ItemArchetype::Artifact,
                EffectKind::Potency(250),
                30,
            )),
            name: "Mossy Hollow",
        },
        Stage {
            foes: vec![foe("Gargoyle", 26, 6), foe("Wisp", 12, 4)],
            loot: Some(wardstone()),
            name: "Sunken Vault",
        },
        Stage {
            foes: vec![foe("Reaver", 36, 8)],
            loot: Some(venom_vial()),
            name: "The Altar",
        },
        Stage {
            foes: vec![foe("Relic Warden", 55, 10)],
            loot: None,
            name: "The Relic Throne",
        },
    ]
}
