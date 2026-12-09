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

use std::thread;
use std::time::Duration;

use game::balance;
use game::battle::{
    self, Battle, BattleCombatant, BattleResult, DamageType, EnemyEntry, ItemTrigger,
    PlayerCombatant, RoundLog, Strike,
};
use game::catalog;
use game::combat::effective_power_with_item_bonus;
use game::components::{Item, UniquenessState};
use game::itemization;
use game::items::{EffectKind, potency_bonus};
use game::meta::{self, PerkId, RelicId, SaveSlot};
use game::reward::{self, InnateAbility, Rarity, RewardChoice, RewardKind};
use game::rules::CharacterStats;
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
/// and the wave index, so every run replays the same arc. Under the
/// persistent-health re-tune the seed-0x55 arc clears 11 waves and falls at
/// wave 12: Massive Rift completes early, the run corrupts at wave 5, the Era
/// 6 Elixir is answered at wave 11's reward, and the character ascends to
/// Uniqueness at wave 12 before attrition ends the run. Change it to see a
/// different offer stream (the tuning lever for the corruption and Uniqueness
/// beat timing).
const RUN_SEED: u64 = 0x55;

/// The player state that carries from battle to battle.
///
/// Health persists across waves — a run is attrition against its Health budget
/// (design decision 1, `persistent-health`). Shields and base attack are
/// rebuilt fresh for each fight; what also persists is the loadout, the pack,
/// the innate grants, the accrued essence, and the lifecycle state.
#[derive(Debug)]
struct Run {
    /// Names of every reward taken (items and innate abilities), in order, for
    /// the end-of-run summary.
    acquired: Vec<&'static str>,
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
    /// A fresh run: no items, no essence, at base stability, full Health.
    const fn new() -> Self {
        Self {
            acquired: Vec::new(),
            health: START_HEALTH,
            innates: Vec::new(),
            items: Vec::new(),
            pack: Vec::new(),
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
/// the character; the save slot survives (design decision 1).
fn sanctum(fast: bool) {
    banner();
    let mut slot = load_slot();
    let mut chosen: Option<PerkId> = None;
    loop {
        let mut run = begin_run(&slot, chosen);
        let cleared = play_run(&mut run, fast);
        // The run's score is the waves it reached — the wave it fell on
        // counts, so the typical arc (falls at 12) earns the bootstrap.
        let earned = meta::shards_earned(cleared + 1);
        slot.shards += earned;
        save_slot(&slot);
        epilogue(&run, cleared, earned, slot.shards);
        if spend_menu(&mut slot, &mut chosen) == MenuExit::Quit {
            break;
        }
    }
}

/// Begins a run from the save slot: the unlocked relics set the offer pool
/// (design decision 10), and the chosen perk rides the run's innate list
/// from wave one (design decision 9).
fn begin_run(slot: &SaveSlot, chosen: Option<PerkId>) -> Run {
    let mut run = Run::new();
    run.unlocked_relics.clone_from(&slot.unlocked_relics);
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

/// Plays wave after wave until a non-victory (defeat or stalemate) ends the
/// run. Returns the number of waves cleared — the run's score.
fn play_run(run: &mut Run, fast: bool) -> i32 {
    let mut index = 1;
    loop {
        pause(ROUND_PAUSE_MS, fast);
        let stage = stage_at(index);
        if !play_stage(run, &stage, index, fast) {
            return index - 1;
        }
        index += 1;
    }
}

/// Plays one encounter, presents the post-victory reward choice, and returns
/// whether the player won it.
fn play_stage(run: &mut Run, stage: &Stage, index: i32, fast: bool) -> bool {
    print_stage_header(stage, run);
    if meta::is_shard_drop(index) {
        println!(
            "  ◆ an artifact shard glimmers at this depth — discovery credited at the run's end"
        );
    }
    let result = fight(run, stage, fast);
    print_result(result);
    if result != BattleResult::Victory {
        return false;
    }
    take_reward(run, index);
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
        combatant,
        innates: run.innates.clone(),
        items: run.items.clone(),
        pack: run.pack.clone(),
        stats,
        state: run.state.clone(),
    }
}

/// Carries the post-battle player state back into the run.
///
/// Health (the attrition budget), solar/lunar essence, and lifecycle state
/// carry over; base stability is left un-folded so effective stability is
/// recomputed (not compounded) each fight. Takes the battle by value so the
/// loadout and state move across.
fn carry_back(run: &mut Run, battle: Battle) {
    run.health = battle.player.combatant.health.current;
    run.stats.solar = battle.player.stats.solar;
    run.stats.lunar = battle.player.stats.lunar;
    run.state = battle.player.state;
    run.items = battle.player.items;
}

/// Generates the wave's seeded offers, prints them, and auto-picks: among the
/// options that fit (innates always fit; items face the equip check), the best
/// build — completing a set, then starting one, then anything — else the first
/// that packs, else the first — which the routing then reports as left behind.
fn take_reward(run: &mut Run, index: i32) {
    let offers = reward::offer_rewards(RUN_SEED, index, &run.unlocked_relics);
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
/// behind only when neither accepts them (design decision 5, `backpack`).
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
        + catalog::set_potency_bonus(&run.items);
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

/// The save file's shape: the slot as plain JSON.
#[derive(Deserialize, Serialize)]
struct SaveFile {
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
        "save loaded: {} shard(s) · {} relic(s) · {} perk(s) unlocked",
        slot.shards,
        slot.unlocked_relics.len(),
        slot.unlocked_perks.len()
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

// The spend menu (design decision 11): the shard balance, the unlock
// catalog, the perk choice, and the run/quit exits.

/// The spend menu's exit: start the next run, or quit the sanctum.
#[derive(Debug, PartialEq, Eq)]
enum MenuExit {
    NextRun,
    Quit,
}

/// The spend menu: numbers buy (1–6 relics, 7–9 perks); an owned perk's
/// number instead chooses it for the next run. `s` starts the next run, `q`
/// quits; EOF on input quits, so `--fast` runs are scriptable.
fn spend_menu(slot: &mut SaveSlot, chosen: &mut Option<PerkId>) -> MenuExit {
    loop {
        print_spend_menu(slot, *chosen);
        let Some(line) = prompt_line() else {
            return MenuExit::Quit;
        };
        match line.trim() {
            "" => {}
            "q" => return MenuExit::Quit,
            "s" => return MenuExit::NextRun,
            input => apply_purchase(slot, chosen, input),
        }
    }
}

/// Prints the spend menu: the balance, the relic and perk catalogs with
/// their costs and states, and the exits.
fn print_spend_menu(slot: &SaveSlot, chosen: Option<PerkId>) {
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
    println!("\n[s] start the next run · [q] quit · a number buys (an owned perk is chosen)");
}

/// Reads one menu line; `None` on EOF or a read failure — the menu quits.
fn prompt_line() -> Option<String> {
    let mut line = String::new();
    match std::io::stdin().read_line(&mut line) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(line),
    }
}

/// Acts on a menu number: 1–6 buy a relic, 7–9 buy a perk; an owned perk's
/// number instead chooses it for the next run.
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
}
