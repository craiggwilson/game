//! The contract snapshot: the engine's plain data rendered as the exact
//! camelCase JSON shape the HTML prototype's UI consumes (see
//! `prototype-html/CONTRACT.md`).
//!
//! Every value is built by hand from the core's plain data with
//! `serde_json` — the core stays serde-free. The shapes mirror
//! `prototype-html/src/engine.game.js` field for field, including its
//! deliberate deviations: the top-level `corrupted` state's inert
//! `ticks: 0` placeholder, and the queued potion's belt index recorded
//! at queue time rather than derived from the battle.

use game::battle::{
    Attack, BattleCombatant, Chances, DamageResponse, DamageType, Enemy, EnemyEntry, PoisonStatus,
    Resistances, RoundLog, Strike, StepEvent,
};
use game::components::{TransformationKind, UniquenessState};
use game::items::{Condition, EffectKind, ItemEffect, ShieldKind};
use game::potions::{self, Potion, PotionId};
use game::reward::{InnateAbility, Rarity, RewardChoice, RewardKind};
use game::wave;
use serde_json::{json, Value};

use crate::catalog;
use crate::engine::{Engine, Phase, BASE_STABILITY, START_HEALTH};

/// The run's contract snapshot: every field the UI reads, camelCase.
#[must_use]
pub fn run_snapshot(engine: &Engine) -> Value {
    let battle = engine.battle.as_ref();
    let player = battle.map(|live| &live.player);
    let preview_wave = match engine.phase {
        Phase::Manage => Some(engine.wave),
        // The wave counter has not advanced yet in the reward phase: the
        // preview describes the wave the player is about to fight.
        Phase::Reward => Some(engine.wave + 1),
        Phase::Battle | Phase::RunEnd => None,
    };
    json!({
        "acquired": engine.acquired,
        "affinity": affinity_snapshot(engine),
        "autobattle": engine.autobattle,
        "battle": battle_snapshot(engine),
        // The last COMPLETED fight (victory/defeat/retreat), null
        // before the first.
        "battleSummary": battle_summary_snapshot(engine),
        "belt": belt_snapshot(&engine.potions),
        "chances": chances_snapshot(&game::items::chances(
            engine.items.iter().chain(&engine.pack)
        )),
        "effectiveStability": player.map_or_else(
            || game::itemization::effective_stability_with_innates(
                BASE_STABILITY, &engine.items, &engine.pack, &engine.innates,
            ),
            |live| live.stats.stability,
        ),
        "health": player.map_or(engine.health, |live| live.combatant.health.current),
        "innates": engine.innates.iter().map(innate_snapshot).collect::<Vec<_>>(),
        "loadout": engine.items.iter().map(item_snapshot).collect::<Vec<_>>(),
        "log": log_snapshot(engine),
        "maxHealth": START_HEALTH,
        "messages": engine.messages,
        "offers": engine.offers.as_ref().map_or(Value::Null, |offers| {
            json!(offers.iter().map(offer_snapshot).collect::<Vec<_>>())
        }),
        "pack": engine.pack.iter().map(item_snapshot).collect::<Vec<_>>(),
        "phase": phase_str(engine.phase),
        "potencyBuff": player.map_or(engine.potency_buff, |live| live.potency_buff),
        "retreatSpent": engine.retreat_spent,
        "seed": engine.seed,
        // One row per set with an equipped member (pack never counts):
        // the core-backed progress rows, sorted as engine.game.js pins.
        "sets": engine.set_progress(),
        // Cumulative over the run (contract `sessionTotals`).
        "sessionTotals": session_totals_snapshot(engine),
        "solar": player.map_or(engine.stats.solar, |live| live.stats.solar),
        "lunar": player.map_or(engine.stats.lunar, |live| live.stats.lunar),
        "stability": BASE_STABILITY,
        "state": state_snapshot(player.map_or(&engine.state, |live| &live.state), true),
        "strikePreview": engine.strike_preview(),
        "wave": engine.wave,
        // The formation fought NEXT: manage previews the current wave,
        // reward the wave after it; null while fighting or ended.
        "wavePreview": preview_wave.map(|index| {
            json!(wave::generate_wave(index)
                .enemies
                .iter()
                .map(foe_preview_snapshot)
                .collect::<Vec<_>>())
        }),
        "wavePreviewFor": preview_wave,
        "weight": {
            "carried": game::itemization::total_weight(&engine.items),
            "capacity": game::balance::weight_capacity(BASE_STABILITY),
        },
    })
}

/// The Balanced Alignment affinity fold over the loadout (the core's own
/// fold — the same one `strike_preview` reads), or null.
fn affinity_snapshot(engine: &Engine) -> Value {
    game::itemization::affinity_bonus(&engine.items).map_or(Value::Null, |bonus| {
        json!({
            "name": bonus.name,
            "potencyPermilles": bonus.potency_permilles,
        })
    })
}

/// The last COMPLETED fight's summary (victory/defeat/retreat):
/// direct-strike health damage only (poison ticks excluded), or null
/// before the first completed fight.
fn battle_summary_snapshot(engine: &Engine) -> Value {
    engine.last_battle.map_or(Value::Null, |summary| {
        json!({
            "damageDealt": summary.damage_dealt,
            "damageTaken": summary.damage_taken,
            "essenceLunar": summary.essence_lunar,
            "essenceSolar": summary.essence_solar,
            "kills": summary.kills,
            "rounds": summary.rounds,
            "wave": summary.wave,
        })
    })
}

/// The run's cumulative totals (contract `sessionTotals`).
fn session_totals_snapshot(engine: &Engine) -> Value {
    json!({
        "battlesWon": engine.session_totals.battles_won,
        "damageDealt": engine.session_totals.damage_dealt,
        "damageTaken": engine.session_totals.damage_taken,
        "kills": engine.session_totals.kills,
        "retreats": engine.session_totals.retreats,
        "rewardsSkipped": engine.session_totals.rewards_skipped,
        "rewardsTaken": engine.session_totals.rewards_taken,
    })
}

/// The battle's snapshot, absent between waves.
fn battle_snapshot(engine: &Engine) -> Value {
    let Some(battle) = engine.battle.as_ref() else {
        return Value::Null;
    };
    json!({
        "designated": battle.designated_target,
        "enemies": battle.enemies.iter().map(enemy_snapshot).collect::<Vec<_>>(),
        "over": if battle.ended { json!({"result": "retreated"}) } else { Value::Null },
        "player": combatant_snapshot(&battle.player.combatant, "player"),
        "queuedPotion": engine.queued_belt_index,
        "round": battle.round,
        "stepping": engine.stepping,
    })
}

/// The log the snapshot reports: the live trace while fighting, the
/// carried log otherwise.
fn log_snapshot(engine: &Engine) -> Value {
    let fighting = engine.phase == Phase::Battle && engine.battle.is_some();
    let rounds: &[RoundLog] = if fighting {
        engine
            .battle
            .as_ref()
            .map_or(&engine.log, |battle| &battle.trace)
    } else {
        &engine.log
    };
    json!(rounds.iter().map(round_log_snapshot).collect::<Vec<_>>())
}

/// Sets a key on a JSON object built by hand: the lints ban the indexing
/// slice, and every caller passes an object it just built.
fn insert_key(value: &mut Value, key: &str, extra: Value) {
    if let Some(map) = value.as_object_mut() {
        map.insert(key.to_owned(), extra);
    }
}

/// The triggered effect's kind as the log records it: the JS engine
/// spreads the whole catalog effect (which carries `when: null`), so the
/// trigger's kind does too.
fn trigger_kind_json(kind: &EffectKind) -> Value {
    let mut value = effect_kind_json(kind);
    insert_key(&mut value, "when", Value::Null);
    value
}

/// One exchange, in the contract's event shape.
#[must_use]
pub fn step_event_json(event: &StepEvent) -> Value {
    match event {
        StepEvent::AutoDrink(drink) => {
            json!({"restored": drink.restored, "type": "autoDrink"})
        }
        StepEvent::Dodge(dodge) => {
            json!({"attacker": dodge.attacker, "type": "dodge", "victim": dodge.victim})
        }
        StepEvent::ItemTrigger(trigger) => json!({
            "kind": trigger_kind_json(&trigger.kind),
            "restored": trigger.restored,
            "target": trigger.target,
            "type": "itemTrigger",
        }),
        StepEvent::QueuedDrink(drink) => json!({
            "potion": potion_id_str(drink.potion),
            "restored": drink.restored,
            "type": "queuedDrink",
        }),
        StepEvent::Strike(strike) => {
            let mut value = strike_json(strike);
            insert_key(&mut value, "type", Value::from("strike"));
            value
        }
        StepEvent::Stun(stun) => json!({"target": stun.target, "type": "stun"}),
    }
}

/// One strike: the attack or poison tick a round recorded.
fn strike_json(strike: &Strike) -> Value {
    json!({
        "crit": strike.crit,
        "damage": {
            "health": strike.damage.health,
            "power": strike.damage.power,
            "shield": strike.damage.shield,
        },
        "damageType": catalog::damage_type_str(strike.damage_type),
        "source": strike.source,
        "target": strike.target,
    })
}

/// One resolved round, camelCased from the core's `RoundLog`.
fn round_log_snapshot(log: &RoundLog) -> Value {
    json!({
        "autoDrinks": log.auto_drinks.iter()
            .map(|drink| json!({"restored": drink.restored}))
            .collect::<Vec<_>>(),
        "dodges": log.dodges.iter()
            .map(|dodge| json!({"attacker": dodge.attacker, "victim": dodge.victim}))
            .collect::<Vec<_>>(),
        "enemiesRemaining": log.enemies_remaining,
        "itemTriggers": log.item_triggers.iter()
            .map(|trigger| json!({
                "kind": trigger_kind_json(&trigger.kind),
                "restored": trigger.restored,
                "target": trigger.target,
            }))
            .collect::<Vec<_>>(),
        "playerHealth": log.player_health,
        "playerMagicalShield": log.player_magical_shield,
        "playerPhysicalShield": log.player_physical_shield,
        "queuedDrinks": log.queued_drinks.iter()
            .map(|drink| json!({
                "potion": potion_id_str(drink.potion),
                "restored": drink.restored,
            }))
            .collect::<Vec<_>>(),
        "round": log.round,
        "signature": log.signature,
        "state": state_snapshot(&log.state, false),
        "strikes": log.strikes.iter().map(strike_json).collect::<Vec<_>>(),
        "stuns": log.stuns.iter()
            .map(|stun| json!({"target": stun.target}))
            .collect::<Vec<_>>(),
    })
}

/// One incoming enemy row: the formation's entry plus its live state.
fn enemy_snapshot(enemy: &Enemy) -> Value {
    let mut value = combatant_snapshot(&enemy.combatant, enemy.entry.name);
    insert_key(
        &mut value,
        "essence",
        json!({
            "solar": enemy.entry.essence.solar,
            "lunar": enemy.entry.essence.lunar,
        }),
    );
    insert_key(&mut value, "id", json!(enemy.id));
    insert_key(
        &mut value,
        "innatePoison",
        poison_json(enemy.entry.innate_poison.as_ref()),
    );
    value
}

/// The preview row for a generated wave's entry (the "incoming" roster).
fn foe_preview_snapshot(entry: &EnemyEntry) -> Value {
    json!({
        "name": entry.name,
        "health": entry.health,
        "magicalShield": entry.magical_shield,
        "physicalShield": entry.physical_shield,
        "attacks": entry.attacks.iter().copied().map(attack_json).collect::<Vec<_>>(),
        "essence": {
            "solar": entry.essence.solar,
            "lunar": entry.essence.lunar,
        },
        "innatePoison": poison_json(entry.innate_poison.as_ref()),
        // Null means the neutral profile (the generated waves' profile).
        "resistances": if neutral_resistances(&entry.resistances) {
            Value::Null
        } else {
            resistances_json(&entry.resistances)
        },
    })
}

/// One combatant: the player's or an enemy's live battle state.
fn combatant_snapshot(combatant: &BattleCombatant, name: &str) -> Value {
    json!({
        "attacks": combatant.attacks.iter().copied().map(attack_json).collect::<Vec<_>>(),
        "chances": chances_snapshot(&combatant.chances),
        "health": pool_json(combatant.health.current, combatant.health.max),
        "magicalShield": pool_json(
            combatant.magical_shield.current,
            combatant.magical_shield.max,
        ),
        "name": name,
        "physicalShield": pool_json(
            combatant.physical_shield.current,
            combatant.physical_shield.max,
        ),
        "poison": poison_json(combatant.poison.as_ref()),
        "resistances": resistances_json(&combatant.resistances),
        "stunned": combatant.stunned,
    })
}

/// One attack: its damage type and raw potency.
fn attack_json(attack: Attack) -> Value {
    json!({
        "damageType": catalog::damage_type_str(attack.damage_type),
        "potency": attack.potency,
    })
}

/// A Health or shield pool: current and maximum.
fn pool_json(current: i32, max: i32) -> Value {
    json!({"current": current, "max": max})
}

/// An active poison status, or null.
fn poison_json(poison: Option<&PoisonStatus>) -> Value {
    poison.map_or(Value::Null, |status| {
        json!({
            "damagePerTick": status.damage_per_tick,
            "rounds": status.rounds,
        })
    })
}

/// The chance profile in the contract's keys (the core names the slots
/// `*Chance`; the UI reads `crit`/`stun`/`counter`).
fn chances_snapshot(chances: &Chances) -> Value {
    json!({
        "counter": chances.counter_chance,
        "crit": chances.crit_chance,
        "critDamage": chances.crit_damage,
        "dodge": chances.dodge,
        "luck": chances.luck,
        "stun": chances.stun_chance,
    })
}

/// One damage-type response.
fn response_json(response: DamageResponse) -> Value {
    match response {
        DamageResponse::Resistant(amount) => {
            json!({"amount": amount, "kind": "resistant"})
        }
        DamageResponse::Immune => json!({"kind": "immune"}),
    }
}

/// The per-type resistance profile.
fn resistances_json(resistances: &Resistances) -> Value {
    json!({
        "lunar": response_json(resistances.lunar),
        "physical": response_json(resistances.physical),
        "poison": response_json(resistances.poison),
        "solar": response_json(resistances.solar),
    })
}

/// Whether a profile is the neutral one (every type at the default
/// resistance): the preview's `resistances: null` marker.
fn neutral_resistances(resistances: &Resistances) -> bool {
    [
        DamageType::Physical,
        DamageType::Solar,
        DamageType::Lunar,
        DamageType::Poison,
    ]
    .iter()
    .all(|damage_type| {
        resistances.response(*damage_type)
            == DamageResponse::Resistant(game::balance::DEFAULT_RESISTANCE)
    })
}

/// The lifecycle state in the contract's shape. `padded` is the
/// snapshot's top-level reading, which carries the `corrupted` state's
/// inert `ticks: 0` placeholder (the log entries carry the raw state).
fn state_snapshot(state: &UniquenessState, padded: bool) -> Value {
    match state {
        UniquenessState::Blank => json!({"kind": "blank"}),
        UniquenessState::Unique { ability } => {
            json!({"ability": ability, "kind": "unique"})
        }
        UniquenessState::Transformed { kind, ticks } => json!({
            "kind": "transformed",
            "ticks": ticks,
            "type": transformation_kind_str(*kind),
        }),
        UniquenessState::Corrupted if padded => {
            json!({"kind": "corrupted", "ticks": 0})
        }
        UniquenessState::Corrupted => json!({"kind": "corrupted"}),
    }
}

/// The transformation's energy kind.
const fn transformation_kind_str(kind: TransformationKind) -> &'static str {
    match kind {
        TransformationKind::Solar => "solar",
        TransformationKind::Lunar => "lunar",
    }
}

/// One effect kind in the catalog's JSON shape (the JS data layer's
/// `effect()` output, 1:1 from `EffectKind`).
fn effect_kind_json(kind: &EffectKind) -> Value {
    match kind {
        EffectKind::ApplyPoison(poison) => json!({
            "damagePerTick": poison.damage_per_tick,
            "kind": "applyPoison",
            "rounds": poison.rounds,
        }),
        EffectKind::CounterChance(amount) => {
            json!({"amount": amount, "kind": "counterChance"})
        }
        EffectKind::CritChance(amount) => json!({"amount": amount, "kind": "critChance"}),
        EffectKind::CritDamage(amount) => json!({"amount": amount, "kind": "critDamage"}),
        EffectKind::Dodge(amount) => json!({"amount": amount, "kind": "dodge"}),
        EffectKind::GrantAttack(attack) => json!({
            "damageType": catalog::damage_type_str(attack.damage_type),
            "kind": "grantAttack",
            "potency": attack.potency,
        }),
        EffectKind::Luck(amount) => json!({"amount": amount, "kind": "luck"}),
        EffectKind::Potency(amount) => json!({"amount": amount, "kind": "potency"}),
        EffectKind::Purify => json!({"kind": "purify"}),
        EffectKind::RebuildShield { amount, which } => json!({
            "amount": amount,
            "kind": "rebuildShield",
            "which": shield_kind_str(*which),
        }),
        EffectKind::Resistance { amount, damage_type } => json!({
            "amount": amount,
            "damageType": catalog::damage_type_str(*damage_type),
            "kind": "resist",
        }),
        EffectKind::Stability(amount) => json!({"amount": amount, "kind": "stability"}),
        EffectKind::StunChance(amount) => json!({"amount": amount, "kind": "stunChance"}),
    }
}

/// The shield kind's snapshot string.
const fn shield_kind_str(kind: ShieldKind) -> &'static str {
    match kind {
        ShieldKind::Magical => "magical",
        ShieldKind::Physical => "physical",
    }
}

/// One effect with its condition gate: the catalog's effects carry
/// `when: null` today; the gate ports 1:1 for future condition kinds.
fn effect_json(effect: &ItemEffect) -> Value {
    let mut value = effect_kind_json(&effect.kind);
    let when = match effect.when {
        Some(Condition::ShieldBelow { threshold, which }) => json!({
            "kind": "shieldBelow",
            "threshold": threshold,
            "which": shield_kind_str(which),
        }),
        None => Value::Null,
    };
    insert_key(&mut value, "when", when);
    value
}

/// One item: the catalog identity resolved by structural match, with the
/// instance's condition and the set's snapshot folded in.
fn item_snapshot(item: &game::components::Item) -> Value {
    let entry = catalog::lookup(item);
    json!({
        "archetype": catalog::archetype_str(item.archetype),
        "blurb": entry.map_or("", |row| row.blurb),
        "condition": item.condition,
        "effects": item.effects.iter().map(effect_json).collect::<Vec<_>>(),
        "energyModifier": item.energy_modifier,
        "id": entry.map_or("", |row| row.id),
        "name": entry.map_or("Unknown Item", |row| row.name),
        "rarity": entry.map_or("", |row| row.rarity),
        "set": catalog::set_snapshot(item.set),
        "slot": item.slot.map(catalog::slot_str),
        "twoHanded": item.two_handed,
        "weight": game::balance::archetype_weight(item.archetype),
    })
}

/// One innate ability.
fn innate_snapshot(ability: &InnateAbility) -> Value {
    json!({
        "blurb": ability.blurb,
        "name": ability.name,
        "potencyPermilles": ability.potency_permilles,
        "stability": ability.stability,
    })
}

/// One reward offer.
fn offer_snapshot(offer: &RewardChoice) -> Value {
    json!({
        "blurb": offer.blurb,
        "name": offer.name,
        "rarity": offer.rarity.map_or(Value::Null, |rarity| {
            Value::from(rarity_str(rarity))
        }),
        "reward": match &offer.reward {
            RewardKind::Item(item) => json!({
                "item": item_snapshot(item),
                "kind": "item",
            }),
            RewardKind::Innate(ability) => json!({
                "innate": innate_snapshot(ability),
                "kind": "innate",
            }),
            RewardKind::Potion(potion) => json!({
                "kind": "potion",
                "potion": potion_id_str(*potion),
            }),
        },
    })
}

/// The rarity tier's snapshot string (null marks an innate).
const fn rarity_str(rarity: Rarity) -> &'static str {
    match rarity {
        Rarity::Common => "common",
        Rarity::Uncommon => "uncommon",
        Rarity::Rare => "rare",
    }
}

/// The potion belt: id, name, and blurb resolved from the definitions.
fn belt_snapshot(belt: &[Potion]) -> Vec<Value> {
    belt.iter()
        .map(|potion| {
            let definition = potions::potion_definition(potion.id);
            json!({
                "blurb": definition.blurb,
                "id": potion_id_str(potion.id),
                "name": definition.name,
            })
        })
        .collect()
}

/// The potion's stable id string.
const fn potion_id_str(potion: PotionId) -> &'static str {
    match potion {
        PotionId::Healing => "healing",
        PotionId::Potency => "potency",
        PotionId::Purifying => "purifying",
    }
}

/// The phase's snapshot string.
const fn phase_str(phase: Phase) -> &'static str {
    match phase {
        Phase::Battle => "battle",
        Phase::Manage => "manage",
        Phase::Reward => "reward",
        Phase::RunEnd => "runEnd",
    }
}