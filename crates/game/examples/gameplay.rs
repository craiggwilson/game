//! A text-based proof of concept for the core gameplay loop and the sanctum
//! meta loop (`meta-progression`).
//!
//! This is a presentation spike on top of the `game` core: it plays a run of
//! generated waves, resolving each fight through the real round-based combat
//! rules and then replaying the trace to the terminal with paced sleeps, so the
//! battle unfolds at a pace the eye can track. Waves keep coming — generated
//! deterministically from the wave index — until the player falls; winning one
//! presents a 1-of-3 reward choice (seeded, milestone waves offer the fuller
//! pool and, every other one, an innate ability), and the example auto-picks
//! the best build among the options that fit — equipment first, then the pack. The
//! epilogue reports how far the run got and which rewards it took. Nothing
//! here re-implements combat — every number comes from the core crate's rules.
//!
//! The run lives inside the sanctum loop (design decision 11): run → defeat →
//! summary (waves reached, Artifact Shards earned) → spend menu (buy relics
//! and perks, choose a perk, start the next run) → repeat until quit. The save
//! slot persists to `savegame.json` — loaded at start, saved after each spend
//! and each run end. The core stays serde-free; this example owns the file's
//! format (design decision 8). A fresh save's first run replays the committed
//! arc: no unlocks, no perks, the base offer pool.
//!
//! Run it with `cargo run -p game --example gameplay`, or pass `--fast` to skip
//! the pacing sleeps and watch the whole run resolve instantly. The spend menu
//! reads stdin; EOF (a closed pipe) quits, so `--fast` runs are scriptable.
//!
//! The autobattle setting (`combat-agency`) is flipped in the spend menu with
//! `a` and defaults to on: on means interactive battles step round by round
//! with a between-round prompt that queues a potion (a number) for the start
//! of the next turn; off opens the full agency layer — designate a target (a
//! number), drink a potion immediately (`d` + a number), fire a carried
//! item's triggered effect (`f` + a number, `active-trigger-use`), or
//! continue. Either setting retreats between rounds with `r`, once per run
//! (`retreat`). `--fast` keeps the full-auto resolve regardless — no retreat
//! and no fired trigger are reachable in it — so the committed arc stays
//! reproducible and the probe harness never stalls.

use std::thread;
use std::time::Duration;

use game::balance;
use game::battle::{
    self, Battle, BattleCombatant, BattleResult, DamageType, EnemyEntry, ItemTrigger,
    PlayerCombatant, RoundLog, Strike,
};
use game::catalog;
use game::combat::effective_power_with_item_bonus;
use game::components::{Health, Item, UniquenessState};
use game::itemization;
use game::items::{EffectKind, chances, potency_bonus};
use game::meta::{self, PerkId, RelicId, SaveSlot};
use game::potions::{self, Potion, PotionId};
use game::reward::{self, InnateAbility, Rarity, RewardChoice, RewardKind};
use game::rng::battle_seed;
use game::rules::{self, CharacterStats};
use game::wave;
use serde::{Deserialize, Serialize};

/// The player's starting Health. Health persists across waves (attrition), so
/// this is the run's whole Health budget; a fresh run begins at it.
const START_HEALTH: i32 = 60;
/// The player's starting magical shield.
const START_MAGICAL_SHIELD: i32 = 6;
/// The player's starting physical shield.
const START_PHYSICAL_SHIELD: i32 = 6;
/// The player's base weapon potency before any item shapes it.
const BASE_POTENCY: i32 = 10;
/// Base stability, set below 80 so the corruption margin (base + 20) sits
/// under the uniqueness threshold: the essence accrued across the run
/// corrupts before it ascends, and the purification elixir or stability gear
/// in the offer pool is the answer. Side effect accepted: weight capacity is
/// `10 + base / 10`, so the run tightens.
const BASE_STABILITY: i32 = 60;
/// Mirrors the core's private `battle::PLAYER_NAME`, so strikes can be labeled
/// "You" instead of the raw source string.
const PLAYER_SOURCE: &str = "player";
/// Pacing: pause between individual strikes within a round, in milliseconds.
const STRIKE_PAUSE_MS: u64 = 300;
/// Pacing: pause after a full round resolves, in milliseconds.
const ROUND_PAUSE_MS: u64 = 700;
/// This frontend's fixed run seed. Offers are a pure function of this seed
/// and the wave index, so every run replays the same arc. Re-baselined by
/// the combat RNG layer (`combat-rng`, design D11): Craig's 2026-12-15
/// decision shipped a modest non-zero `ENEMY_CHANCES` placeholder profile so
/// the symmetric mechanics are live in shipped play, and the seed-0x55 arc
/// then cleared 12 waves and fell at wave 13. Re-baselined again by the
/// balance tuning (`balance-tuning`, design D1): the enemy chance profile
/// halved and the wave Health slope flattened (design D2 knobs 1 and 4),
/// and the seed-0x55 arc now clears 15 waves and falls at wave 16 — the run
/// corrupts at wave 5 (answered by wave 6's Purifying Locket), ascends to
/// Uniqueness by wave 6, Massive Rift completes at wave 5's reward, and the
/// auto-drink saves the run at wave 11 before the 3-foe waves grind the
/// budget down. History: 17/18 (pre-combat-rng) → 14/15 (the Rare-only
/// experiment) → 12/13 (the live enemy profile) → 15/16 (this baseline).
/// Change it to see a different offer stream (the tuning lever for the beat
/// timing).
const RUN_SEED: u64 = 0x55;

/// The player state that carries from battle to battle.
///
/// Health persists across waves — a run is attrition against its Health budget
/// (design decision 1, `persistent-health`). Shields and base attack are
/// rebuilt fresh for each fight; what also persists is the loadout, the pack,
/// the innate grants, the accrued essence, and the lifecycle state.
#[derive(Debug)]
struct Run {
    /// Names of every reward taken (items, innate abilities, and potions),
    /// in order, for the end-of-run summary.
    acquired: Vec<&'static str>,
    /// The autobattle setting: on means automatic rounds with the auto-drink
    /// policy and pause-and-queue potion access; off means round-stepping
    /// agency (designation + immediate between-round drinking) with the
    /// policy suppressed (design decisions 4/4a, `combat-agency`).
    autobattle: bool,
    /// Current Health, carried from fight to fight; a fresh run starts at
    /// `START_HEALTH` and the sanctum resets it.
    health: i32,
    /// Innate abilities awakened at milestones: permanent grants that are not
    /// items, folded into combat and stability by the core.
    innates: Vec<InnateAbility>,
    /// The equipped loadout.
    items: Vec<Item>,
    /// The backpack: items carried instead of equipped, folding their explicit
    /// effects as an aura.
    pack: Vec<Item>,
    /// A potency buff readied between waves: the next fight's rest-of-battle
    /// attack bonus (0 when none is readied).
    potency_buff: i32,
    /// The potion belt: carried consumables, capped by the balance capacity
    /// (design decision 2, `active-potion-use`).
    potions: Vec<Potion>,
    /// Whether the run's retreat is spent (design decision 2, `retreat`):
    /// once used between rounds it is refused for the rest of the run. The
    /// bound rides the run, not the core — the core stays presentation-
    /// agnostic.
    retreat_spent: bool,
    /// Lifecycle state carried between fights.
    state: UniquenessState,
    /// Accrued energy and base stability.
    stats: CharacterStats,
    /// The save slot's unlocked relics this run offers from: discovered
    /// relics join the milestone pool at Rare weight (design decision 10,
    /// `meta-progression`). Empty on a fresh save — the first run replays
    /// the committed arc.
    unlocked_relics: Vec<RelicId>,
}

/// One encounter: a generated wave's formation.
struct Stage {
    /// Enemies in the formation, frontmost first.
    foes: Vec<EnemyEntry>,
    /// Display name.
    name: String,
}

impl Run {
    /// A fresh run: no items, no essence, at base stability, full Health. The
    /// belt starts empty; [`begin_run`] fills it with the starting kit and any
    /// shop carry.
    const fn new() -> Self {
        Self {
            acquired: Vec::new(),
            autobattle: true,
            health: START_HEALTH,
            innates: Vec::new(),
            items: Vec::new(),
            pack: Vec::new(),
            potency_buff: 0,
            potions: Vec::new(),
            retreat_spent: false,
            state: UniquenessState::Blank,
            stats: CharacterStats::new(0, 0, BASE_STABILITY),
            unlocked_relics: Vec::new(),
        }
    }
}

fn main() {
    let fast = std::env::args().any(|arg| arg == "--fast");
    sanctum(fast);
}

/// The sanctum loop (design decision 11): run → defeat → summary (waves
/// reached, shards earned) → spend menu → repeat until quit. Death resets
/// the character; the save slot survives (design decision 1). The autobattle
/// setting (`combat-agency`) is a sanctum-level choice carried into each
/// run: on means automatic rounds with pause-and-queue potions, off means
/// round-stepping agency.
fn sanctum(fast: bool) {
    banner();
    let mut slot = load_slot();
    let mut chosen: Option<PerkId> = None;
    let mut autobattle = true;
    loop {
        let mut run = begin_run(&mut slot, chosen);
        run.autobattle = autobattle;
        let cleared = play_run(&mut run, fast);
        // The run's score is the waves it reached — the wave it fell on
        // counts, so the typical arc (falls at 12) earns the bootstrap.
        let earned = meta::shards_earned(cleared + 1);
        slot.shards += earned;
        save_slot(&slot);
        epilogue(&run, cleared, earned, slot.shards);
        if spend_menu(&mut slot, &mut chosen, &mut autobattle) == MenuExit::Quit {
            break;
        }
    }
}

/// Begins a run from the save slot: the unlocked relics set the offer pool
/// (design decision 10), the chosen perk rides the run's innate list from
/// wave one (design decision 9), and the belt takes the fixed starting kit
/// plus the shop carry — what does not fit stays in the carry for later runs
/// (design decision 4, `active-potion-use`).
fn begin_run(slot: &mut SaveSlot, chosen: Option<PerkId>) -> Run {
    let mut run = Run::new();
    run.unlocked_relics.clone_from(&slot.unlocked_relics);
    run.potions = potions::starting_kit();
    // The carry empties from the front while the belt has room; the rest
    // stays for later runs.
    while let Some(id) = slot.carried_potions.first().copied() {
        if !potions::carry(&mut run.potions, Potion::new(id)) {
            break;
        }
        slot.carried_potions.remove(0);
    }
    if !slot.carried_potions.is_empty() {
        println!(
            "\n{} shop potion(s) stay in the carry — the belt is full",
            slot.carried_potions.len()
        );
    }
    if let Some(perk) = chosen {
        let definition = meta::perk_definition(perk);
        run.innates.push(definition.innate);
        println!(
            "\nperk carried into the run: {} ({})",
            definition.innate.name, definition.innate.blurb
        );
    }
    run
}

/// Plays wave after wave until a defeat or stalemate ends the run. A retreat
/// repeats the wave instead of advancing it (design decision 1, `retreat`),
/// so the cleared count — the run's score — counts only waves won.
fn play_run(run: &mut Run, fast: bool) -> i32 {
    let mut index = 1;
    loop {
        pause(ROUND_PAUSE_MS, fast);
        let stage = stage_at(index);
        let result = play_stage(run, &stage, index, fast);
        if !run_continues(result) {
            return index - 1;
        }
        manage_between_waves(run);
        // A retreated wave repeats: the counter stays put, so the same
        // deterministic encounter is re-fought with the attrition it
        // carried out (design decision 1, `retreat`).
        if wave_advances(result) {
            index += 1;
        }
    }
}

/// The between-wave step (design decision 7, `active-potion-use`): the
/// carried potions in numbered menu lines, `s` or EOF continues — a `--fast`
/// run never stalls on the menu.
fn manage_between_waves(run: &mut Run) {
    if run.potions.is_empty() {
        return;
    }
    loop {
        print_belt_menu(run);
        let Some(line) = prompt_line() else {
            return;
        };
        match line.trim() {
            "" | "s" => return,
            input => use_potion(run, input),
        }
    }
}

/// Prints the between-wave menu: the carried Health, the readied buff, the
/// belt's potions in numbered lines, and the continue exit.
fn print_belt_menu(run: &Run) {
    println!("\n=== BETWEEN WAVES ===");
    println!(
        "Health: {}/{} · belt: {}",
        run.health,
        START_HEALTH,
        belt_summary(run)
    );
    if run.potency_buff > 0 {
        println!("  a potency buff is readied for the next fight");
    }
    for (index, potion) in run.potions.iter().enumerate() {
        let definition = potions::potion_definition(potion.id);
        println!(
            "  [{}] {} — {}",
            index + 1,
            definition.name,
            definition.blurb
        );
    }
    println!("  [s] continue to the next wave");
}

/// The belt's potions as display names, for the menu header.
fn belt_summary(run: &Run) -> String {
    run.potions
        .iter()
        .map(|potion| potions::potion_definition(potion.id).name)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Acts on a between-wave menu number: drinks the belt's potion at that
/// index. Healing restores Health capped at the budget; purifying cleanses
/// corruption and stays on the belt when there is none to cleanse; potency
/// readies the next fight's buff and stays on the belt when one is already
/// readied.
fn use_potion(run: &mut Run, input: &str) {
    let Some(number) = input.parse::<usize>().ok() else {
        println!("  ? not a command");
        return;
    };
    let Some(index) = number.checked_sub(1) else {
        println!("  ? not a command");
        return;
    };
    let Some(potion) = run.potions.get(index).copied() else {
        println!("  ? not a command");
        return;
    };
    match potion.id {
        PotionId::Healing => {
            let mut health = Health {
                current: run.health,
                max: START_HEALTH,
            };
            let restored = potions::heal(&mut health, balance::HEALING_POTION_RESTORE);
            run.health = health.current;
            potions::consume(&mut run.potions, index);
            println!("  you drink — +{restored} health (now {})", run.health);
        }
        PotionId::Purifying => match rules::purify(&run.state) {
            Some(state) => {
                run.state = state;
                potions::consume(&mut run.potions, index);
                println!("  you drink — the corruption cleanses");
            }
            None => println!("  there is no corruption to cleanse — the potion stays on the belt"),
        },
        PotionId::Potency => {
            if run.potency_buff > 0 {
                println!("  a potency buff is already readied — the potion stays on the belt");
                return;
            }
            run.potency_buff = balance::POTENCY_POTION_PERMILLES;
            potions::consume(&mut run.potions, index);
            println!("  you drink — the next fight strikes harder");
        }
    }
}

/// Plays one encounter and returns how it ended. The reward is victory-gated,
/// so a retreated wave carries none (design decision 1, `retreat`); the run
/// loop routes the result — only a victory advances the wave, a retreat
/// repeats it, and a defeat or stalemate ends the run.
fn play_stage(run: &mut Run, stage: &Stage, index: i32, fast: bool) -> BattleResult {
    print_stage_header(stage, run);
    if meta::is_shard_drop(index) {
        println!(
            "  ◆ an artifact shard glimmers at this depth — discovery credited at the run's end"
        );
    }
    let result = fight(run, stage, index, fast);
    print_result(result);
    if result == BattleResult::Victory {
        take_reward(run, index);
    }
    result
}

/// Whether a battle result keeps the run alive (design decision 1, `retreat`):
/// only defeat and stalemate end it — a retreat continues the run without the
/// wave's reward, repeating the wave, and a victory continues with the reward
/// choice.
const fn run_continues(result: BattleResult) -> bool {
    match result {
        BattleResult::Defeat | BattleResult::Stalemate => false,
        BattleResult::Retreated | BattleResult::Victory => true,
    }
}

/// Whether a battle result advances the wave counter (design decision 1,
/// `retreat`): only a victory does — a retreated wave repeats, re-fought from
/// the same index, and a defeat or stalemate ends the run before the counter
/// matters.
const fn wave_advances(result: BattleResult) -> bool {
    match result {
        BattleResult::Victory => true,
        BattleResult::Retreated | BattleResult::Defeat | BattleResult::Stalemate => false,
    }
}

/// Prints how the battle ended.
fn print_result(result: BattleResult) {
    match result {
        BattleResult::Victory => println!("  ** Victory **"),
        BattleResult::Defeat => println!("  ** Defeat ** — the run ends here."),
        BattleResult::Retreated => {
            println!("  ** Retreat ** — the wave's reward is forfeit; the wave repeats.");
        }
        BattleResult::Stalemate => println!("  ** Stalemate ** — both sides still stand."),
    }
}

/// Resolves one battle, replays its trace, and folds the outcome back into the
/// run. Returns the battle result.
///
/// Each fight is seeded from the run seed and the wave index
/// (design D2/D11, `combat-rng`), so the run's chance outcomes replay the
/// same arc. `--fast` keeps today's full-auto resolve regardless of the
/// autobattle setting: the probe harness must not stall on agency prompts,
/// and the committed arc stays reproducible. Interactive runs step through
/// [`fight_interactive`] instead.
fn fight(run: &mut Run, stage: &Stage, index: i32, fast: bool) -> BattleResult {
    let before = run.stats.signature();
    let mut battle = Battle::new_with_seed(
        player_combatant(run),
        stage.foes.clone(),
        battle_seed(RUN_SEED, index),
    );
    let result = if fast {
        battle.resolve()
    } else {
        fight_interactive(&mut battle, run)
    };
    if fast {
        for round in &battle.trace {
            print_round(round, fast);
        }
    }
    println!(
        "  essence gained: {}",
        battle.player.stats.signature() - before
    );
    carry_back(run, battle);
    result
}

/// Plays one battle round by round with between-round agency
/// (`combat-agency`): each round pauses before it resolves, and the player
/// may act first. With autobattling **off**, a number designates a standing
/// enemy as the volley's target, `d` + a number drinks a belt potion
/// immediately, and `f` + a number fires a carried item's triggered effect
/// (`active-trigger-use`); with it **on**, combat still auto-resolves but a
/// number queues a belt potion for the start of the next turn. In either
/// setting `r` retreats the battle (design decision 1, `retreat`) — the loop
/// stops and reports the retreat ending. Enter (or an empty line) steps to
/// the next round; on EOF the remaining rounds resolve without further
/// prompts, so a closed pipe never wedges the loop — and a retreat is never
/// reachable.
fn fight_interactive(battle: &mut Battle, run: &mut Run) -> BattleResult {
    let mut outcome = battle::RoundOutcome::Ongoing;
    while outcome == battle::RoundOutcome::Ongoing {
        print_battle_state(battle, run);
        if let Some(line) = prompt_line() {
            act_between_rounds(battle, run, line.trim());
        }
        // The retreat ends the fight between rounds: no further round
        // resolves, and the result is the retreat ending (design decision 4,
        // `retreat`).
        if battle.ended {
            return BattleResult::Retreated;
        }
        outcome = battle.resolve_round();
        if let Some(round) = battle.trace.last() {
            print_round(round, false);
        }
    }
    outcome.into()
}

/// Prints the between-round state: the upcoming round number, Health, the
/// standing formation, the belt, the fireable carried items (setting off),
/// the designation or queue, and the prompt's commands for the current
/// setting.
fn print_battle_state(battle: &Battle, run: &Run) {
    println!(
        "\n  -- round {} -- you {}/{} hp · sig {}",
        battle.round + 1,
        battle.player.combatant.health.current,
        battle.player.combatant.health.max,
        battle.player.stats.signature()
    );
    if run.autobattle {
        // On: numbers queue belt potions, so the formation is informational
        // and the belt carries the numbers.
        for foe in &battle.enemies {
            println!("  {} — {}hp", foe.entry.name, foe.combatant.health.current);
        }
        print_battle_belt(battle, "queue");
        if let Some(potion) = battle.queued_potion {
            println!(
                "  queued: {} — applies at the start of your next turn",
                potions::potion_definition(potion.id).name
            );
        }
        println!(
            "  [enter] next round · [number] queue a potion (applies next turn) · [r] retreat"
        );
    } else {
        // Off: numbers designate the standing formation (its position
        // maps to the enemy's stable id); `d` + a number drinks;
        // `f` + a number fires a carried item's trigger.
        for (index, foe) in battle.enemies.iter().enumerate() {
            let designated = if battle.designated_target == Some(foe.id) {
                " ← designated"
            } else {
                ""
            };
            println!(
                "  [{}] {} — {}hp{}",
                index + 1,
                foe.entry.name,
                foe.combatant.health.current,
                designated
            );
        }
        print_battle_belt(battle, "d");
        print_pack_triggers(battle);
        println!(
            "  [enter] next round · [number] designate a target · [d number] drink a potion · [f number] fire a carried item · [r] retreat"
        );
    }
}

/// Prints the belt's potions as numbered menu lines, each number prefixed
/// with `prefix` (empty for a direct queue, `d` for a drink command).
fn print_battle_belt(battle: &Battle, prefix: &str) {
    for (index, potion) in battle.player.potions.iter().enumerate() {
        let definition = potions::potion_definition(potion.id);
        println!(
            "  [{prefix}{index}] {} — {}",
            definition.name, definition.blurb
        );
    }
}

/// Prints the pack's fireable items as numbered `f` menu lines (design
/// decision 1, `active-trigger-use`): the 1-based number matches the `f`
/// command's, and items carry no name of their own, so each line describes
/// the triggered effect it holds. Items with no triggered effect are not
/// listed — firing one is refused.
fn print_pack_triggers(battle: &Battle) {
    for (index, item) in battle.player.pack.iter().enumerate() {
        if let Some(description) = trigger_description(item) {
            println!("  [f{}] {description}", index + 1);
        }
    }
}

/// A one-line description of a pack item's fireable trigger (design
/// decision 1, `active-trigger-use`): what its triggered effect does, or
/// `None` for an item with no triggered effect to fire.
fn trigger_description(item: &Item) -> Option<String> {
    item.effects.iter().find_map(|effect| match effect.kind {
        EffectKind::ApplyPoison(_) => Some(String::from("poisons the frontmost enemy")),
        EffectKind::RebuildShield { which, .. } => Some(format!("rebuilds the {which:?} shield")),
        _ => None,
    })
}

/// Acts on a between-round prompt line: `r` retreats the battle in either
/// setting (design decision 1, `retreat`); with autobattling on, a number
/// queues the belt potion at that index; with it off, `d` + a number drinks
/// immediately, `f` + a number fires the carried item's triggered effect
/// (design decision 1, `active-trigger-use`), and a bare number designates
/// the standing enemy at that position. An empty line continues to the next
/// round.
fn act_between_rounds(battle: &mut Battle, run: &mut Run, input: &str) {
    if input.is_empty() {
        return;
    }
    if input == "r" {
        retreat_from_battle(battle, run);
        return;
    }
    if run.autobattle {
        match menu_number(input) {
            Some(index) => queue_battle_potion(battle, index),
            None => println!("  ? not a command"),
        }
        return;
    }
    if let Some(index) = drink_command(input) {
        if battle.drink(index) {
            println!("  you drink — the effect lands now");
        } else {
            println!("  ? no potion on the belt there");
        }
        return;
    }
    if let Some(index) = fire_command(input) {
        fire_pack_item(battle, index);
        return;
    }
    match menu_number(input) {
        Some(index) => designate_battle_foe(battle, index),
        None => println!("  ? not a command"),
    }
}

/// Retreats the battle between rounds (design decisions 1/2, `retreat`): the
/// run's once-per-run retreat ends the fight — attrition and earned essence
/// carry as-is, the wave's reward is forfeit, and the wave repeats — and a
/// spent retreat is refused, leaving the battle and the run unchanged.
fn retreat_from_battle(battle: &mut Battle, run: &mut Run) {
    if run.retreat_spent {
        println!("  the retreat is spent — this run has no retreat left");
        return;
    }
    run.retreat_spent = true;
    battle.retreat();
    println!("  you retreat — the wave's reward is forfeit; the wave repeats");
}

/// Designates the standing enemy at menu position `index` (0-based) as the
/// volley's target. The formation partitions on kills, so the displayed
/// position maps to the enemy's stable [`game::battle::Enemy::id`].
fn designate_battle_foe(battle: &mut Battle, index: usize) {
    let Some(foe) = battle.enemies.get(index) else {
        println!("  ? no enemy standing there");
        return;
    };
    // Copied out so the designation can be set while the name prints.
    let (id, name) = (foe.id, foe.entry.name);
    battle.designate(id);
    println!("  designated target: {name}");
}

/// Queues the belt potion at `index` (0-based) for the start of the next
/// turn, reporting the refusal when the slot is occupied or the belt is
/// bare (design decision 4a, `combat-agency`).
fn queue_battle_potion(battle: &mut Battle, index: usize) {
    if battle.queue_potion(index) {
        println!("  potion queued — it applies at the start of your next turn");
    } else if battle.queued_potion.is_some() {
        println!("  a potion is already queued — it applies next turn");
    } else {
        println!("  ? no potion on the belt there");
    }
}

/// Fires the pack item at `index` (0-based) between rounds (design decision
/// 1, `active-trigger-use`): its triggered effect lands on the battle state
/// now with the effect's own targeting, and a missing or non-triggered
/// carried item is refused, leaving the battle unchanged. Firing never
/// spends the item — the once-per-round bound is this round's action
/// (design decision 2), so the reserve survives to fire again.
fn fire_pack_item(battle: &mut Battle, index: usize) {
    if battle.use_pack_item(index) {
        println!("  you fire the carried item — the effect lands now");
    } else if battle.player.pack.get(index).is_none() {
        println!("  ? no carried item there");
    } else {
        println!("  ? that carried item has no trigger to fire");
    }
}

/// The 1-based menu number a line carries as a 0-based index.
fn menu_number(input: &str) -> Option<usize> {
    input.parse::<usize>().ok()?.checked_sub(1)
}

/// The 0-based belt index of a `d N` drink command.
fn drink_command(input: &str) -> Option<usize> {
    let number = input.strip_prefix('d')?.trim().parse::<usize>().ok()?;
    number.checked_sub(1)
}

/// The 0-based pack index of an `f N` fire command (design decision 1,
/// `active-trigger-use`).
fn fire_command(input: &str) -> Option<usize> {
    let number = input.strip_prefix('f')?.trim().parse::<usize>().ok()?;
    number.checked_sub(1)
}

/// Builds the player's battle state from the carried-over run.
///
/// Health carries over from the previous fight (attrition); shields and base
/// attack are rebuilt fresh. The loadout, pack, innate grants, essence, and
/// lifecycle state carry over. Effective stability folds the loadout's, the
/// pack's aura, and the innates' modifiers into the stats the combat math
/// reads, mirroring the ECS systems.
fn player_combatant(run: &Run) -> PlayerCombatant {
    let mut combatant = BattleCombatant::new(
        run.health,
        START_MAGICAL_SHIELD,
        START_PHYSICAL_SHIELD,
        BASE_POTENCY,
    );
    // Attrition model: the carried Health is the current; the maximum stays the
    // run's budget, so the bar shows attrition and any future heal caps at full.
    combatant.health.max = START_HEALTH;
    let stats = CharacterStats::new(
        run.stats.solar,
        run.stats.lunar,
        itemization::effective_stability_with_innates(
            run.stats.stability,
            &run.items,
            &run.pack,
            &run.innates,
        ),
    );
    PlayerCombatant {
        autobattle: run.autobattle,
        combatant,
        innates: run.innates.clone(),
        items: run.items.clone(),
        pack: run.pack.clone(),
        potency_buff: run.potency_buff,
        potions: run.potions.clone(),
        stats,
        state: run.state.clone(),
    }
}

/// Carries the post-battle player state back into the run.
///
/// Health (the attrition budget), solar/lunar essence, the belt as the fight
/// left it (auto-drinks spent from it), and lifecycle state carry over; base
/// stability is left un-folded so effective stability is recomputed (not
/// compounded) each fight, and the readied potency buff dies with the battle
/// (design decision 3, `active-potion-use`). Takes the battle by value so the
/// loadout and state move across.
fn carry_back(run: &mut Run, battle: Battle) {
    run.health = battle.player.combatant.health.current;
    run.stats.solar = battle.player.stats.solar;
    run.stats.lunar = battle.player.stats.lunar;
    run.state = battle.player.state;
    run.items = battle.player.items;
    run.potions = battle.player.potions;
    run.potency_buff = 0;
}

/// The run's total luck: the loadout's fold — equipped and packed alike,
/// the same aggregation the combat chances use (design D8, `combat-rng`).
fn run_luck(run: &Run) -> i32 {
    chances(run.items.iter().chain(&run.pack)).luck
}

/// Generates the wave's seeded offers, prints them, and auto-picks: among the
/// options that fit (innates always fit; items face the equip check), the best
/// build — completing a set, then starting one, then anything — else the first
/// that packs, else the first — which the routing then reports as left behind.
/// The run's total luck rides the offer generation (design D8, `combat-rng`).
fn take_reward(run: &mut Run, index: i32) {
    let offers = reward::offer_rewards(RUN_SEED, index, &run.unlocked_relics, run_luck(run));
    println!("  reward choice:");
    for offer in &offers {
        println!("    {}", offer_line(offer));
    }
    let Some(chosen) = pick_offer(run, &offers) else {
        return;
    };
    println!("  → chose {}", offer_line(chosen));
    apply_choice(run, chosen);
}

/// The one-line display of an offer: its tier, name, and blurb.
fn offer_line(offer: &RewardChoice) -> String {
    let tier = match offer.rarity {
        Some(Rarity::Common) => "Common".to_owned(),
        Some(Rarity::Uncommon) => "Uncommon".to_owned(),
        Some(Rarity::Rare) => "Rare".to_owned(),
        None => "Innate".to_owned(),
    };
    format!("[{tier}] {} — {}", offer.name, offer.blurb)
}

/// The auto-pick: among the offers that fit the loadout (innate abilities
/// occupy no slot or weight, so they always fit), take the best build — one
/// that completes a set beats one that starts a set, which beats anything
/// that fits, ties keeping draw order. With no fit, the first that packs
/// (the pack has room), else the first offer — which [`apply_choice`] then
/// reports as left behind.
fn pick_offer<'a>(run: &Run, offers: &'a [RewardChoice]) -> Option<&'a RewardChoice> {
    let mut best: Option<(&'a RewardChoice, i32)> = None;
    for offer in offers {
        let fits = match &offer.reward {
            RewardKind::Innate(_) => true,
            RewardKind::Item(item) => {
                itemization::equip_rejection(&run.items, item, run.stats.stability).is_none()
            }
            // A potion fits while the belt has room (design decision 2,
            // `active-potion-use`); it scores nothing against a build.
            RewardKind::Potion(_) => run.potions.len() < balance::POTION_BELT_CAPACITY,
        };
        if !fits {
            continue;
        }
        let score = offer_build_score(run, offer);
        if best.is_none_or(|(_, best_score)| score > best_score) {
            best = Some((offer, score));
        }
    }
    if let Some((chosen, _)) = best {
        return Some(chosen);
    }
    // No fit exists past the first pass, so only items need the pack-fit
    // check here.
    offers
        .iter()
        .find(|offer| {
            matches!(&offer.reward, RewardKind::Item(_)) && itemization::can_pack(&run.pack)
        })
        .or_else(|| offers.first())
}

/// The build-aware score of an offer: 2 for equipping an item that completes
/// a set, 1 for equipping one that starts a set, and 0 otherwise. Only
/// equipped members count toward completion — carried members never complete
/// a set — and single-item sets (threshold below 2) never score: their power
/// is the item itself.
fn offer_build_score(run: &Run, offer: &RewardChoice) -> i32 {
    let RewardKind::Item(item) = &offer.reward else {
        return 0;
    };
    let threshold = catalog::definition(item.set).threshold;
    if threshold < 2 {
        return 0;
    }
    let equipped = run
        .items
        .iter()
        .filter(|worn| worn.set == item.set && worn.slot.is_some())
        .count();
    if equipped == threshold - 1 {
        return 2;
    }
    if equipped == 0 {
        return 1;
    }
    0
}

/// The reason an item was left behind, naming the failed constraint: which
/// slot is full at its capacity, the weight the loadout would exceed, or a
/// full pack (a slotless item's only home).
fn left_behind_reason(
    run: &Run,
    rejection: itemization::EquipRejection,
    weight: i32,
    capacity: i32,
) -> String {
    match rejection {
        itemization::EquipRejection::NoSlot => {
            let packed = balance::pack_capacity();
            format!("pack full ({packed}/{packed})")
        }
        itemization::EquipRejection::SlotFull(slot) => {
            let taken = itemization::slot_positions(&run.items, slot);
            let slot_capacity = balance::slot_capacity(slot);
            let plural = if slot_capacity == 1 { "slot" } else { "slots" };
            format!(
                "{} {plural} full ({taken}/{slot_capacity})",
                slot.to_string().to_lowercase()
            )
        }
        itemization::EquipRejection::Overweight => format!("too heavy ({weight}/{capacity})"),
    }
}

/// Applies the chosen reward: innate abilities awaken permanently; items
/// route through the core's equip check first, then the pack, and are left
/// behind only when neither accepts them (design decision 5, `backpack`);
/// potions belt, and a full belt leaves the potion behind (design decision
/// 2, `active-potion-use`).
fn apply_choice(run: &mut Run, offer: &RewardChoice) {
    match &offer.reward {
        RewardKind::Innate(ability) => {
            println!(
                "  awakened {} ({}) — permanent, weighs nothing",
                ability.name, ability.blurb
            );
            run.innates.push(*ability);
            run.acquired.push(ability.name);
        }
        RewardKind::Potion(potion) => take_potion(run, *potion),
        RewardKind::Item(item) => {
            let carried = itemization::total_weight(&run.items);
            let candidate = balance::archetype_weight(item.archetype);
            let capacity = balance::weight_capacity(run.stats.stability);
            if let Some(rejection) =
                itemization::equip_rejection(&run.items, item, run.stats.stability)
            {
                // The equip check failed: the pack takes the item when it
                // has room, and only a full pack leaves it behind.
                if itemization::can_pack(&run.pack) {
                    run.pack.push(item.clone());
                    run.acquired.push(offer.name);
                    println!(
                        "  acquired {} ({}) — squired in pack ({}/{})",
                        offer.name,
                        offer.blurb,
                        run.pack.len(),
                        balance::pack_capacity()
                    );
                    return;
                }
                println!(
                    "  acquired {} ({}) — {}, left behind",
                    offer.name,
                    offer.blurb,
                    left_behind_reason(run, rejection, carried + candidate, capacity)
                );
                return;
            }
            let handed = if item.two_handed { " (2-handed)" } else { "" };
            let worn = item
                .slot
                .map_or_else(|| "carried".to_owned(), |slot| slot.to_string());
            println!(
                "  acquired {} ({}) — equipped in {}{handed} [{}/{} weight]",
                offer.name,
                offer.blurb,
                worn,
                carried + candidate,
                capacity
            );
            run.items.push(item.clone());
            run.acquired.push(offer.name);
        }
    }
}

/// Belts the chosen potion, or reports the belt full and leaves it behind
/// (design decision 2, `active-potion-use`).
fn take_potion(run: &mut Run, potion: PotionId) {
    let definition = potions::potion_definition(potion);
    if potions::carry(&mut run.potions, Potion::new(potion)) {
        run.acquired.push(definition.name);
        println!(
            "  acquired {} ({}) — belted ({}/{})",
            definition.name,
            definition.blurb,
            run.potions.len(),
            balance::POTION_BELT_CAPACITY
        );
    } else {
        println!(
            "  acquired {} ({}) — belt full ({}/{}), left behind",
            definition.name,
            definition.blurb,
            run.potions.len(),
            balance::POTION_BELT_CAPACITY
        );
    }
}

/// Prints one resolved round: the player's snapshot, every strike, and any
/// triggered item effects, with pacing sleeps between them.
fn print_round(round: &RoundLog, fast: bool) {
    println!(
        "  round {} · you {}hp [phys {} · mag {}] · sig {} · {} foe(s) left",
        round.round,
        round.player_health,
        round.player_physical_shield,
        round.player_magical_shield,
        round.signature,
        round.enemies_remaining,
    );
    for drink in &round.auto_drinks {
        println!(
            "     you drink a healing potion — +{} health",
            drink.restored
        );
    }
    for drink in &round.queued_drinks {
        let definition = potions::potion_definition(drink.potion);
        if drink.restored > 0 {
            println!(
                "     you drink a {} — +{} health",
                definition.name, drink.restored
            );
        } else {
            println!("     you drink a {}", definition.name);
        }
    }
    for strike in &round.strikes {
        print_strike(strike);
        pause(STRIKE_PAUSE_MS, fast);
    }
    for dodge in &round.dodges {
        println!(
            "     {} dodges {} — the strike is nullified",
            who(dodge.attacker.as_str()),
            who(dodge.victim.as_str())
        );
    }
    for stun in &round.stuns {
        println!(
            "     {} is stunned — it holds its next attack",
            who(stun.target.as_str())
        );
    }
    for trigger in &round.item_triggers {
        print_trigger(trigger);
    }
    if round.state != UniquenessState::Blank {
        println!("     state: {:?}", round.state);
    }
    pause(ROUND_PAUSE_MS, fast);
}

/// Prints one strike, labeling the player's own as "You" and marking the
/// crits (`combat-rng`, design D5).
fn print_strike(strike: &Strike) {
    let crit = if strike.crit { " — crit!" } else { "" };
    println!(
        "    {:<7} {:<8} power {:>2} -> shield {:>2} · health {:>2}{crit}",
        who(strike.source.as_str()),
        type_name(strike.damage_type),
        strike.damage.power,
        strike.damage.shield,
        strike.damage.health,
    );
}

/// A combatant's name for the log, labeling the player's own as "You".
fn who(name: &str) -> &str {
    if name == PLAYER_SOURCE { "You" } else { name }
}

/// Prints one triggered item effect.
fn print_trigger(trigger: &ItemTrigger) {
    match trigger.kind {
        EffectKind::RebuildShield { .. } => println!(
            "     an item rebuilds {} shield on {}",
            trigger.restored, trigger.target
        ),
        EffectKind::ApplyPoison(_) => println!("     poison seeps into {}", trigger.target),
        other => println!("     item effect {:?} -> {}", other, trigger.target),
    }
}

/// Prints the encounter header: the stage name, the formation, and the loadout.
fn print_stage_header(stage: &Stage, run: &Run) {
    println!("\n=== {} ===", stage.name);
    for foe in &stage.foes {
        println!("  {}", foe_line(foe));
    }
    println!("  loadout: {}", loadout_summary(run));
    println!("  your strike lands for ~{}", strike_preview(run));
}

/// The power the player's base strike would land for with the current loadout.
///
/// A header preview of the growth: it re-runs the same per-mille fold the
/// combat uses (energy factor + item potency + innate grants + affinity +
/// set bonuses), so the number climbs as items and innate abilities are
/// taken.
fn strike_preview(run: &Run) -> i32 {
    let stats = CharacterStats::new(
        run.stats.solar,
        run.stats.lunar,
        itemization::effective_stability_with_innates(
            run.stats.stability,
            &run.items,
            &run.pack,
            &run.innates,
        ),
    );
    let bonus = potency_bonus(run.items.iter().chain(&run.pack))
        + reward::innate_potency(&run.innates)
        + itemization::affinity_bonus(&run.items).map_or(0, |affinity| affinity.potency_permilles)
        + catalog::set_potency_bonus(&run.items)
        + run.potency_buff;
    effective_power_with_item_bonus(BASE_POTENCY, &stats, &run.state, bonus)
}

/// A one-line description of an enemy: name, Health, and leading attack.
fn foe_line(foe: &EnemyEntry) -> String {
    let potency = foe.attacks.first().map_or(0, |attack| attack.potency);
    format!("{} — {} hp, potency {}", foe.name, foe.health, potency)
}

/// A one-line summary of the equipped loadout, the pack, the innate grants,
/// the active affinity, and the completed sets' bonuses.
fn loadout_summary(run: &Run) -> String {
    let affinity = itemization::affinity_bonus(&run.items).map_or_else(
        || "none".to_owned(),
        |bonus| format!("{} (+{}‰)", bonus.name, bonus.potency_permilles),
    );
    let sets = catalog::set_bonuses(&run.items);
    let sets = if sets.is_empty() {
        "none".to_owned()
    } else {
        sets.iter()
            .map(|active| format!("{} ({})", active.name, active.bonus))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "{} item(s) · {} packed · {} innate(s) · affinity: {} · sets: {}",
        run.items.len(),
        run.pack.len(),
        run.innates.len(),
        affinity,
        sets
    )
}

/// Prints the banner at the start of the run.
fn banner() {
    println!("==================================================");
    println!("        A TEXT POC OF THE GAMEPLAY LOOP");
    println!("==================================================");
    println!("Fight, win, choose 1-of-3 rewards, grow stronger. (--fast skips pacing.)");
    println!("The sanctum loop: run, fall, spend Artifact Shards, run again.");
}

// The save slot's persistence (design decision 8): one slot, one file. The
// core's `SaveSlot` is serde-free; this example owns the file's format, with
// the unlock identities as their display names.

/// The save file's path: one slot, one file.
const SAVE_PATH: &str = "savegame.json";

/// The save file's shape: the slot as plain JSON. The potion carry defaults
/// to empty, so a file from before the potion layer loads without losing
/// the rest of the slot.
#[derive(Deserialize, Serialize)]
struct SaveFile {
    #[serde(default)]
    carried_potions: Vec<String>,
    shards: i32,
    unlocked_perks: Vec<String>,
    unlocked_relics: Vec<String>,
}

/// Loads the save slot: the file when it parses, a fresh Blank otherwise —
/// a first run has nothing to unlock with.
fn load_slot() -> SaveSlot {
    let text = std::fs::read_to_string(SAVE_PATH);
    text.ok()
        .and_then(|raw| serde_json::from_str::<SaveFile>(&raw).ok())
        .map_or_else(load_fresh, load_saved)
}

/// The loaded slot, reported.
fn load_saved(file: SaveFile) -> SaveSlot {
    let slot = from_file(file);
    println!(
        "save loaded: {} shard(s) · {} relic(s) · {} perk(s) unlocked · {} potion(s) carried",
        slot.shards,
        slot.unlocked_relics.len(),
        slot.unlocked_perks.len(),
        slot.carried_potions.len()
    );
    slot
}

/// The fresh Blank: no save file, or one that will not parse.
fn load_fresh() -> SaveSlot {
    println!("no save found — a fresh Blank, nothing unlocked");
    SaveSlot::new()
}

/// Saves the slot after each spend and each run end; a failed write is
/// reported, never fatal.
fn save_slot(slot: &SaveSlot) {
    let result = serde_json::to_string_pretty(&to_file(slot))
        .map_err(std::io::Error::other)
        .and_then(|json| std::fs::write(SAVE_PATH, json));
    if let Err(error) = result {
        println!("  ! could not save {SAVE_PATH}: {error}");
    }
}

/// The slot as the file's shape.
fn to_file(slot: &SaveSlot) -> SaveFile {
    SaveFile {
        carried_potions: slot
            .carried_potions
            .iter()
            .map(|potion| potion_name(*potion).to_owned())
            .collect(),
        shards: slot.shards,
        unlocked_perks: slot
            .unlocked_perks
            .iter()
            .map(|perk| perk_name(*perk).to_owned())
            .collect(),
        unlocked_relics: slot
            .unlocked_relics
            .iter()
            .map(|relic| relic_name(*relic).to_owned())
            .collect(),
    }
}

/// The file as the slot; unknown names are ignored, so a format drift falls
/// back to the known unlocks rather than failing the load.
fn from_file(file: SaveFile) -> SaveSlot {
    SaveSlot {
        carried_potions: file
            .carried_potions
            .into_iter()
            .filter_map(|name| parse_potion(&name))
            .collect(),
        shards: file.shards,
        unlocked_perks: file
            .unlocked_perks
            .into_iter()
            .filter_map(|name| parse_perk(&name))
            .collect(),
        unlocked_relics: file
            .unlocked_relics
            .into_iter()
            .filter_map(|name| parse_relic(&name))
            .collect(),
    }
}

/// A relic's display name: the definition's name is the save's identity.
fn relic_name(relic: RelicId) -> &'static str {
    meta::relic_definition(relic).name
}

/// The relic a saved name refers to, if the catalog knows it.
fn parse_relic(name: &str) -> Option<RelicId> {
    meta::ALL_RELICS
        .into_iter()
        .find(|relic| relic_name(*relic) == name)
}

/// A perk's display name: its innate's name is the save's identity.
const fn perk_name(perk: PerkId) -> &'static str {
    meta::perk_definition(perk).innate.name
}

/// The perk a saved name refers to, if the catalog knows it.
fn parse_perk(name: &str) -> Option<PerkId> {
    meta::ALL_PERKS
        .into_iter()
        .find(|perk| perk_name(*perk) == name)
}

/// A potion's display name: its definition's name is the save's identity.
const fn potion_name(potion: PotionId) -> &'static str {
    potions::potion_definition(potion).name
}

/// The potion a saved name refers to, if the catalog knows it.
fn parse_potion(name: &str) -> Option<PotionId> {
    potions::ALL_POTIONS
        .into_iter()
        .find(|potion| potion_name(*potion) == name)
}

// The spend menu (design decision 11): the shard balance, the unlock
// catalog, the perk choice, and the run/quit exits.

/// The spend menu's exit: start the next run, or quit the sanctum.
#[derive(Debug, PartialEq, Eq)]
enum MenuExit {
    NextRun,
    Quit,
}

/// The spend menu: numbers buy (1–6 relics, 7–9 perks, 10–12 potions); an
/// owned perk's number instead chooses it for the next run. `s` starts the
/// next run, `q` quits, `a` toggles the autobattle setting the next run
/// fights with; EOF on input quits, so `--fast` runs are scriptable.
fn spend_menu(slot: &mut SaveSlot, chosen: &mut Option<PerkId>, autobattle: &mut bool) -> MenuExit {
    loop {
        print_spend_menu(slot, *chosen, *autobattle);
        let Some(line) = prompt_line() else {
            return MenuExit::Quit;
        };
        match line.trim() {
            "" => {}
            "a" => {
                *autobattle = !*autobattle;
                println!(
                    "  autobattle {}",
                    if *autobattle {
                        "on — combat resolves automatically"
                    } else {
                        "off — combat steps round by round"
                    }
                );
            }
            "q" => return MenuExit::Quit,
            "s" => return MenuExit::NextRun,
            input => apply_purchase(slot, chosen, input),
        }
    }
}

/// Prints the spend menu: the balance, the relic, perk, and potion catalogs
/// with their costs and states, the potion carry, the autobattle setting,
/// and the exits.
fn print_spend_menu(slot: &SaveSlot, chosen: Option<PerkId>, autobattle: bool) {
    println!("\n=== THE SANCTUM ===");
    println!("Artifact Shards: {}", slot.shards);
    println!("\nRelics — discovered era weapons; unlocked ones join the milestone offers:");
    for (index, relic) in meta::ALL_RELICS.into_iter().enumerate() {
        let definition = meta::relic_definition(relic);
        let state = if slot.unlocked_relics.contains(&relic) {
            "unlocked".to_owned()
        } else {
            format!("{} shards", definition.cost)
        };
        println!(
            "  [{}] {} — {} ({state})",
            index + 1,
            definition.name,
            definition.blurb
        );
    }
    println!("\nPerks — a chosen perk rides the next run's innates from wave one:");
    for (index, perk) in meta::ALL_PERKS.into_iter().enumerate() {
        let definition = meta::perk_definition(perk);
        let owned = slot.unlocked_perks.contains(&perk);
        let state = if owned {
            "owned".to_owned()
        } else {
            format!("{} shards", definition.cost)
        };
        let chosen_mark = if chosen == Some(perk) {
            " · chosen"
        } else {
            ""
        };
        println!(
            "  [{}] {} — {} ({state}){chosen_mark}",
            index + meta::ALL_RELICS.len() + 1,
            definition.innate.name,
            definition.innate.blurb
        );
    }
    println!("\nPotions — the repeatable lane: bought potions ride the next run's belt:");
    for (index, potion) in potions::ALL_POTIONS.into_iter().enumerate() {
        let definition = potions::potion_definition(potion);
        println!(
            "  [{}] {} — {} ({} shards)",
            index + meta::ALL_RELICS.len() + meta::ALL_PERKS.len() + 1,
            definition.name,
            definition.blurb,
            definition.cost
        );
    }
    println!(
        "\nCarry: {} potion(s) awaiting the next run's belt",
        slot.carried_potions.len()
    );
    println!(
        "\nAutobattle: {} — who acts in battle",
        if autobattle { "on" } else { "off" }
    );
    println!(
        "\n[s] start the next run · [q] quit · [a] toggle autobattle · a number buys (an owned perk is chosen)"
    );
}

/// Reads one menu line; `None` on EOF or a read failure — the menu quits.
fn prompt_line() -> Option<String> {
    let mut line = String::new();
    match std::io::stdin().read_line(&mut line) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(line),
    }
}

/// Acts on a menu number: 1–6 buy a relic, 7–9 buy a perk, 10–12 buy a
/// potion; an owned perk's number instead chooses it for the next run.
fn apply_purchase(slot: &mut SaveSlot, chosen: &mut Option<PerkId>, input: &str) {
    let Some(number) = input.parse::<usize>().ok() else {
        println!("  ? not a command");
        return;
    };
    let Some(index) = number.checked_sub(1) else {
        println!("  ? not a command");
        return;
    };
    if let Some(relic) = meta::ALL_RELICS.get(index) {
        buy_relic(slot, *relic);
        return;
    }
    let Some(perk) = meta::ALL_PERKS.get(index - meta::ALL_RELICS.len()) else {
        if let Some(potion) =
            potions::ALL_POTIONS.get(index - meta::ALL_RELICS.len() - meta::ALL_PERKS.len())
        {
            buy_potion(slot, *potion);
            return;
        }
        println!("  ? not a command");
        return;
    };
    if slot.unlocked_perks.contains(perk) {
        *chosen = Some(*perk);
        println!(
            "  chosen perk: {} — carried into the next run",
            meta::perk_definition(*perk).innate.name
        );
        return;
    }
    buy_perk(slot, *perk);
}

/// Buys a relic: the spend debits the balance, records the unlock, and
/// saves; a refusal names the failed rule.
fn buy_relic(slot: &mut SaveSlot, relic: RelicId) {
    let definition = meta::relic_definition(relic);
    if slot.unlocked_relics.contains(&relic) {
        println!("  {} is already unlocked", definition.name);
        return;
    }
    match meta::try_buy_relic(slot, relic) {
        Some(next) => {
            *slot = next;
            save_slot(slot);
            println!(
                "  unlocked {} — it now joins the milestone offers",
                definition.name
            );
        }
        None => println!(
            "  cannot unlock {} — {} shards needed",
            definition.name, definition.cost
        ),
    }
}

/// Buys a perk: the spend debits the balance, records the unlock, and saves;
/// a refusal names the failed rule.
fn buy_perk(slot: &mut SaveSlot, perk: PerkId) {
    let definition = meta::perk_definition(perk);
    match meta::try_buy_perk(slot, perk) {
        Some(next) => {
            *slot = next;
            save_slot(slot);
            println!(
                "  unlocked {} ({}) — choose it with its number to carry it",
                definition.innate.name, definition.innate.blurb
            );
        }
        None => println!(
            "  cannot unlock {} — {} shards needed",
            definition.innate.name, definition.cost
        ),
    }
}

/// Buys a potion: the repeatable lane (design decision 4,
/// `active-potion-use`) — each purchase debits the cost and carries one more
/// into the next run's belt; a refusal names the failed rule.
fn buy_potion(slot: &mut SaveSlot, potion: PotionId) {
    let definition = potions::potion_definition(potion);
    match meta::try_buy_potion(slot, potion) {
        Some(next) => {
            *slot = next;
            save_slot(slot);
            println!(
                "  bought {} ({}) — carried into the next run ({} in the carry)",
                definition.name,
                definition.blurb,
                slot.carried_potions.len()
            );
        }
        None => println!(
            "  cannot buy {} — {} shards needed",
            definition.name, definition.cost
        ),
    }
}

/// Prints the end-of-run summary (design decision 11): the waves cleared as
/// the score, the rewards taken as the ledger, and the Artifact Shards the
/// run's depth earned — credited to the save.
fn epilogue(run: &Run, cleared: i32, earned: i32, balance: i32) {
    println!("\n=== RUN COMPLETE ===");
    println!("Waves cleared: {cleared} — the run ends here.");
    println!("Rewards taken:");
    for name in &run.acquired {
        println!("  - {name}");
    }
    println!(
        "Essence: solar {} · lunar {} · signature {}",
        run.stats.solar,
        run.stats.lunar,
        run.stats.signature()
    );
    println!("Artifact Shards earned: {earned} — balance {balance}, saved.");
}

/// Sleeps for `millis` unless running in fast mode.
fn pause(millis: u64, fast: bool) {
    if !fast && millis > 0 {
        thread::sleep(Duration::from_millis(millis));
    }
}

/// The lower-case name of a damage type, for the battle log.
fn type_name(kind: DamageType) -> String {
    format!("{kind:?}").to_lowercase()
}

/// Builds the encounter for wave `index`: the core's generated formation.
fn stage_at(index: i32) -> Stage {
    Stage {
        foes: wave::generate_wave(index).enemies,
        name: format!("Wave {index}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::components::{ItemArchetype, SetId, Slot};
    use game::items::{ItemEffect, ShieldKind};

    /// An item offer wearing `slot` in the given set.
    fn offer(name: &'static str, set: SetId, slot: Slot) -> RewardChoice {
        RewardChoice {
            blurb: "test item",
            name,
            rarity: Some(Rarity::Common),
            reward: RewardKind::Item(Item::new(0, ItemArchetype::Magic, set, Some(slot))),
        }
    }

    /// A slotless item offer: only the pack takes it.
    fn carry_offer(name: &'static str, set: SetId) -> RewardChoice {
        RewardChoice {
            blurb: "test carry",
            name,
            rarity: Some(Rarity::Common),
            reward: RewardKind::Item(Item::new(0, ItemArchetype::Magic, set, None)),
        }
    }

    /// A loadout item in the given set, occupying `slot`.
    fn worn(set: SetId, slot: Slot) -> Item {
        Item::new(0, ItemArchetype::Magic, set, Some(slot))
    }

    #[test]
    fn completing_a_set_beats_starting_one() {
        // One Massive Rift member is equipped: the offered member that
        // completes it (2 points) beats a fitting item that starts a
        // different set (1 point) and an innate, which always fits but
        // scores nothing.
        let mut run = Run::new();
        run.items.push(worn(SetId::MassiveRift, Slot::Hand));
        let innate = RewardChoice {
            blurb: "test innate",
            name: "Test Innate",
            rarity: None,
            reward: RewardKind::Innate(InnateAbility {
                blurb: "test innate",
                name: "Test Innate",
                potency_permilles: 0,
                stability: 0,
            }),
        };
        let offers = [
            offer("starter", SetId::DeepSea, Slot::Ring),
            innate,
            offer("completer", SetId::MassiveRift, Slot::Ring),
        ];
        let chosen = pick_offer(&run, &offers);
        assert_eq!(chosen.map(|offer| offer.name), Some("completer"));
    }

    #[test]
    fn ties_keep_draw_order() {
        // Both offers start a set: equal scores keep the earlier draw.
        let run = Run::new();
        let offers = [
            offer("first", SetId::DeepSea, Slot::Ring),
            offer("second", SetId::Blightbound, Slot::Body),
        ];
        let chosen = pick_offer(&run, &offers);
        assert_eq!(chosen.map(|offer| offer.name), Some("first"));
    }

    #[test]
    fn single_item_sets_never_score() {
        // The Era 6 Relics set is single-item: its offer never scores as a
        // completion or a start, so the Massive Rift starter wins.
        let run = Run::new();
        let offers = [
            offer("elixir", SetId::Era6Relics, Slot::Ring),
            offer("starter", SetId::MassiveRift, Slot::Ring),
        ];
        let chosen = pick_offer(&run, &offers);
        assert_eq!(chosen.map(|offer| offer.name), Some("starter"));
    }

    #[test]
    fn the_pack_fallback_is_unchanged() {
        // Nothing fits the loadout (slotless offers): the pack takes the
        // first one, exactly as before the build-aware ordering.
        let run = Run::new();
        let offers = [
            carry_offer("first charm", SetId::DeepSea),
            carry_offer("second charm", SetId::Petrificant),
        ];
        let chosen = pick_offer(&run, &offers);
        assert_eq!(chosen.map(|offer| offer.name), Some("first charm"));
    }

    #[test]
    fn health_persists_across_a_fight() {
        // A fresh run opens at the full Health budget.
        let mut run = Run::new();
        assert_eq!(run.health, START_HEALTH);

        // The carried Health is the combatant's current and the budget is its
        // maximum, so the bar shows attrition; shields open full regardless of
        // the carried Health (they are a per-wave buffer, design decision 1).
        run.health = START_HEALTH - 15;
        let combatant = player_combatant(&run);
        assert_eq!(combatant.combatant.health.current, START_HEALTH - 15);
        assert_eq!(combatant.combatant.health.max, START_HEALTH);
        assert_eq!(
            combatant.combatant.physical_shield.current,
            START_PHYSICAL_SHIELD
        );
        assert_eq!(
            combatant.combatant.magical_shield.current,
            START_MAGICAL_SHIELD
        );
    }

    #[test]
    fn carry_back_writes_the_fights_ending_health_home() {
        // A fight's ending Health is what carries into the next fight.
        let mut run = Run::new();
        let mut battle = Battle::new(player_combatant(&run), stage_at(1).foes.clone());
        battle.player.combatant.health.current = 17;
        carry_back(&mut run, battle);
        assert_eq!(run.health, 17);
    }

    /// A potion offer for the routing tests.
    fn potion_offer(potion: PotionId) -> RewardChoice {
        let definition = potions::potion_definition(potion);
        RewardChoice {
            blurb: definition.blurb,
            name: definition.name,
            rarity: Some(Rarity::Common),
            reward: RewardKind::Potion(potion),
        }
    }

    /// A run whose belt holds `count` healing potions.
    fn run_with_belt(count: usize) -> Run {
        let mut run = Run::new();
        for _ in 0..count {
            run.potions.push(Potion::new(PotionId::Healing));
        }
        run
    }

    #[test]
    fn a_potion_reward_belts_while_the_belt_has_room() {
        // The routing takes the potion onto the belt (design decision 2,
        // `active-potion-use`): the auto-picker fits it, and applying it
        // belts it and records it in the ledger.
        let mut run = Run::new();
        let offers = [potion_offer(PotionId::Healing)];
        let chosen = pick_offer(&run, &offers);
        assert_eq!(chosen.map(|offer| offer.name), Some("Healing Potion"));
        apply_choice(&mut run, chosen.expect("the pick"));
        assert_eq!(run.potions.len(), 1);
        assert_eq!(run.acquired, vec!["Healing Potion"]);
    }

    #[test]
    fn a_full_belt_leaves_the_potion_behind() {
        // Belt full: the potion does not fit the auto-picker's first pass;
        // the first-offer fallback still picks it, and applying it reports
        // the belt full — the offer is left behind, mirroring the pack rule.
        let mut run = run_with_belt(balance::POTION_BELT_CAPACITY);
        let offers = [potion_offer(PotionId::Potency)];
        let chosen = pick_offer(&run, &offers).expect("the first-offer fallback");
        apply_choice(&mut run, chosen);
        assert_eq!(run.potions.len(), balance::POTION_BELT_CAPACITY);
        assert!(run.acquired.is_empty());
    }

    #[test]
    fn between_wave_drinking_restores_health_capped_at_the_budget() {
        // The between-wave step heals through the core rule: a wounded run
        // closes the gap up to START_HEALTH and never overshoots it, and the
        // spent potion leaves the belt.
        let mut run = run_with_belt(1);
        run.health = START_HEALTH - 30;
        use_potion(&mut run, "1");
        assert_eq!(run.health, START_HEALTH - 10);
        assert!(run.potions.is_empty());

        let mut full = run_with_belt(1);
        full.health = START_HEALTH;
        use_potion(&mut full, "1");
        assert_eq!(full.health, START_HEALTH);
    }

    #[test]
    fn the_purifying_potion_stays_on_the_belt_without_corruption() {
        // Purification refuses — without spending the potion — on a state
        // the rule cannot cleanse, and cleanses a corrupted one.
        let mut run = run_with_belt(1);
        run.potions[0] = Potion::new(PotionId::Purifying);
        use_potion(&mut run, "1");
        assert_eq!(run.potions.len(), 1);

        run.state = UniquenessState::Corrupted;
        use_potion(&mut run, "1");
        assert_eq!(run.state, UniquenessState::Blank);
        assert!(run.potions.is_empty());
    }

    #[test]
    fn a_readied_potency_buff_fights_and_spends() {
        // The between-wave potency potion readies the next fight's buff;
        // the fight's combatant carries it, and the buff dies with the
        // battle (design decision 3, `active-potion-use`).
        let mut run = run_with_belt(1);
        run.potions[0] = Potion::new(PotionId::Potency);
        use_potion(&mut run, "1");
        assert_eq!(run.potency_buff, balance::POTENCY_POTION_PERMILLES);
        assert!(run.potions.is_empty());

        let mut battle = Battle::new(player_combatant(&run), stage_at(1).foes.clone());
        assert_eq!(
            battle.player.potency_buff,
            balance::POTENCY_POTION_PERMILLES
        );
        carry_back(&mut run, battle);
        assert_eq!(run.potency_buff, 0);
    }

    #[test]
    fn a_second_potency_potion_stays_on_the_belt_while_one_is_readied() {
        // One buff at a time: the second potion refuses without spending.
        let mut run = run_with_belt(2);
        run.potions[0] = Potion::new(PotionId::Potency);
        run.potions[1] = Potion::new(PotionId::Potency);
        use_potion(&mut run, "1");
        use_potion(&mut run, "2");
        assert_eq!(run.potions.len(), 1);
    }

    #[test]
    fn the_begin_run_fills_the_belt_from_the_kit_and_the_carry() {
        // The starting kit plus the shop carry ride the belt from wave one;
        // what does not fit stays in the carry for later runs (design
        // decision 4, `active-potion-use`).
        let mut slot = SaveSlot {
            carried_potions: vec![PotionId::Healing, PotionId::Potency],
            shards: 0,
            unlocked_perks: Vec::new(),
            unlocked_relics: Vec::new(),
        };
        let run = begin_run(&mut slot, None);
        // The kit's two potions plus one carried potion fill the belt.
        assert_eq!(run.potions.len(), balance::POTION_BELT_CAPACITY);
        assert_eq!(slot.carried_potions, vec![PotionId::Potency]);
    }

    // The combat-agency front layer (design decisions 2, 3, 4a): the
    // between-round commands and the queue refusal.

    /// A battle for the agency-command tests: the run's setting shapes the
    /// command routing, and wave 3's formation gives two standing enemies.
    fn agency_battle(autobattle: bool) -> (Run, Battle) {
        let mut run = Run::new();
        run.autobattle = autobattle;
        let battle = Battle::new(player_combatant(&run), stage_at(3).foes.clone());
        (run, battle)
    }

    #[test]
    fn the_between_round_commands_parse() {
        // A bare number is a 1-based menu index; `d` + a number is a belt
        // index; `f` + a number is a pack index (design decision 1,
        // `active-trigger-use`); anything else is not a command.
        assert_eq!(menu_number("1"), Some(0));
        assert_eq!(menu_number("12"), Some(11));
        assert_eq!(menu_number("0"), None);
        assert_eq!(menu_number("x"), None);
        assert_eq!(drink_command("d2"), Some(1));
        assert_eq!(drink_command("d 2"), Some(1));
        assert_eq!(drink_command("2"), None);
        assert_eq!(drink_command("dx"), None);
        assert_eq!(fire_command("f2"), Some(1));
        assert_eq!(fire_command("f 2"), Some(1));
        assert_eq!(fire_command("2"), None);
        assert_eq!(fire_command("fx"), None);
    }

    #[test]
    fn with_agency_off_a_number_designates_and_a_drink_command_drinks() {
        // The off-mode routing: a number designates the standing enemy at
        // that position (by its stable id), and `d` + a number drinks the
        // belt potion immediately.
        let (mut run, mut battle) = agency_battle(false);
        let second_id = battle.enemies.get(1).map_or(0, |foe| foe.id);
        act_between_rounds(&mut battle, &mut run, "2");
        assert_eq!(battle.designated_target, Some(second_id));

        battle.player.potions = vec![Potion::new(PotionId::Healing)];
        battle.player.combatant.health.current -= 30;
        let hurt = battle.player.combatant.health.current;
        act_between_rounds(&mut battle, &mut run, "d1");
        assert_eq!(
            battle.player.combatant.health.current,
            hurt + balance::HEALING_POTION_RESTORE
        );
        assert!(battle.player.potions.is_empty());
    }

    #[test]
    fn with_autobattle_on_a_number_queues_and_a_second_queue_is_refused() {
        // The on-mode routing: a number queues the belt potion for the next
        // turn, and queuing while the slot is occupied is refused with the
        // belt unchanged.
        let (mut run, mut battle) = agency_battle(true);
        battle.player.potions = vec![
            Potion::new(PotionId::Potency),
            Potion::new(PotionId::Healing),
        ];
        act_between_rounds(&mut battle, &mut run, "1");
        assert_eq!(
            battle.queued_potion.map(|potion| potion.id),
            Some(PotionId::Potency)
        );
        act_between_rounds(&mut battle, &mut run, "2");
        // The refusal left the queue and the belt unchanged: only the first
        // potion left it.
        assert_eq!(
            battle.queued_potion.map(|potion| potion.id),
            Some(PotionId::Potency)
        );
        assert_eq!(battle.player.potions.len(), 1);
    }

    // The active-use layer (design decisions 1/2/3, `active-trigger-use`):
    // the agency setting's fire command, its refusals, and the autobattle
    // gate.

    /// A carried item with one physical rebuild of `amount` — the test's
    /// trigger, built inline since items carry no name of their own.
    fn pack_rebuild(amount: i32) -> Item {
        let mut item = Item::new(0, ItemArchetype::Physical, SetId::Singularity, None);
        item.effects.push(ItemEffect {
            kind: EffectKind::RebuildShield {
                amount,
                which: ShieldKind::Physical,
            },
            when: None,
        });
        item
    }

    #[test]
    fn a_fire_command_fires_a_carried_trigger() {
        // The agency setting's fire routing (design decision 1,
        // `active-trigger-use`): `f` + a number fires the pack item's
        // triggered effect now — a rebuild restores the targeted shield
        // toward its maximum — and firing never spends the item, so the
        // reserve survives to fire again.
        let (mut run, mut battle) = agency_battle(false);
        battle.player.pack = vec![pack_rebuild(3)];
        battle.player.combatant.physical_shield.current = 2;

        act_between_rounds(&mut battle, &mut run, "f1");

        assert_eq!(battle.player.combatant.physical_shield.current, 5);
        assert_eq!(battle.player.pack.len(), 1, "firing never spends the item");
    }

    #[test]
    fn a_fire_command_refuses_a_missing_or_non_triggered_item() {
        // The refusals leave the battle unchanged: a missing position has no
        // carried item, and an item with no triggered effect has nothing to
        // fire.
        let (mut run, mut battle) = agency_battle(false);
        battle.player.pack = vec![Item::new(
            0,
            ItemArchetype::Physical,
            SetId::Singularity,
            None,
        )];
        battle.player.combatant.physical_shield.current = 2;
        let before = battle.player.combatant.physical_shield.current;

        act_between_rounds(&mut battle, &mut run, "f1");
        act_between_rounds(&mut battle, &mut run, "f9");

        assert_eq!(battle.player.combatant.physical_shield.current, before);
        assert_eq!(battle.player.pack.len(), 1);
    }

    #[test]
    fn firing_is_not_offered_while_autobattling() {
        // Design decision 3 gates firing with the rest of the agency layer:
        // while autobattling, `f` + a number is not a command, and the
        // carried trigger stays dormant.
        let (mut run, mut battle) = agency_battle(true);
        battle.player.pack = vec![pack_rebuild(3)];
        battle.player.combatant.physical_shield.current = 2;

        act_between_rounds(&mut battle, &mut run, "f1");

        assert_eq!(
            battle.player.combatant.physical_shield.current, 2,
            "the trigger stays dormant while autobattling"
        );
    }

    // The retreat layer (design decisions 1/2, `retreat`): the between-round
    // command in both settings, the once-per-run bound, the carried attrition
    // and essence, and the routing that keeps the run alive while repeating
    // the retreated wave.

    #[test]
    fn a_retreat_spends_the_runs_retreat_and_a_second_is_refused() {
        // Both settings reach the retreat through the between-round prompt:
        // the first `r` ends the battle mid-fight and spends the run's
        // retreat, and a second attempt is refused with the battle and the
        // run unchanged.
        for autobattle in [false, true] {
            let (mut run, mut battle) = agency_battle(autobattle);
            let round = battle.round;
            let trace_len = battle.trace.len();

            act_between_rounds(&mut battle, &mut run, "r");

            // The battle ends as retreated: neither side eliminated, and the
            // trace stays exactly as the resolved rounds left it.
            assert!(battle.ended);
            assert!(!battle.enemies.is_empty());
            assert!(battle.player.combatant.health.current > 0);
            assert_eq!(battle.trace.len(), trace_len);
            assert!(run.retreat_spent);

            // The refusal leaves the battle and the run unchanged.
            act_between_rounds(&mut battle, &mut run, "r");
            assert_eq!(battle.round, round);
            assert_eq!(battle.trace.len(), trace_len);
            assert!(run.retreat_spent);
        }
    }

    #[test]
    fn a_retreat_keeps_the_attrition_and_the_earned_essence() {
        // Arrange: a mid-fight run between rounds — resolved until the first
        // kill lands its essence, Health attrited, the formation still
        // standing.
        let mut run = Run::new();
        let mut battle = Battle::new(player_combatant(&run), stage_at(3).foes.clone());
        let mut rounds = 0;
        while battle.player.stats.solar == 0 && rounds < balance::MAX_BATTLE_ROUNDS {
            assert_eq!(battle.resolve_round(), battle::RoundOutcome::Ongoing);
            rounds += 1;
        }
        assert!(
            rounds < balance::MAX_BATTLE_ROUNDS,
            "the first kill lands well inside the round cap"
        );
        let (health, essence) = (
            battle.player.combatant.health.current,
            battle.player.stats.solar,
        );

        // Act: the player retreats, and the fight carries back into the run.
        act_between_rounds(&mut battle, &mut run, "r");
        carry_back(&mut run, battle);

        // Assert: the attrition carries as-is and the earned essence is kept.
        assert_eq!(run.health, health);
        assert_eq!(run.stats.solar, essence);
        assert!(run.retreat_spent);
    }

    #[test]
    fn only_defeat_and_stalemate_end_the_run() {
        // The routing the run loop applies (design decision 1, `retreat`): a
        // retreat continues the run — repeating its wave — while the reward
        // stays victory-gated in `play_stage`, so a retreated wave carries
        // none; only defeat and stalemate end the run.
        assert!(run_continues(BattleResult::Victory));
        assert!(run_continues(BattleResult::Retreated));
        assert!(!run_continues(BattleResult::Defeat));
        assert!(!run_continues(BattleResult::Stalemate));
    }

    #[test]
    fn a_retreat_repeats_the_wave_only_a_victory_advances_it() {
        // The repeat routing (design decision 1, `retreat`): a retreated wave
        // does not advance the counter — the same index re-fights the same
        // deterministic encounter with the attrition it carried out — while
        // only a victory advances; a defeat or stalemate ends the run before
        // the counter matters.
        assert!(!wave_advances(BattleResult::Retreated));
        assert!(wave_advances(BattleResult::Victory));
        assert!(!wave_advances(BattleResult::Defeat));
        assert!(!wave_advances(BattleResult::Stalemate));
    }
}
