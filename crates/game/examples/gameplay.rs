//! A text-based proof of concept for the core gameplay loop.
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
//! Run it with `cargo run -p game --example gameplay`, or pass `--fast` to skip
//! the pacing sleeps and watch the whole run resolve instantly.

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
use game::reward::{self, InnateAbility, Rarity, RewardChoice, RewardKind};
use game::rules::CharacterStats;
use game::wave;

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
/// and the wave index, so every run replays the same arc. The seed was tuned
/// for the weight-only arc — corrupted wave 5, elixir wave 6, saved wave 7,
/// fell wave 13; body-part slots and the Deep Sea Charm each shifted the
/// offer stream without moving the ending: the seed-0x55 arc answers the
/// Era 6 Elixir at wave 2's reward, corrupts at wave 5, saves via Uniqueness
/// during wave 6, and falls at wave 7. (The charm is offered three times but
/// never picked in seven waves: auto-pick prefers equipment-fit, and the
/// loadout always has room.) Change it to see a different one (the tuning
/// lever for the corruption beat timing).
const RUN_SEED: u64 = 0x55;

/// The player state that carries from battle to battle.
///
/// The body (Health, shields, base attack) is rebuilt fresh for each fight; what
/// persists is the loadout, the pack, the innate grants, the accrued essence,
/// and the lifecycle state.
#[derive(Debug)]
struct Run {
    /// Names of every reward taken (items and innate abilities), in order, for
    /// the end-of-run summary.
    acquired: Vec<&'static str>,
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
}

/// One encounter: a generated wave's formation.
struct Stage {
    /// Enemies in the formation, frontmost first.
    foes: Vec<EnemyEntry>,
    /// Display name.
    name: String,
}

impl Run {
    /// A fresh run: no items, no essence, at base stability.
    const fn new() -> Self {
        Self {
            acquired: Vec::new(),
            innates: Vec::new(),
            items: Vec::new(),
            pack: Vec::new(),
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
/// The body is fresh (full Health and shields); the loadout, pack, innate
/// grants, essence, and lifecycle state carry over. Effective stability folds
/// the loadout's, the pack's aura, and the innates' modifiers into the stats
/// the combat math reads, mirroring the ECS systems.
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
/// Only solar/lunar essence and lifecycle state carry over; base stability is
/// left un-folded so effective stability is recomputed (not compounded) each
/// fight. Takes the battle by value so the loadout and state move across.
fn carry_back(run: &mut Run, battle: Battle) {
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
    let offers = reward::offer_rewards(RUN_SEED, index);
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
}

/// Prints the end-of-run summary, with the waves cleared as the score and the
/// rewards taken as the ledger.
fn epilogue(run: &Run, cleared: i32) {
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
}
