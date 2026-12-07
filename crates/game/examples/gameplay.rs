//! A text-based proof of concept for the core gameplay loop.
//!
//! This is a presentation spike on top of the `game` core: it plays a run of
//! generated waves, resolving each fight through the real round-based combat
//! rules and then replaying the trace to the terminal with paced sleeps, so the
//! battle unfolds at a pace the eye can track. Waves keep coming — generated
//! deterministically from the wave index — until the player falls; winning one
//! drops a scripted item (the roster cycles), and equipping it (within weight
//! capacity) makes the next fight stronger. The epilogue reports how far the
//! run got. Nothing here re-implements combat — every number comes from the
//! core crate's rules.
//!
//! Run it with `cargo run -p game --example gameplay`, or pass `--fast` to skip
//! the pacing sleeps and watch the whole run resolve instantly.

use std::thread;
use std::time::Duration;

use game::balance;
use game::battle::{
    self, Attack, Battle, BattleCombatant, BattleResult, DamageType, EnemyEntry, ItemTrigger,
    PlayerCombatant, PoisonStatus, RoundLog, Strike,
};
use game::combat::effective_power_with_item_bonus;
use game::components::{Item, ItemArchetype, UniquenessState};
use game::itemization;
use game::items::{EffectKind, ItemEffect, potency_bonus};
use game::rules::CharacterStats;
use game::wave;

/// Pacing: pause between individual strikes within a round, in milliseconds.
const STRIKE_PAUSE_MS: u64 = 300;
/// Pacing: pause after a full round resolves, in milliseconds.
const ROUND_PAUSE_MS: u64 = 700;
/// The player's starting Health, rebuilt fresh for every battle.
const START_HEALTH: i32 = 40;
/// The player's starting magical shield.
const START_MAGICAL_SHIELD: i32 = 6;
/// The player's starting physical shield.
const START_PHYSICAL_SHIELD: i32 = 6;
/// The player's base weapon potency before any item shapes it.
const BASE_POTENCY: i32 = 10;
/// Base stability, set below 80 so the corruption margin (base + 20) sits
/// under the uniqueness threshold: the essence accrued across the run
/// corrupts before it ascends, and the purification charm or stability gear
/// in the roster is the answer. Side effect accepted: weight capacity is
/// `10 + base / 10`, so the run tightens.
const BASE_STABILITY: i32 = 60;
/// Mirrors the core's private `battle::PLAYER_NAME`, so strikes can be labeled
/// "You" instead of the raw source string.
const PLAYER_SOURCE: &str = "player";

/// The player state that carries from battle to battle.
///
/// The body (Health, shields, base attack) is rebuilt fresh for each fight; what
/// persists is the loadout, the accrued essence, and the lifecycle state.
#[derive(Debug)]
struct Run {
    /// Names of the items acquired, in order, for the end-of-run summary.
    acquired: Vec<&'static str>,
    /// The equipped loadout.
    items: Vec<Item>,
    /// Lifecycle state carried between fights.
    state: UniquenessState,
    /// Accrued energy and base stability.
    stats: CharacterStats,
}

/// One scripted item drop.
struct Loot {
    /// One-line description of what the item does, for the log.
    blurb: &'static str,
    /// The item itself.
    item: Item,
    /// Display name.
    name: &'static str,
}

/// One encounter: a generated wave's formation and the item it drops on defeat.
struct Stage {
    /// Enemies in the formation, frontmost first.
    foes: Vec<EnemyEntry>,
    /// The item this encounter drops on victory.
    loot: Loot,
    /// Display name.
    name: String,
}

impl Run {
    /// A fresh run: no items, no essence, at base stability.
    const fn new() -> Self {
        Self {
            acquired: Vec::new(),
            items: Vec::new(),
            state: UniquenessState::Blank,
            stats: CharacterStats::new(0, 0, BASE_STABILITY),
        }
    }
}

fn main() {
    let fast = std::env::args().any(|arg| arg == "--fast");
    run(fast);
}

/// The whole run: a banner, waves generated until a non-victory, and the
/// epilogue.
fn run(fast: bool) {
    banner();
    let mut run = Run::new();
    let cleared = play_run(&mut run, fast);
    epilogue(&run, cleared);
}

/// Plays wave after wave until a non-victory (defeat or stalemate) ends the
/// run. Returns the number of waves cleared — the run's score.
fn play_run(run: &mut Run, fast: bool) -> i32 {
    let mut index = 1;
    loop {
        pause(ROUND_PAUSE_MS, fast);
        let stage = stage_at(index);
        if !play_stage(run, &stage, fast) {
            return index - 1;
        }
        index += 1;
    }
}

/// Plays one encounter and returns whether the player won it.
fn play_stage(run: &mut Run, stage: &Stage, fast: bool) -> bool {
    print_stage_header(stage, run);
    let result = fight(run, stage, fast);
    print_result(result);
    if result != BattleResult::Victory {
        return false;
    }
    grant_loot(run, &stage.loot);
    true
}

/// Prints how the battle ended.
fn print_result(result: BattleResult) {
    match result {
        BattleResult::Victory => println!("  ** Victory **"),
        BattleResult::Defeat => println!("  ** Defeat ** — the run ends here."),
        BattleResult::Stalemate => println!("  ** Stalemate ** — both sides still stand."),
    }
}

/// Resolves one battle, replays its trace, and folds the outcome back into the
/// run. Returns the battle result.
fn fight(run: &mut Run, stage: &Stage, fast: bool) -> BattleResult {
    let before = run.stats.signature();
    let mut battle = Battle::new(player_combatant(run), stage.foes.clone());
    let result = battle::resolve_battle(&mut battle);
    for round in &battle.trace {
        print_round(round, fast);
    }
    println!(
        "  essence gained: {}",
        battle.player.stats.signature() - before
    );
    carry_back(run, battle);
    result
}

/// Builds the player's battle state from the carried-over run.
///
/// The body is fresh (full Health and shields); the loadout, essence, and
/// lifecycle state carry over. Effective stability folds the loadout's
/// modifiers into the stats the combat math reads, mirroring the ECS systems.
fn player_combatant(run: &Run) -> PlayerCombatant {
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
fn carry_back(run: &mut Run, battle: Battle) {
    run.stats.solar = battle.player.stats.solar;
    run.stats.lunar = battle.player.stats.lunar;
    run.state = battle.player.state;
    run.items = battle.player.items;
}

/// Adds the stage's loot to the loadout if it fits the weight capacity.
fn grant_loot(run: &mut Run, loot: &Loot) {
    let carried = itemization::total_weight(&run.items);
    let candidate = balance::archetype_weight(loot.item.archetype);
    let capacity = balance::weight_capacity(run.stats.stability);
    if carried + candidate > capacity {
        println!(
            "  acquired {} ({}) — too heavy ({}/{}), left behind",
            loot.name,
            loot.blurb,
            carried + candidate,
            capacity
        );
        return;
    }
    println!(
        "  acquired {} ({}) — equipped [{}/{} weight]",
        loot.name,
        loot.blurb,
        carried + candidate,
        capacity
    );
    run.items.push(loot.item.clone());
    run.acquired.push(loot.name);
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
    for strike in &round.strikes {
        print_strike(strike);
        pause(STRIKE_PAUSE_MS, fast);
    }
    for trigger in &round.item_triggers {
        print_trigger(trigger);
    }
    if round.state != UniquenessState::Blank {
        println!("     state: {:?}", round.state);
    }
    pause(ROUND_PAUSE_MS, fast);
}

/// Prints one strike, labeling the player's own as "You".
fn print_strike(strike: &Strike) {
    let who = if strike.source == PLAYER_SOURCE {
        "You"
    } else {
        strike.source.as_str()
    };
    println!(
        "    {:<7} {:<8} power {:>2} -> shield {:>2} · health {:>2}",
        who,
        type_name(strike.damage_type),
        strike.damage.power,
        strike.damage.shield,
        strike.damage.health,
    );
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
/// combat uses (energy factor + item potency + affinity), so the number climbs
/// as items are equipped.
fn strike_preview(run: &Run) -> i32 {
    let stats = CharacterStats::new(
        run.stats.solar,
        run.stats.lunar,
        itemization::effective_stability(run.stats.stability, &run.items),
    );
    let bonus = potency_bonus(&run.items)
        + itemization::affinity_bonus(&run.items).map_or(0, |affinity| affinity.potency_permilles);
    effective_power_with_item_bonus(BASE_POTENCY, &stats, &run.state, bonus)
}

/// A one-line description of an enemy: name, Health, and leading attack.
fn foe_line(foe: &EnemyEntry) -> String {
    let potency = foe.attacks.first().map_or(0, |attack| attack.potency);
    format!("{} — {} hp, potency {}", foe.name, foe.health, potency)
}

/// A one-line summary of the equipped loadout and its active affinity.
fn loadout_summary(run: &Run) -> String {
    let affinity = itemization::affinity_bonus(&run.items).map_or_else(
        || "none".to_owned(),
        |bonus| format!("{} (+{}‰)", bonus.name, bonus.potency_permilles),
    );
    format!("{} item(s) · affinity: {}", run.items.len(), affinity)
}

/// Prints the banner at the start of the run.
fn banner() {
    println!("==================================================");
    println!("        A TEXT POC OF THE GAMEPLAY LOOP");
    println!("==================================================");
    println!("Fight, win, loot an item, grow stronger. (--fast skips pacing.)");
}

/// Prints the end-of-run summary, with the waves cleared as the score.
fn epilogue(run: &Run, cleared: i32) {
    println!("\n=== RUN COMPLETE ===");
    println!("Waves cleared: {cleared} — the run ends here.");
    println!("Items acquired:");
    for name in &run.acquired {
        println!("  - {name}");
    }
    println!(
        "Essence: solar {} · lunar {} · signature {}",
        run.stats.solar,
        run.stats.lunar,
        run.stats.signature()
    );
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

/// Builds the encounter for wave `index`: the core's generated formation and
/// the roster drop the wave cycles to.
fn stage_at(index: i32) -> Stage {
    Stage {
        foes: wave::generate_wave(index).enemies,
        loot: roster_drop(index),
        name: format!("Wave {index}"),
    }
}

/// The scripted drop for wave `index`: the seven-item roster cycled by index,
/// so the loadout grows through the first waves and then plateaus against the
/// weight capacity as repeats start arriving "too heavy, left behind". The
/// stability item and the charm sit late in the first cycle: corruption
/// threatens around the time they arrive, so each one visibly answers it.
fn roster_drop(index: i32) -> Loot {
    match (index - 1).rem_euclid(7) {
        0 => iron_sword(),
        1 => arcane_focus(),
        2 => chaos_orb(),
        3 => wardstone(),
        4 => lodestone(),
        5 => era_6_elixir(),
        _ => venom_vial(),
    }
}

/// The potency drop that opens the growth curve.
fn iron_sword() -> Loot {
    drop(
        "Iron Sword",
        "+15% attack potency",
        ItemArchetype::Physical,
        EffectKind::Potency(150),
        0,
    )
}

/// The destabilizing potency artifact.
fn chaos_orb() -> Loot {
    drop(
        "Chaos Orb",
        "+25% attack potency, destabilizing",
        ItemArchetype::Artifact,
        EffectKind::Potency(250),
        30,
    )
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

/// The physical drop that anchors the corruption line with explicit
/// stability — the picked alternative to carrying the charm.
fn lodestone() -> Loot {
    drop(
        "Lodestone",
        "+10 stability",
        ItemArchetype::Physical,
        EffectKind::Stability(10),
        0,
    )
}

/// The magic drop that purifies corruption while equipped — the save moment.
fn era_6_elixir() -> Loot {
    drop(
        "Era 6 Elixir",
        "purifies corruption",
        ItemArchetype::Magic,
        EffectKind::Purify,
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
