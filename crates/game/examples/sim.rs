//! Headless simulation harness for the energy/corruption/combat loop.
//!
//! Runs a scripted sequence of battles for three builds and prints the
//! energy/stability/state progression after each step. Uses only the pure
//! rules from the `game` crate, so it runs without ECS, rendering, or an
//! app: `cargo run -p game --example sim`.

use game::balance;
use game::combat::{self, CombatOutcome, Combatant, Encounter, Reward, Side};
use game::components::{Item, TransformationKind, UniquenessState};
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
}

/// A stability investment: stays focused, never corrupts, reaches Unique.
fn stable_build() {
    println!("-- Stable build (stability 80, +20% energy item) --");
    let mut stats = CharacterStats::new(10, 5, 80);
    let mut state = UniquenessState::Blank;
    let mut items = vec![Item::new(20)];
    let enemies = [(6, 4), (8, 5), (10, 6), (12, 7), (14, 8)];

    for (round, (potency, defense)) in enemies.into_iter().enumerate() {
        let hero = combatant(12, 8, &stats, &state);
        let foe = Combatant::new(potency, defense, CharacterStats::new(0, 0, 50));
        let encounter = Encounter {
            name: "Stable Path",
            rewards: STANDARD_REWARDS,
        };
        let outcome = combat::resolve_combat(&hero, &foe, &encounter);
        if outcome.winner == Side::Attacker {
            rules::apply_reward(&mut stats, &outcome.reward, &items);
        }
        state = advance(&mut state, &stats, &mut items);
        report(round + 1, &hero, &stats, &state, &outcome);
    }
}

/// Runs hot for power: corrupts, gains bonus potency, rots its item, and
/// finally purifies with the Era 6 Elixir.
fn hot_build() {
    println!("-- Hot build (stability 30, physical item) --");
    let mut stats = CharacterStats::new(5, 5, 30);
    let mut state = UniquenessState::Blank;
    let mut items = vec![Item::new(0)];
    let enemies = [(6, 4), (8, 5), (10, 6), (12, 7), (14, 8), (10, 6)];

    for (round, (potency, defense)) in enemies.into_iter().enumerate() {
        let hero = combatant(12, 8, &stats, &state);
        let foe = Combatant::new(potency, defense, CharacterStats::new(0, 0, 50));
        let encounter = Encounter {
            name: "Hot Path",
            rewards: STANDARD_REWARDS,
        };
        let outcome = combat::resolve_combat(&hero, &foe, &encounter);
        if outcome.winner == Side::Attacker {
            rules::apply_reward(&mut stats, &outcome.reward, &[]);
        }
        state = advance(&mut state, &stats, &mut items);
        report(round + 1, &hero, &stats, &state, &outcome);

        if round == 4 {
            // The Era 6 Elixir: purification without resetting energy.
            state = rules::purify(&state).unwrap_or_else(|| state.clone());
            println!(
                "    -> Era 6 Elixir: purified, signature unchanged ({}), item condition stays at {}",
                stats.signature(),
                items.first().map_or(0, |item| item.condition)
            );
        }
    }
    println!(
        "    final: state={:?} signature={} condition={} (degradation is permanent)",
        state,
        stats.signature(),
        items.first().map_or(0, |item| item.condition)
    );
}

/// Crosses the threshold with a big essence grant while stability is low:
/// transforms, expires, then corrupts once it reverts.
fn threshold_runner() {
    println!("-- Threshold runner (stability 50, big essence jump) --");
    let mut stats = CharacterStats::new(30, 35, 50);
    let mut state = UniquenessState::Blank;
    let mut items: Vec<Item> = vec![];
    let enemies = [(8, 5), (10, 6), (10, 6), (12, 7)];

    for (round, (potency, defense)) in enemies.into_iter().enumerate() {
        let hero = combatant(12, 8, &stats, &state);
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
        state = advance(&mut state, &stats, &mut items);
        report(round + 1, &hero, &stats, &state, &outcome);
    }
}

/// Builds a combatant snapshot from the current sim state.
fn combatant(
    potency: i32,
    defense: i32,
    stats: &CharacterStats,
    state: &UniquenessState,
) -> Combatant {
    Combatant {
        potency,
        defense,
        stats: *stats,
        state: state.clone(),
    }
}

/// Applies the same transition order as the ECS systems: degrade items
/// while corrupted, expire transformations, evaluate the uniqueness
/// threshold, then corruption.
fn advance(
    state: &mut UniquenessState,
    stats: &CharacterStats,
    items: &mut [Item],
) -> UniquenessState {
    if matches!(*state, UniquenessState::Corrupted) {
        rules::degrade_items(items, stats.degradation_rate());
    }
    if let Some(next) = rules::tick_transformed(state) {
        *state = next;
    }
    if let Some(next) = rules::uniqueness_transition(
        state,
        stats,
        TransformationKind::Solar,
        balance::DEFAULT_UNIQUE_ABILITY,
    ) {
        *state = next;
    }
    if let Some(next) = rules::corruption_transition(state, stats) {
        *state = next;
    }
    state.clone()
}

fn report(
    round: usize,
    hero: &Combatant,
    stats: &CharacterStats,
    state: &UniquenessState,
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
        state,
        outcome.reward,
    );
}
