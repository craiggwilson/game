//! The generated run: wave formations from the core, the seeded reward
//! offers, and carry-forward state.
//!
//! Ported from the text POC (`crates/game/examples/gameplay.rs`) so the window
//! tells the same story with the same numbers. Pure data and rules glue only —
//! no rendering, no pacing.

use game::balance;
use game::battle::{Battle, BattleCombatant, EnemyEntry, PlayerCombatant};
use game::catalog;
use game::combat::effective_power_with_item_bonus;
use game::components::{Health, Item, UniquenessState};
use game::itemization;
use game::items::{chances, potency_bonus};
use game::potions::{self, Potion, PotionId};
use game::reward::{self, InnateAbility, Rarity, RewardChoice, RewardKind};
use game::rules::{self, CharacterStats};
use game::wave;

/// Pacing: pause between individual strikes within a round, in milliseconds.
pub const STRIKE_PAUSE_MS: u64 = 300;
/// Pacing: pause after a full round resolves, in milliseconds.
pub const ROUND_PAUSE_MS: u64 = 700;
/// The player's starting Health. Health persists across waves (attrition), so
/// this is the run's whole Health budget; a fresh run begins at it.
pub const START_HEALTH: i32 = 60;
/// The player's starting magical shield.
pub const START_MAGICAL_SHIELD: i32 = 6;
/// The player's starting physical shield.
pub const START_PHYSICAL_SHIELD: i32 = 6;
/// The player's base weapon potency before any item shapes it.
pub const BASE_POTENCY: i32 = 10;
/// Base stability, set below 80 so the corruption margin (base + 20) sits
/// under the uniqueness threshold: the essence accrued across the run
/// corrupts before it ascends, and the purification elixir or stability gear
/// in the offer pool is the answer. Side effect accepted: weight capacity is
/// `10 + base / 10`, so the run tightens.
const BASE_STABILITY: i32 = 60;
/// Mirrors the core's private `battle::PLAYER_NAME`, so strikes can be labeled
/// "You" instead of the raw source string.
pub const PLAYER_SOURCE: &str = "player";
/// This frontend's fixed run seed, the same tuned seed as the text POC: the
/// offer stream replays the same arcs, and which one this run lives depends
/// on the picks the player makes. Change it for a different offer stream.
pub const RUN_SEED: u64 = 0x55;

/// One encounter: a generated wave's formation.
pub struct Stage {
    /// Enemies in the formation, frontmost first.
    pub foes: Vec<EnemyEntry>,
    /// Display name.
    pub name: String,
}

/// The player state that carries from battle to battle.
///
/// Health persists across waves — a run is attrition against its Health budget
/// (design decision 1, `persistent-health`). Shields and base attack are
/// rebuilt fresh for each fight; what also persists is the loadout, the innate
/// grants, the accrued essence, the potion belt, and the lifecycle state.
pub struct Run {
    /// Names of every reward taken (items, innate abilities, and potions), in
    /// order, for the end-of-run summary.
    pub acquired: Vec<&'static str>,
    /// The autobattle setting: on means automatic rounds with the auto-drink
    /// policy and pause-and-queue potion access; off means stepped playback
    /// with in-combat designation and immediate drinking, and the policy
    /// suppressed (design decisions 4/4a, `combat-agency`).
    pub autobattle: bool,
    /// Current Health, carried from fight to fight; a fresh run starts at
    /// `START_HEALTH`.
    pub health: i32,
    /// Innate abilities awakened at milestones: permanent grants that are not
    /// items, folded into combat and stability by the core.
    pub innates: Vec<InnateAbility>,
    /// The equipped loadout.
    pub items: Vec<Item>,
    /// The backpack: items carried instead of equipped, folding their explicit
    /// effects as an aura.
    pub pack: Vec<Item>,
    /// A potency buff readied between waves: the next fight's rest-of-battle
    /// attack bonus (0 when none is readied).
    pub potency_buff: i32,
    /// The potion belt: carried consumables, capped by the balance capacity
    /// (design decision 2, `active-potion-use`).
    pub potions: Vec<Potion>,
    /// Whether the run's retreat is spent (design decision 2, `retreat`):
    /// once used between rounds it is refused for the rest of the run. The
    /// bound rides the run, not the core — the core stays presentation-
    /// agnostic.
    pub retreat_spent: bool,
    /// Lifecycle state carried between fights.
    pub state: UniquenessState,
    /// Accrued energy and base stability.
    pub stats: CharacterStats,
}

impl Run {
    /// A fresh run: no items, no essence, at base stability, full Health, and
    /// the fixed starting kit on the belt (design decision 4,
    /// `active-potion-use`).
    pub fn new() -> Self {
        Self {
            acquired: Vec::new(),
            autobattle: true,
            health: START_HEALTH,
            innates: Vec::new(),
            items: Vec::new(),
            pack: Vec::new(),
            potency_buff: 0,
            potions: potions::starting_kit(),
            retreat_spent: false,
            state: UniquenessState::Blank,
            stats: CharacterStats::new(0, 0, BASE_STABILITY),
        }
    }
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

/// Applies the chosen reward to the run and returns the log line describing
/// what happened.
///
/// Innate abilities awaken permanently; items route through the core's equip
/// check first, then the pack, and are left behind only when neither accepts
/// them (design decision 5, `backpack`); potions belt, and a full belt leaves
/// the potion behind (design decision 2, `active-potion-use`).
pub fn apply_choice(run: &mut Run, offer: &RewardChoice) -> String {
    match &offer.reward {
        RewardKind::Innate(ability) => {
            run.innates.push(*ability);
            run.acquired.push(ability.name);
            format!(
                "awakened {} ({}) — permanent, weighs nothing",
                ability.name, ability.blurb
            )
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
                    return format!(
                        "acquired {} ({}) — squired in pack ({}/{})",
                        offer.name,
                        offer.blurb,
                        run.pack.len(),
                        balance::pack_capacity()
                    );
                }
                return format!(
                    "acquired {} ({}) — {}, left behind",
                    offer.name,
                    offer.blurb,
                    left_behind_reason(run, rejection, carried + candidate, capacity)
                );
            }
            run.items.push(item.clone());
            run.acquired.push(offer.name);
            let handed = if item.two_handed { " (2-handed)" } else { "" };
            let worn = item
                .slot
                .map_or_else(|| "carried".to_owned(), |slot| slot.to_string());
            format!(
                "acquired {} ({}) — equipped in {}{handed} [{}/{} weight]",
                offer.name,
                offer.blurb,
                worn,
                carried + candidate,
                capacity
            )
        }
    }
}

/// Belts the chosen potion and returns the log line describing the outcome;
/// a full belt leaves the potion behind (design decision 2,
/// `active-potion-use`).
fn take_potion(run: &mut Run, potion: PotionId) -> String {
    let definition = potions::potion_definition(potion);
    if potions::carry(&mut run.potions, Potion::new(potion)) {
        run.acquired.push(definition.name);
        format!(
            "acquired {} ({}) — belted ({}/{})",
            definition.name,
            definition.blurb,
            run.potions.len(),
            balance::POTION_BELT_CAPACITY
        )
    } else {
        format!(
            "acquired {} ({}) — belt full ({}/{}), left behind",
            definition.name,
            definition.blurb,
            run.potions.len(),
            balance::POTION_BELT_CAPACITY
        )
    }
}

/// The one-line reason a manage-phase move was rejected, naming the failed
/// constraint for the banner: which slot is full at its capacity, the weight
/// the loadout would exceed, a full pack, or a slotless item's refusal.
pub fn move_rejection_reason(
    run: &Run,
    rejection: itemization::MoveRejection,
    candidate: &Item,
) -> String {
    match rejection {
        itemization::MoveRejection::NoSuchItem => "nothing at that position".to_owned(),
        itemization::MoveRejection::PackFull => {
            let packed = balance::pack_capacity();
            format!("pack full ({packed}/{packed})")
        }
        itemization::MoveRejection::Equip(itemization::EquipRejection::NoSlot) => {
            "no slot — stays carried".to_owned()
        }
        itemization::MoveRejection::Equip(rejection) => {
            let carried = itemization::total_weight(&run.items);
            let candidate_weight = balance::archetype_weight(candidate.archetype);
            let capacity = balance::weight_capacity(run.stats.stability);
            left_behind_reason(run, rejection, carried + candidate_weight, capacity)
        }
    }
}

/// A one-line display of an item for the manage lists: its slot (or
/// "carried"), archetype, condition, and the two-handed mark. Items carry
/// no name of their own, so the display is their identity.
pub fn item_line(item: &Item) -> String {
    let slot = item
        .slot
        .map_or_else(|| "carried".to_owned(), |slot| slot.to_string());
    let archetype = format!("{:?}", item.archetype).to_lowercase();
    let handed = if item.two_handed { " · 2-handed" } else { "" };
    format!("{slot} · {archetype} · {}%{handed}", item.condition)
}

/// Carries the post-battle player state back into the run.
///
/// Only solar/lunar essence, the belt as the fight left it (auto-drinks spent
/// from it), and lifecycle state carry over; base stability is left un-folded
/// so effective stability is recomputed (not compounded) each fight, and the
/// readied potency buff dies with the battle (design decision 3,
/// `active-potion-use`). Takes the battle by value so the loadout and state
/// move across.
pub fn carry_back(run: &mut Run, battle: Battle) {
    run.health = battle.player.combatant.health.current;
    run.stats.solar = battle.player.stats.solar;
    run.stats.lunar = battle.player.stats.lunar;
    run.state = battle.player.state;
    run.items = battle.player.items;
    run.potions = battle.player.potions;
    run.potency_buff = 0;
}

/// Uses the potion at belt index `index` between waves, returning the log
/// line describing what happened (design decision 7, `active-potion-use`).
///
/// Healing restores Health capped at the run's budget; purifying cleanses
/// corruption and is refused — without spending the potion — on any other
/// state; potency readies the next fight's buff and is refused while one is
/// already readied.
pub fn use_potion(run: &mut Run, index: usize) -> String {
    let Some(potion) = run.potions.get(index).copied() else {
        return "no potion at that position".to_owned();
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
            format!("you drink — +{restored} health (now {})", run.health)
        }
        PotionId::Purifying => match rules::purify(&run.state) {
            Some(state) => {
                run.state = state;
                potions::consume(&mut run.potions, index);
                "you drink — the corruption cleanses".to_owned()
            }
            None => "no corruption to cleanse — the potion stays on the belt".to_owned(),
        },
        PotionId::Potency => {
            if run.potency_buff > 0 {
                return "a potency buff is already readied — the potion stays on the belt"
                    .to_owned();
            }
            run.potency_buff = balance::POTENCY_POTION_PERMILLES;
            potions::consume(&mut run.potions, index);
            "you drink — the next fight strikes harder".to_owned()
        }
    }
}

/// The autobattle setting's one-line description: the setting and what it
/// means for combat (design decision 4, `combat-agency`).
pub fn autobattle_line(run: &Run) -> String {
    format!(
        "autobattle: {} — {}",
        if run.autobattle { "on" } else { "off" },
        if run.autobattle {
            "combat resolves automatically"
        } else {
            "combat steps round by round"
        }
    )
}

/// Flips the autobattle setting and returns the log line describing the new
/// mode (design decision 4, `combat-agency`): on means automatic rounds with
/// pause-and-queue potions, off means stepped playback with in-combat
/// designation and immediate drinking.
pub fn toggle_autobattle(run: &mut Run) -> String {
    run.autobattle = !run.autobattle;
    autobattle_line(run)
}

/// A one-line description of an enemy: name, Health, and leading attack.
pub fn foe_line(foe: &EnemyEntry) -> String {
    let potency = foe.attacks.first().map_or(0, |attack| attack.potency);
    format!("{} — {} hp, potency {}", foe.name, foe.health, potency)
}

/// A one-line summary of the equipped loadout, the pack, the innate grants,
/// the active affinity, and the completed sets' bonuses.
pub fn loadout_summary(run: &Run) -> String {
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

/// The reward choices presented after a victory at `wave_index`: the seeded
/// 1-of-3 offer from the core, carrying the run's total luck (design D8,
/// `combat-rng`). The prototype ships with an empty unlock set this change —
/// meta-progression integration (save slot, spend) is a later change
/// (design decision 11, `meta-progression`).
pub fn offers_for(run: &Run, wave_index: i32) -> Vec<RewardChoice> {
    reward::offer_rewards(RUN_SEED, wave_index, &[], run_luck(run))
}

/// The run's total luck: the loadout's fold — equipped and packed alike,
/// the same aggregation the combat chances use (design D8, `combat-rng`).
fn run_luck(run: &Run) -> i32 {
    chances(run.items.iter().chain(&run.pack)).luck
}

/// Builds the player's battle state from the carried-over run.
///
/// Health carries over from the previous fight (attrition); shields and base
/// attack are rebuilt fresh. The loadout, pack, innate grants, essence, and
/// lifecycle state carry over. Effective stability folds the loadout's, the
/// pack's aura, and the innates' modifiers into the stats the combat math
/// reads, mirroring the ECS systems.
pub fn player_combatant(run: &Run) -> PlayerCombatant {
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

/// Builds the encounter for wave `index`: the core's generated formation.
pub fn stage_at(index: i32) -> Stage {
    Stage {
        foes: wave::generate_wave(index).enemies,
        name: format!("Wave {index}"),
    }
}

/// The power the player's base strike would land for with the current loadout.
///
/// A header preview of the growth: it re-runs the same per-mille fold the
/// combat uses (energy factor + item potency + innate grants + affinity +
/// set bonuses), so the number climbs as items and innate abilities are
/// taken.
pub fn strike_preview(run: &Run) -> i32 {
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

/// The tier label shown on an offer card.
pub const fn tier_label(offer: &RewardChoice) -> &'static str {
    match offer.rarity {
        Some(Rarity::Common) => "Common",
        Some(Rarity::Uncommon) => "Uncommon",
        Some(Rarity::Rare) => "Rare",
        None => "Innate",
    }
}
