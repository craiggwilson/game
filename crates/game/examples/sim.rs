//! Headless simulation harness for the energy/corruption/combat loop.
//!
//! Runs a scripted sequence of battles for three builds and prints the
//! energy/stability/state progression after each step, then runs a
//! round-based 1-vs-N battle and prints it round by round. Uses only the
//! pure rules from the `game` crate, so it runs without ECS, rendering, or
//! an app: `cargo run -p game --example sim`.

use game::balance;
use game::battle::{
    self, Attack, Battle, BattleCombatant, DamageResponse, DamageType, EnemyEntry, PlayerCombatant,
    PoisonStatus, RoundLog,
};
use game::combat::{self, CombatOutcome, Combatant, Encounter, Reward, Side};
use game::components::{Item, ItemArchetype, SetId, Slot, TransformationKind, UniquenessState};
use game::items::{Condition, EffectKind, ItemEffect, ShieldKind};
use game::rules::{self, CharacterStats};

/// The standard reward pair offered by most encounters.
const STANDARD_REWARDS: [Reward; 2] = [
    Reward {
        solar: 12,
        lunar: 3,
    },
    Reward {
        solar: 3,
        lunar: 12,
    },
];

fn main() {
    println!("== Bloobiverse core simulation ==");
    println!(
        "threshold={} corruption_margin={} unique_stability={}",
        balance::UNIQUENESS_THRESHOLD,
        balance::CORRUPTION_MARGIN,
        balance::UNIQUE_STABILITY_REQUIREMENT
    );
    println!();
    stable_build();
    println!();
    hot_build();
    println!();
    threshold_runner();
    println!();
    round_based_battle();
    println!();
    equipped_battle();
}

/// Prints one resolved round: the player's end-of-round snapshot, then every
/// exchange and every triggered item effect in resolution order.
fn print_round(round: &RoundLog) {
    println!(
        "  round {:>2}: hp={:>2} phys_shield={:>2} mag_shield={:>2} | signature={:>3} state={:?} | {} left",
        round.round,
        round.player_health,
        round.player_physical_shield,
        round.player_magical_shield,
        round.signature,
        round.state,
        round.enemies_remaining,
    );
    for trigger in &round.item_triggers {
        println!(
            "      {:<8} {:?} on {} (restored {})",
            "item", trigger.kind, trigger.target, trigger.restored,
        );
    }
    for strike in &round.strikes {
        println!(
            "      {:<8} {:<7} power={:>2} -> shield={:>2} health={:>2}",
            strike.source,
            format!("{:?}", strike.damage_type).to_lowercase(),
            strike.damage.power,
            strike.damage.shield,
            strike.damage.health,
        );
    }
}

/// The round-based combat model: one player against a formation, resolved
/// round by round instead of in a single exchange.
///
/// The formation is built to show off the parts of the model that the instant
/// resolution does not have: a mixed loadout whose every attack fires each
/// round, a hoard that pushes the signature into corruption mid-fight,
/// per-type resistances and an immunity that only one of the two attack types
/// can answer, and an innate poison that bleeds the player's Health past its
/// shield.
fn round_based_battle() {
    println!("-- Round-based battle (1 vs 3, physical + solar loadout) --");
    println!(
        "stat-table defaults: health={start_health} magical_shield={magical} physical_shield={physical}; poison={poison_tick}/round for {poison_rounds} rounds; cap={cap} rounds",
        start_health = balance::BATTLE_START_HEALTH,
        magical = balance::BATTLE_START_MAGICAL_SHIELD,
        physical = balance::BATTLE_START_PHYSICAL_SHIELD,
        poison_tick = balance::POISON_DAMAGE_PER_TICK,
        poison_rounds = balance::POISON_ROUNDS,
        cap = balance::MAX_BATTLE_ROUNDS,
    );

    let mut battle = Battle::new(mixed_player(), shadow_formation());
    let result = battle::resolve_battle(&mut battle);

    println!(
        "result={result:?} after {} round(s), signature={}",
        battle.round,
        battle.player.stats.signature()
    );
    for round in &battle.trace {
        print_round(round);
    }
}

/// The same model with equipment in the picture: one item per effect kind, so
/// a single trace shows every passive fold and every triggered effect.
///
/// The formation is built to make each one visible. The Husk is outright
/// immune to physical, so the attack the Sunblade grants is the only strike
/// that reaches it and the venom vial is what bleeds it. The Brute swings hard
/// enough to break the player's physical shield, which is what wakes the
/// Wardstone's gated rebuild, and the Aegis Band's resistance is the difference
/// between that swing landing on Health or not.
fn equipped_battle() {
    println!("-- Equipped battle (1 vs 2, one item per effect kind) --");
    println!(
        "items: potency +{}‰, physical resistance +{}, granted solar attack, physical rebuild +{} gated below {}, poison {}/round for {} rounds",
        balance::MAX_ITEM_POTENCY_PERMILLES,
        EQUIPPED_RESISTANCE,
        EQUIPPED_REBUILD,
        EQUIPPED_REBUILD_THRESHOLD,
        balance::POISON_DAMAGE_PER_TICK,
        balance::POISON_ROUNDS,
    );

    let mut battle = Battle::new(equipped_player(), equipped_formation());
    let result = battle::resolve_battle(&mut battle);

    println!(
        "result={result:?} after {} round(s), signature={}",
        battle.round,
        battle.player.stats.signature()
    );
    for round in &battle.trace {
        print_round(round);
    }
}

/// Flat physical resistance the equipped items grant.
const EQUIPPED_RESISTANCE: i32 = 3;

/// Shield points the equipped rebuild restores when its gate opens.
const EQUIPPED_REBUILD: i32 = 4;

/// The physical shield level below which the rebuild's gate opens.
const EQUIPPED_REBUILD_THRESHOLD: i32 = 4;

/// An item carrying `effects`, at full condition and no energy modifier, so
/// the demo varies combat effects and nothing else. Singularity never
/// completes, so the demo stays out of set-bonus math.
const fn charm(effects: Vec<ItemEffect>) -> Item {
    Item {
        archetype: ItemArchetype::Physical,
        condition: 100,
        effects,
        energy_modifier: 0,
        set: SetId::Singularity,
        slot: Some(Slot::Body),
        two_handed: false,
    }
}

/// A player carrying one item per effect kind.
fn equipped_player() -> PlayerCombatant {
    let mut combatant = BattleCombatant::new(60, 8, 8, 8);
    combatant.attacks = vec![Attack {
        damage_type: DamageType::Physical,
        potency: 8,
    }];
    PlayerCombatant {
        autobattle: true,
        combatant,
        innates: Vec::new(),
        items: vec![
            // Passive: stacks onto the energy factor inside the same `scale`.
            charm(vec![ItemEffect {
                kind: EffectKind::Potency(balance::MAX_ITEM_POTENCY_PERMILLES),
                when: None,
            }]),
            // Passive: comes off the front of every physical hit.
            charm(vec![ItemEffect {
                kind: EffectKind::Resistance {
                    amount: EQUIPPED_RESISTANCE,
                    damage_type: DamageType::Physical,
                },
                when: None,
            }]),
            // Passive: joins the volley as a second damage type.
            charm(vec![ItemEffect {
                kind: EffectKind::GrantAttack(Attack {
                    damage_type: DamageType::Solar,
                    potency: 6,
                }),
                when: None,
            }]),
            // Triggered, gated: only once the physical shield is in trouble.
            charm(vec![ItemEffect {
                kind: EffectKind::RebuildShield {
                    amount: EQUIPPED_REBUILD,
                    which: ShieldKind::Physical,
                },
                when: Some(Condition::ShieldBelow {
                    threshold: EQUIPPED_REBUILD_THRESHOLD,
                    which: ShieldKind::Physical,
                }),
            }]),
            // Triggered: the poison source the player has no innately.
            charm(vec![ItemEffect {
                kind: EffectKind::ApplyPoison(PoisonStatus {
                    damage_per_tick: balance::POISON_DAMAGE_PER_TICK,
                    rounds: balance::POISON_ROUNDS,
                }),
                when: None,
            }]),
        ],
        pack: Vec::new(),
        potency_buff: 0,
        potions: Vec::new(),
        stats: CharacterStats::new(10, 5, 60),
        state: UniquenessState::Blank,
    }
}

/// The formation the equipped loadout is pitched against.
fn equipped_formation() -> Vec<EnemyEntry> {
    // Blunt force does nothing here at all, so the granted solar attack and
    // the item's poison are the only things that can reach it.
    let mut husk = EnemyEntry::new("Husk", 16, 2);
    husk.resistances.physical = DamageResponse::Immune;
    husk.magical_shield = 4;
    husk.physical_shield = 0;

    // Swings hard enough to break the player's physical shield in two rounds,
    // which is what opens the rebuild's gate.
    let brute = EnemyEntry::new("Brute", 34, 9);

    vec![husk, brute]
}

/// A focused attacker carrying a two-type loadout, on the edge of corruption.
fn mixed_player() -> PlayerCombatant {
    // The loadout is the point: every attack here fires each round, in order.
    let mut combatant = BattleCombatant::new(44, 12, 12, 0);
    combatant.attacks = vec![
        Attack {
            damage_type: DamageType::Physical,
            potency: 10,
        },
        Attack {
            damage_type: DamageType::Solar,
            potency: 12,
        },
    ];
    PlayerCombatant {
        autobattle: true,
        combatant,
        innates: Vec::new(),
        items: vec![Item::new(
            20,
            ItemArchetype::Physical,
            SetId::Singularity,
            Some(Slot::Body),
        )],
        pack: Vec::new(),
        potency_buff: 0,
        potions: Vec::new(),
        // Stability 40 puts the corruption margin at signature 60, which the
        // Wisp's hoard crosses on its own.
        stats: CharacterStats::new(10, 5, 40),
        state: UniquenessState::Blank,
    }
}

/// The formation the mixed loadout is pitched against.
///
/// Each enemy is hardened against exactly one of the player's two types, so
/// neither attack alone clears the fight: the Snake shrugs off physical and
/// needs the Solar, and the Gargoyle is outright immune to Solar and needs
/// the physical. That is what "immunities force a loadout" means in practice.
fn shadow_formation() -> Vec<EnemyEntry> {
    let mut wisp = EnemyEntry::new("Wisp", 4, 2);
    wisp.attacks = vec![Attack {
        damage_type: DamageType::Solar,
        potency: 2,
    }];
    // A guardian's hoard: enough essence to corrupt the player mid-fight.
    wisp.essence = Reward {
        solar: 30,
        lunar: 25,
    };

    let mut snake = EnemyEntry::new("Snake", 30, 3);
    // Blunt force barely scratches it, so the Solar attack is what counts.
    snake.resistances.physical = DamageResponse::Resistant(3);
    // ...but its venom lands on Health, past both shields.
    snake.innate_poison = Some(PoisonStatus {
        damage_per_tick: balance::POISON_DAMAGE_PER_TICK,
        rounds: balance::POISON_ROUNDS,
    });

    let mut gargoyle = EnemyEntry::new("Gargoyle", 34, 4);
    // Elemental attacks do nothing at all here: only the physical one lands.
    gargoyle.resistances.solar = DamageResponse::Immune;
    gargoyle.essence = Reward { solar: 8, lunar: 4 };

    vec![wisp, snake, gargoyle]
}

/// A stability investment: stays focused, never corrupts, reaches Unique.
fn stable_build() {
    println!("-- Stable build (stability 80, +20% energy item) --");
    let mut stats = CharacterStats::new(10, 5, 80);
    let mut uniqueness = UniquenessState::Blank;
    let mut items = vec![Item::new(
        20,
        ItemArchetype::Physical,
        SetId::Singularity,
        Some(Slot::Body),
    )];
    let enemies = [(6, 4), (8, 5), (10, 6), (12, 7), (14, 8)];

    for (round, (potency, defense)) in enemies.into_iter().enumerate() {
        let hero = combatant(12, 8, &stats, &uniqueness);
        let foe = Combatant::new(potency, defense, CharacterStats::new(0, 0, 50));
        let encounter = Encounter {
            name: "Stable Path",
            rewards: STANDARD_REWARDS,
        };
        let outcome = combat::resolve_combat(&hero, &foe, &encounter);
        if outcome.winner == Side::Attacker {
            rules::apply_reward(&mut stats, &outcome.reward, &items);
        }
        uniqueness = advance(&mut uniqueness, &stats, &mut items);
        report(round + 1, &hero, &stats, &uniqueness, &outcome);
    }
}

/// Runs hot for power: corrupts, gains bonus potency, rots its item, and
/// finally purifies with the Era 6 Elixir.
fn hot_build() {
    println!("-- Hot build (stability 30, physical item) --");
    let mut stats = CharacterStats::new(5, 5, 30);
    let mut uniqueness = UniquenessState::Blank;
    let mut items = vec![Item::new(
        0,
        ItemArchetype::Physical,
        SetId::Singularity,
        Some(Slot::Body),
    )];
    let enemies = [(6, 4), (8, 5), (10, 6), (12, 7), (14, 8), (10, 6)];

    for (round, (potency, defense)) in enemies.into_iter().enumerate() {
        let hero = combatant(12, 8, &stats, &uniqueness);
        let foe = Combatant::new(potency, defense, CharacterStats::new(0, 0, 50));
        let encounter = Encounter {
            name: "Hot Path",
            rewards: STANDARD_REWARDS,
        };
        let outcome = combat::resolve_combat(&hero, &foe, &encounter);
        if outcome.winner == Side::Attacker {
            rules::apply_reward(&mut stats, &outcome.reward, &[]);
        }
        uniqueness = advance(&mut uniqueness, &stats, &mut items);
        report(round + 1, &hero, &stats, &uniqueness, &outcome);

        if round == 4 {
            // The Era 6 Elixir: purification without resetting energy.
            uniqueness = rules::purify(&uniqueness).unwrap_or_else(|| uniqueness.clone());
            println!(
                "    -> Era 6 Elixir: purified, signature unchanged ({}), item condition stays at {}",
                stats.signature(),
                items.first().map_or(0, |item| item.condition)
            );
        }
    }
    println!(
        "    final: state={:?} signature={} condition={} (degradation is permanent)",
        uniqueness,
        stats.signature(),
        items.first().map_or(0, |item| item.condition)
    );
}

/// Crosses the threshold with a big essence grant while stability is low:
/// transforms, expires, then corrupts once it reverts.
fn threshold_runner() {
    println!("-- Threshold runner (stability 50, big essence jump) --");
    let mut stats = CharacterStats::new(30, 35, 50);
    let mut uniqueness = UniquenessState::Blank;
    let mut items: Vec<Item> = vec![];
    let enemies = [(8, 5), (10, 6), (10, 6), (12, 7)];

    for (round, (potency, defense)) in enemies.into_iter().enumerate() {
        let hero = combatant(12, 8, &stats, &uniqueness);
        let foe = Combatant::new(potency, defense, CharacterStats::new(0, 0, 50));
        let rewards = if round == 0 {
            // A guardian drops a hoard: one huge essence jump.
            [
                Reward {
                    solar: 25,
                    lunar: 15,
                },
                Reward {
                    solar: 15,
                    lunar: 25,
                },
            ]
        } else {
            STANDARD_REWARDS
        };
        let encounter = Encounter {
            name: "Threshold Path",
            rewards,
        };
        let outcome = combat::resolve_combat(&hero, &foe, &encounter);
        if outcome.winner == Side::Attacker {
            rules::apply_reward(&mut stats, &outcome.reward, &[]);
        }
        uniqueness = advance(&mut uniqueness, &stats, &mut items);
        report(round + 1, &hero, &stats, &uniqueness, &outcome);
    }
}

/// Builds a combatant snapshot from the current sim state.
fn combatant(
    potency: i32,
    defense: i32,
    stats: &CharacterStats,
    uniqueness: &UniquenessState,
) -> Combatant {
    Combatant {
        potency,
        defense,
        stats: *stats,
        state: uniqueness.clone(),
    }
}

/// Applies the same transition order as the ECS systems: degrade items
/// while corrupted, expire transformations, evaluate the uniqueness
/// threshold, then corruption.
fn advance(
    uniqueness: &mut UniquenessState,
    stats: &CharacterStats,
    items: &mut [Item],
) -> UniquenessState {
    if matches!(*uniqueness, UniquenessState::Corrupted) {
        rules::degrade_items(items, stats.degradation_rate());
    }
    if let Some(next) = rules::tick_transformed(uniqueness) {
        *uniqueness = next;
    }
    if let Some(next) = rules::uniqueness_transition(
        uniqueness,
        stats,
        TransformationKind::Solar,
        balance::DEFAULT_UNIQUE_ABILITY,
    ) {
        *uniqueness = next;
    }
    if let Some(next) = rules::corruption_transition(uniqueness, stats) {
        *uniqueness = next;
    }
    uniqueness.clone()
}

fn report(
    round: usize,
    hero: &Combatant,
    stats: &CharacterStats,
    uniqueness: &UniquenessState,
    outcome: &CombatOutcome,
) {
    let result = match outcome.winner {
        Side::Attacker => "win ",
        Side::Defender => "LOSS",
    };
    println!(
        "  round {}: {} | solar={:3} lunar={:3} stability={:3} | eff_pot={:3} def={:3} | {:?} | reward {:?}",
        round,
        result,
        stats.solar,
        stats.lunar,
        stats.stability,
        hero.effective_potency(),
        hero.effective_defense(),
        uniqueness,
        outcome.reward,
    );
}
