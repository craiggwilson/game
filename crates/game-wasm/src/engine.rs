//! The run glue: the phases, the action set, and the folds the HTML
//! prototype's engine contract needs, ported from `prototype/src/run.rs`
//! and gated exactly as `prototype-html/src/engine.game.js` gates them.
//!
//! The Bevy prototype is unusable from wasm (its playback clock lives in
//! Bevy systems), so this module replicates the frontend glue — phases
//! (manage → battle → reward → run-end), the `START_*` constants, seed
//! wiring for battles (`battle_seed(run.seed, wave)`), `apply_choice`
//! routing, `carry_back` attrition, between-wave potions, offers with the
//! run's luck, the strike preview, and the autobattle policy gating —
//! against the core's plain-data API. The core itself is untouched.

use game::balance;
use game::battle::{
    Battle, BattleCombatant, DamageType, PlayerCombatant, RoundOutcome, StepOutcome,
};
use game::components::{Health, Item, SetId, UniquenessState};
use game::itemization::{self, EquipRejection, MoveRejection};
use game::items;
use game::potions::{self, Potion, PotionBelt, PotionId};
use game::reward::{self, InnateAbility, RewardChoice};
use game::rng::battle_seed;
use game::rules::{self, CharacterStats};
use game::wave;
use serde_json::{json, Value};

use crate::catalog;
use crate::snapshot;

/// The player's starting Health: a run is attrition against this budget,
/// so a fresh run begins at it and heals cap here.
pub const START_HEALTH: i32 = 60;
/// The player's starting magical shield.
pub const START_MAGICAL_SHIELD: i32 = 6;
/// The player's starting physical shield.
pub const START_PHYSICAL_SHIELD: i32 = 6;
/// The player's base weapon potency before any item shapes it.
pub const BASE_POTENCY: i32 = 10;
/// Base stability, set below 80 so the corruption margin sits under the
/// uniqueness threshold (run.rs `BASE_STABILITY`).
pub const BASE_STABILITY: i32 = 60;
/// The frontend's fixed run seed: the tuned seed the offer stream replays.
pub const RUN_SEED: u64 = 0x55;
/// Transient banner lines kept: the latest 16 (engine.game.js trims here).
const MESSAGE_LIMIT: usize = 16;

/// One phase of the run: the manage phase between waves, the battle phase
/// while a fight is live, the reward phase after a victory, and the
/// run-end summary after defeat or stalemate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// A fight is in progress.
    Battle,
    /// Out of combat: swapping items, drinking, toggling autobattle.
    Manage,
    /// Waiting for the 1-of-3 reward pick after a victory.
    Reward,
    /// The run ended (defeat or stalemate).
    RunEnd,
}

/// The last COMPLETED fight's summary (victory/defeat/retreat): the
/// contract's `battleSummary`. Damage is direct-strike health damage
/// only — poison ticks excluded; essence is what the fight granted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleSummary {
    /// Health damage the player's strikes dealt.
    pub damage_dealt: i32,
    /// Health damage the player took.
    pub damage_taken: i32,
    /// Lunar essence the fight granted.
    pub essence_lunar: i32,
    /// Solar essence the fight granted.
    pub essence_solar: i32,
    /// Enemies killed (the formation's size less the survivors).
    pub kills: usize,
    /// Rounds the fight lasted.
    pub rounds: usize,
    /// The wave the fight was for.
    pub wave: i32,
}

/// Cumulative over the run: the contract's `sessionTotals`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SessionTotals {
    /// Victories folded back into the run.
    pub battles_won: usize,
    /// Summed `damage_dealt` across completed fights.
    pub damage_dealt: i32,
    /// Summed `damage_taken` across completed fights.
    pub damage_taken: i32,
    /// Summed `kills` across completed fights.
    pub kills: usize,
    /// Retreats spent.
    pub retreats: usize,
    /// Rewards forgone via `skip_reward`.
    pub rewards_skipped: usize,
    /// Rewards taken via `choose_reward` (a refused choice does not
    /// count).
    pub rewards_taken: usize,
}

/// The run: everything that carries between fights plus the live battle.
///
/// Mirrors the JS engine's `run` object field for field, plus the two
/// pieces of presentation state the core keeps private: `stepping` (the
/// step machine's mid-round position) and `queued_belt_index` (the belt
/// index recorded at queue time, since the belt can shift under
/// consumption).
pub struct Engine {
    /// Names of every reward taken, in order.
    pub acquired: Vec<&'static str>,
    /// The autobattle setting: gates the auto-drink policy and the
    /// between-round agency actions.
    pub autobattle: bool,
    /// The live battle, absent between waves.
    pub battle: Option<Battle>,
    /// Current Health, carried from fight to fight.
    pub health: i32,
    /// Innate abilities awakened at milestones.
    pub innates: Vec<InnateAbility>,
    /// The equipped loadout.
    pub items: Vec<Item>,
    /// The last COMPLETED fight's summary, absent before the first.
    pub last_battle: Option<BattleSummary>,
    /// Battle log lines (the resolved rounds), carried after a fight.
    pub log: Vec<game::battle::RoundLog>,
    /// Transient banner lines (latest last, capped at 16).
    pub messages: Vec<String>,
    /// The reward offers, present in the reward phase only.
    pub offers: Option<Vec<RewardChoice>>,
    /// Items carried in the pack (the aura).
    pub pack: Vec<Item>,
    /// The current phase.
    pub phase: Phase,
    /// A potency buff readied between waves.
    pub potency_buff: i32,
    /// The potion belt.
    pub potions: PotionBelt,
    /// The belt index recorded at queue time (the JS battle's
    /// `queuedBeltIndex`); cleared once the queued potion applies.
    pub queued_belt_index: Option<usize>,
    /// Whether the run's once-per-run retreat is spent.
    pub retreat_spent: bool,
    /// The run seed.
    pub seed: u64,
    /// Cumulative over the run (contract `sessionTotals`).
    pub session_totals: SessionTotals,
    /// The lifecycle state carried between fights.
    pub state: UniquenessState,
    /// Accrued energy and base stability.
    pub stats: CharacterStats,
    /// Whether the step machine sits mid-round (between exchanges).
    pub stepping: bool,
    /// The 1-based wave being fought / about to fight.
    pub wave: i32,
}

impl Engine {
    /// A fresh run: the starting kit on the belt, base stats, full Health.
    pub fn new(seed: u64) -> Self {
        Self {
            acquired: Vec::new(),
            autobattle: true,
            battle: None,
            health: START_HEALTH,
            innates: Vec::new(),
            items: Vec::new(),
            last_battle: None,
            log: Vec::new(),
            messages: Vec::new(),
            offers: None,
            pack: Vec::new(),
            phase: Phase::Manage,
            potency_buff: 0,
            potions: potions::starting_kit(),
            queued_belt_index: None,
            retreat_spent: false,
            seed,
            session_totals: SessionTotals::default(),
            state: UniquenessState::Blank,
            stats: CharacterStats::new(0, 0, BASE_STABILITY),
            stepping: false,
            wave: 1,
        }
    }

    /// The contract snapshot as JSON.
    #[must_use]
    pub fn get_state(&self) -> Value {
        snapshot::run_snapshot(self)
    }

    /// The run's total luck: the loadout's fold — equipped and packed
    /// alike, the same aggregation the combat chances use.
    pub fn run_luck(&self) -> i32 {
        items::chances(self.items.iter().chain(&self.pack)).luck
    }

    /// The power the player's base strike would land for with the current
    /// loadout (run.rs `strike_preview`).
    pub fn strike_preview(&self) -> i32 {
        let stats = CharacterStats::new(
            self.stats.solar,
            self.stats.lunar,
            itemization::effective_stability_with_innates(
                self.stats.stability,
                &self.items,
                &self.pack,
                &self.innates,
            ),
        );
        let bonus = items::potency_bonus(self.items.iter().chain(&self.pack))
            + reward::innate_potency(&self.innates)
            + itemization::affinity_bonus(&self.items).map_or(0, |affinity| affinity.potency_permilles)
            + game::catalog::set_potency_bonus(&self.items)
            + self.potency_buff;
        game::combat::effective_power_with_item_bonus(BASE_POTENCY, &stats, &self.state, bonus)
    }

    /// The set progress rows: one per set with an EQUIPPED member (the
    /// loadout's items; pack members never count — the core's
    /// `set_bonuses` semantics), sorted equipped desc then id asc — the
    /// order `engine.game.js` pins. `total` is the catalog's membership
    /// count for the set; `active` is the contract's literal
    /// `equipped >= threshold` (a single-item set's threshold is 0, so an
    /// equipped member reports active with a null bonus — the core's
    /// fold never fires it; the item's own power is the set).
    pub fn set_progress(&self) -> Value {
        let mut counts: Vec<(SetId, usize)> = Vec::new();
        for item in &self.items {
            match counts.iter_mut().find(|(set, _)| *set == item.set) {
                Some((_, count)) => *count += 1,
                None => counts.push((item.set, 1)),
            }
        }
        counts.sort_by(|a, b| {
            b.1.cmp(&a.1).then_with(|| catalog::set_id(a.0).cmp(catalog::set_id(b.0)))
        });
        json!(counts
            .iter()
            .map(|(set, equipped)| {
                let definition = game::catalog::definition(*set);
                let total = catalog::all()
                    .iter()
                    .filter(|row| row.item.set == *set)
                    .count();
                let (bonus_name, bonus_blurb) = catalog::bonus_strings(definition.bonus);
                json!({
                    "active": equipped >= &definition.threshold,
                    "bonusBlurb": bonus_blurb.map_or(Value::Null, Value::from),
                    "bonusName": bonus_name.map_or(Value::Null, Value::from),
                    "equipped": equipped,
                    "id": catalog::set_id(*set),
                    "name": definition.name,
                    "threshold": definition.threshold,
                    "total": total,
                })
            })
            .collect::<Vec<_>>())
    }

    /// Builds the player's battle state from the carried-over run: Health
    /// carries over (attrition), shields and base attack rebuild fresh,
    /// and effective stability folds the loadout's, the pack's aura, and
    /// the innates' modifiers (run.rs `player_combatant`).
    fn player_combatant(&self) -> PlayerCombatant {
        let mut combatant = BattleCombatant::new(
            self.health,
            START_MAGICAL_SHIELD,
            START_PHYSICAL_SHIELD,
            BASE_POTENCY,
        );
        // Attrition model: the carried Health is the current; the maximum
        // stays the run's budget, so the bar shows attrition and any heal
        // caps at full.
        combatant.health.max = START_HEALTH;
        let stats = CharacterStats::new(
            self.stats.solar,
            self.stats.lunar,
            itemization::effective_stability_with_innates(
                self.stats.stability,
                &self.items,
                &self.pack,
                &self.innates,
            ),
        );
        PlayerCombatant {
            autobattle: self.autobattle,
            combatant,
            innates: self.innates.clone(),
            items: self.items.clone(),
            pack: self.pack.clone(),
            potency_buff: self.potency_buff,
            potions: self.potions.clone(),
            stats,
            state: self.state.clone(),
        }
    }

    /// Carries the post-battle player state back into the run: essence,
    /// the belt as the fight left it, the loadout, and the lifecycle
    /// state; the readied potency buff dies with the battle (run.rs
    /// `carry_back`).
    fn carry_back(&mut self, battle: &Battle) {
        self.health = battle.player.combatant.health.current;
        self.stats.solar = battle.player.stats.solar;
        self.stats.lunar = battle.player.stats.lunar;
        self.state.clone_from(&battle.player.state);
        self.items.clone_from(&battle.player.items);
        self.potions.clone_from(&battle.player.potions);
        self.potency_buff = 0;
    }

    /// The seeded 1-of-3 offer after a victory at the current wave, with
    /// the run's total luck folded in (run.rs `offers_for`).
    fn offers_for(&self) -> Vec<RewardChoice> {
        reward::offer_rewards(self.seed, self.wave, &[], self.run_luck())
    }

    /// Applies the chosen reward and returns `(applied, line)` (run.rs
    /// `apply_choice`, frontend policy): innate awakens; item routes
    /// equip → pack → REFUSED (an item that fits nowhere directs the
    /// player to skip or discard); potion belts or is left behind. The
    /// refusal path mutates nothing.
    fn apply_choice(&mut self, offer: &RewardChoice) -> (bool, String) {
        match &offer.reward {
            game::reward::RewardKind::Innate(ability) => {
                self.innates.push(*ability);
                self.acquired.push(ability.name);
                (
                    true,
                    format!(
                        "awakened {} ({}) — permanent, weighs nothing",
                        ability.name, ability.blurb
                    ),
                )
            }
            game::reward::RewardKind::Potion(potion) => (true, self.take_potion(*potion)),
            game::reward::RewardKind::Item(item) => {
                let carried = itemization::total_weight(&self.items);
                let candidate = balance::archetype_weight(item.archetype);
                let capacity = balance::weight_capacity(self.stats.stability);
                if let Some(rejection) =
                    itemization::equip_rejection(&self.items, item, self.stats.stability)
                {
                    // The equip check failed: the pack takes the item when
                    // it has room; a full pack refuses the choice outright.
                    if itemization::can_pack(&self.pack) {
                        self.pack.push(item.clone());
                        self.acquired.push(offer.name);
                        return (
                            true,
                            format!(
                                "acquired {} ({}) — squired in pack ({}/{})",
                                offer.name,
                                offer.blurb,
                                self.pack.len(),
                                balance::pack_capacity()
                            ),
                        );
                    }
                    return (
                        false,
                        format!(
                            "{} — skip the reward or discard something first",
                            self.left_behind_reason(rejection, carried + candidate, capacity)
                        ),
                    );
                }
                self.items.push(item.clone());
                self.acquired.push(offer.name);
                let handed = if item.two_handed { " (2-handed)" } else { "" };
                let worn = item.slot.map_or_else(|| "carried".to_owned(), |slot| slot.to_string());
                (
                    true,
                    format!(
                        "acquired {} ({}) — equipped in {}{handed} [{}/{} weight]",
                        offer.name,
                        offer.blurb,
                        worn,
                        carried + candidate,
                        capacity
                    ),
                )
            }
        }
    }

    /// Belts the chosen potion and returns the log line; a full belt
    /// leaves the potion behind (run.rs `take_potion`).
    fn take_potion(&mut self, potion: PotionId) -> String {
        let definition = potions::potion_definition(potion);
        if potions::carry(&mut self.potions, Potion::new(potion)) {
            self.acquired.push(definition.name);
            format!(
                "acquired {} ({}) — belted ({}/{})",
                definition.name,
                definition.blurb,
                self.potions.len(),
                balance::POTION_BELT_CAPACITY
            )
        } else {
            format!(
                "acquired {} ({}) — belt full ({}/{}), left behind",
                definition.name,
                definition.blurb,
                self.potions.len(),
                balance::POTION_BELT_CAPACITY
            )
        }
    }

    /// The reason an item was left behind, naming the failed constraint
    /// (run.rs `left_behind_reason`).
    fn left_behind_reason(
        &self,
        rejection: EquipRejection,
        weight: i32,
        capacity: i32,
    ) -> String {
        match rejection {
            EquipRejection::NoSlot => {
                let packed = balance::pack_capacity();
                format!("pack full ({packed}/{packed})")
            }
            EquipRejection::SlotFull(slot) => {
                let taken = itemization::slot_positions(&self.items, slot);
                let slot_capacity = balance::slot_capacity(slot);
                let plural = if slot_capacity == 1 { "slot" } else { "slots" };
                format!(
                    "{} {plural} full ({taken}/{slot_capacity})",
                    catalog::slot_display(slot).to_lowercase()
                )
            }
            EquipRejection::Overweight => format!("too heavy ({weight}/{capacity})"),
        }
    }

    /// A one-line display of an item for the manage lists (run.rs
    /// `item_line`).
    fn item_line(item: &Item) -> String {
        let slot = item
            .slot
            .map_or_else(|| "carried".to_owned(), |slot| slot.to_string());
        let handed = if item.two_handed { " · 2-handed" } else { "" };
        format!(
            "{slot} · {} · {}%{handed}",
            catalog::archetype_str(item.archetype),
            item.condition
        )
    }

    /// Uses the potion at belt index `index` between waves (run.rs
    /// `use_potion`): healing caps at the run's budget; purifying and
    /// potency refuse — without spending the potion — when there is
    /// nothing to cleanse or a buff is already readied. Reports whether
    /// the potion was used and the log line.
    fn use_potion(&mut self, index: usize) -> (bool, String) {
        let Some(potion) = self.potions.get(index).copied() else {
            return (false, "no potion at that position".to_owned());
        };
        match potion.id {
            PotionId::Healing => {
                let mut health = Health {
                    current: self.health,
                    max: START_HEALTH,
                };
                let restored = potions::heal(&mut health, balance::HEALING_POTION_RESTORE);
                self.health = health.current;
                potions::consume(&mut self.potions, index);
                (true, format!("you drink — +{restored} health (now {})", self.health))
            }
            PotionId::Purifying => match rules::purify(&self.state) {
                Some(state) => {
                    self.state = state;
                    potions::consume(&mut self.potions, index);
                    (true, "you drink — the corruption cleanses".to_owned())
                }
                None => (
                    false,
                    "no corruption to cleanse — the potion stays on the belt".to_owned(),
                ),
            },
            PotionId::Potency => {
                if self.potency_buff > 0 {
                    return (
                        false,
                        "a potency buff is already readied — the potion stays on the belt"
                            .to_owned(),
                    );
                }
                self.potency_buff = balance::POTENCY_POTION_PERMILLES;
                potions::consume(&mut self.potions, index);
                (true, "you drink — the next fight strikes harder".to_owned())
            }
        }
    }

    /// Clears the recorded queue index once the battle's queued potion is
    /// gone (applied mid-step or the battle ended).
    fn sync_queued_belt_index(&mut self) {
        let consumed = self
            .battle
            .as_ref()
            .is_none_or(|battle| battle.queued_potion.is_none());
        if consumed {
            self.queued_belt_index = None;
        }
    }

    /// The last completed fight's summary: direct-strike health damage
    /// only (poison ticks excluded — the player is named "player" in the
    /// trace, the core's private `PLAYER_NAME`), the fight's essence
    /// grants, kills (the formation's size less the standing survivors),
    /// and the round count. `self.stats` still holds the pre-fight
    /// baseline — the caller folds the fight back after.
    fn battle_summary_of(&self, fought: &Battle) -> BattleSummary {
        let mut damage_dealt = 0;
        let mut damage_taken = 0;
        for entry in &fought.trace {
            for strike in &entry.strikes {
                if strike.damage_type == DamageType::Poison {
                    continue;
                }
                if strike.source == "player" && strike.target != "player" {
                    damage_dealt += strike.damage.health;
                } else if strike.target == "player" {
                    damage_taken += strike.damage.health;
                }
            }
        }
        let formation = wave::generate_wave(self.wave).enemies.len();
        BattleSummary {
            damage_dealt,
            damage_taken,
            essence_lunar: fought.player.stats.lunar - self.stats.lunar,
            essence_solar: fought.player.stats.solar - self.stats.solar,
            kills: formation.saturating_sub(fought.enemies.len()),
            rounds: fought.trace.len(),
            wave: self.wave,
        }
    }

    /// Folds a completed fight's numbers into the run: the summary
    /// becomes the last one, and its totals accumulate.
    fn record_completed_fight(&mut self, fought: &Battle) {
        let summary = self.battle_summary_of(fought);
        self.session_totals.damage_dealt += summary.damage_dealt;
        self.session_totals.damage_taken += summary.damage_taken;
        self.session_totals.kills += summary.kills;
        self.last_battle = Some(summary);
    }

    /// Folds a resolved battle back into the run and moves on: victory
    /// reveals the seeded offers; defeat or stalemate ends the run.
    fn finish_battle(&mut self, outcome: RoundOutcome) {
        let Some(mut battle) = self.battle.take() else {
            return;
        };
        self.record_completed_fight(&battle);
        if outcome == RoundOutcome::Victory {
            self.session_totals.battles_won += 1;
        }
        self.log = std::mem::take(&mut battle.trace);
        self.carry_back(&battle);
        self.stepping = false;
        self.queued_belt_index = None;
        if outcome == RoundOutcome::Victory {
            self.offers = Some(self.offers_for());
            self.phase = Phase::Reward;
        } else {
            self.phase = Phase::RunEnd;
        }
    }

    /// Records a successful action: the banner line, capped at the latest
    /// 16, and the `{ok, message}` reply.
    fn accepted(&mut self, message: &str) -> Value {
        self.messages.push(message.to_owned());
        let excess = self.messages.len().saturating_sub(MESSAGE_LIMIT);
        if excess > 0 {
            self.messages.drain(0..excess);
        }
        json!({"ok": true, "message": message})
    }

    /// The battle phase's shared gate: a live, mid-round-free battle.
    fn battle_gate(&self) -> Option<&'static str> {
        if self.phase != Phase::Battle || self.battle.is_none() {
            return Some("there is no battle");
        }
        if self.stepping {
            return Some("the round is still in progress");
        }
        None
    }

    // ---- the action set (engine.game.js's `actions`, verbatim) ----------

    /// manage → battle: builds the battle seeded exactly as the Bevy
    /// prototype wires seeds (`battle_seed(run.seed, wave)`).
    pub fn start_battle(&mut self) -> Value {
        if self.phase != Phase::Manage {
            return rejected("the battle is already under way");
        }
        let foes = wave::generate_wave(self.wave).enemies;
        self.battle = Some(Battle::new_with_seed(
            self.player_combatant(),
            foes,
            battle_seed(self.seed, self.wave),
        ));
        self.phase = Phase::Battle;
        self.log = Vec::new();
        self.offers = None;
        self.stepping = false;
        self.queued_belt_index = None;
        self.accepted(&format!("wave {} — the fight begins", self.wave))
    }

    /// Drives the battle step machine one exchange. Returns the
    /// contract's `{kind:'exchange', event}` / `{kind:'roundComplete',
    /// outcome}` shapes, or `{ok:false, message}` when no battle is in
    /// progress (engine.game.js's `actions.step`).
    pub fn step(&mut self) -> Value {
        if self.phase != Phase::Battle {
            return rejected("no battle in progress");
        }
        let outcome = match self.battle.as_mut() {
            Some(battle) if !battle.ended => battle.step(),
            _ => return rejected("no battle in progress"),
        };
        match outcome {
            StepOutcome::Exchange(event) => {
                self.stepping = true;
                self.sync_queued_belt_index();
                json!({
                    "kind": "exchange",
                    "event": snapshot::step_event_json(&event),
                })
            }
            StepOutcome::RoundComplete(outcome) => {
                self.stepping = false;
                self.sync_queued_belt_index();
                let label = round_outcome_str(outcome);
                if outcome != RoundOutcome::Ongoing {
                    self.finish_battle(outcome);
                }
                json!({"kind": "roundComplete", "outcome": label})
            }
        }
    }

    /// Designates the standing enemy with `enemy_id` as the volley's
    /// target (setting off, between rounds).
    pub fn designate(&mut self, enemy_id: usize) -> Value {
        if let Some(message) = self.battle_gate() {
            return rejected(message);
        }
        if self.autobattle {
            return rejected("turn autobattle off to designate a target");
        }
        let Some(name) = self.battle.as_ref().and_then(|battle| {
            battle
                .enemies
                .iter()
                .find(|foe| foe.id == enemy_id)
                .map(|foe| foe.entry.name)
        }) else {
            return rejected("no enemy standing there");
        };
        if let Some(battle) = self.battle.as_mut() {
            battle.designate(enemy_id);
        }
        self.accepted(&format!("designated {name}"))
    }

    /// Drinks the belt potion at `belt_index` immediately between rounds
    /// (setting off).
    pub fn drink(&mut self, belt_index: usize) -> Value {
        if let Some(message) = self.battle_gate() {
            return rejected(message);
        }
        if self.autobattle {
            return rejected("turn autobattle off to drink between rounds");
        }
        let name = self
            .battle
            .as_ref()
            .and_then(|battle| {
                battle
                    .player
                    .potions
                    .get(belt_index)
                    .map(|potion| potions::potion_definition(potion.id).name)
            })
            .unwrap_or("potion");
        let before = self
            .battle
            .as_ref()
            .map_or(0, |battle| battle.player.combatant.health.current);
        let drank = self
            .battle
            .as_mut()
            .is_some_and(|battle| battle.drink(belt_index));
        if !drank {
            return rejected("no potion on the belt there");
        }
        let after = self
            .battle
            .as_ref()
            .map_or(0, |battle| battle.player.combatant.health.current);
        let restored = after - before;
        if restored > 0 {
            self.accepted(&format!("you drink the {name} — +{restored} health (now {after})"))
        } else {
            self.accepted(&format!("you drink the {name} — the effect lands now"))
        }
    }

    /// Queues the belt potion at `belt_index` for the start of the next
    /// turn (setting on, between rounds): the single slot refuses a
    /// second queue.
    pub fn queue_potion(&mut self, belt_index: usize) -> Value {
        if let Some(message) = self.battle_gate() {
            return rejected(message);
        }
        if !self.autobattle {
            return rejected("queueing is the autobattle pause-and-queue");
        }
        let queued = self
            .battle
            .as_mut()
            .is_some_and(|battle| battle.queue_potion(belt_index));
        if queued {
            self.queued_belt_index = Some(belt_index);
            return self.accepted("potion queued — it applies at the start of your next turn");
        }
        let already = self
            .battle
            .as_ref()
            .is_some_and(|battle| battle.queued_potion.is_some());
        if already {
            return rejected("a potion is already queued — it applies next turn");
        }
        rejected("no potion on the belt there")
    }

    /// Fires the carried item at `pack_index`'s triggered effect between
    /// rounds (setting off). Firing never spends the item.
    pub fn fire_pack_item(&mut self, pack_index: usize) -> Value {
        if let Some(message) = self.battle_gate() {
            return rejected(message);
        }
        if self.autobattle {
            return rejected("turn autobattle off to fire carried items");
        }
        let fired = self
            .battle
            .as_mut()
            .is_some_and(|battle| battle.use_pack_item(pack_index));
        if fired {
            return self.accepted("you fire the carried item — the effect lands now");
        }
        let has_item = self
            .battle
            .as_ref()
            .is_some_and(|battle| battle.player.pack.get(pack_index).is_some());
        if has_item {
            rejected("that carried item has no trigger to fire")
        } else {
            rejected("no carried item there")
        }
    }

    /// Retreats between rounds: once per run, the wave repeats with its
    /// reward forfeit, and the attrition carries out as-is.
    pub fn retreat(&mut self) -> Value {
        if let Some(message) = self.battle_gate() {
            return rejected(message);
        }
        if self.retreat_spent {
            return rejected("the retreat is spent — this run has no retreat left");
        }
        self.retreat_spent = true;
        if let Some(battle) = self.battle.as_mut() {
            battle.retreat();
        }
        if let Some(mut battle) = self.battle.take() {
            // A retreat is a completed fight: its summary and the
            // fight's numbers fold into the session totals like any
            // other.
            self.record_completed_fight(&battle);
            self.session_totals.retreats += 1;
            self.log = std::mem::take(&mut battle.trace);
            self.carry_back(&battle);
        }
        self.stepping = false;
        self.queued_belt_index = None;
        self.phase = Phase::Manage;
        self.accepted("you retreat — the wave repeats, its reward forfeit")
    }

    /// Equips the pack item at `pack_index` into the loadout (manage
    /// phase), or reports why the move was rejected.
    pub fn equip_from_pack(&mut self, pack_index: usize) -> Value {
        if self.phase != Phase::Manage {
            return rejected("the loadout is managed between waves");
        }
        if self.pack.get(pack_index).is_none() {
            return rejected("nothing at that position");
        }
        let moved = itemization::equip_from_pack(
            &mut self.items,
            &mut self.pack,
            pack_index,
            self.stats.stability,
        );
        match moved {
            Ok(item) => self.accepted(&format!("equipped {}", Self::item_line(&item))),
            Err(rejection) => {
                let reason = self.move_rejection_reason(rejection, pack_index);
                rejected(&reason)
            }
        }
    }

    /// Unequips the loadout item at `loadout_index` into the pack (manage
    /// phase), or reports why the move was rejected.
    pub fn unequip_to_pack(&mut self, loadout_index: usize) -> Value {
        if self.phase != Phase::Manage {
            return rejected("the loadout is managed between waves");
        }
        let moved = itemization::unequip_to_pack(&mut self.items, &mut self.pack, loadout_index);
        match moved {
            Ok(item) => self.accepted(&format!("unequipped {}", Self::item_line(&item))),
            Err(MoveRejection::PackFull) => {
                let packed = balance::pack_capacity();
                rejected(&format!("pack full ({packed}/{packed})"))
            }
            Err(_) => rejected("nothing at that position"),
        }
    }

    /// Discards the item at `index` in `zone` ("pack" or "loadout")
    /// outright (manage AND reward phases — the player must be able to
    /// make room while a reward is on screen): its slot position and
    /// weight free with it.
    pub fn discard(&mut self, zone: &str, index: usize) -> Value {
        if self.phase != Phase::Manage && self.phase != Phase::Reward {
            return rejected("the loadout is managed between waves");
        }
        let items = match zone {
            "pack" => &mut self.pack,
            "loadout" => &mut self.items,
            _ => return rejected("the zone is pack or loadout"),
        };
        let Some(entry) = items.get(index) else {
            return rejected("nothing at that position");
        };
        let name = catalog::lookup(entry).map_or("Unknown Item", |row| row.name);
        items.remove(index);
        self.accepted(&format!("discarded {name}"))
    }

    /// The one-line reason a manage-phase move was rejected, naming the
    /// failed constraint (run.rs `move_rejection_reason`).
    fn move_rejection_reason(&self, rejection: MoveRejection, pack_index: usize) -> String {
        match rejection {
            MoveRejection::NoSuchItem => "nothing at that position".to_owned(),
            MoveRejection::PackFull => {
                let packed = balance::pack_capacity();
                format!("pack full ({packed}/{packed})")
            }
            MoveRejection::Equip(EquipRejection::NoSlot) => "no slot — stays carried".to_owned(),
            MoveRejection::Equip(rejection) => {
                let candidate_weight = self
                    .pack
                    .get(pack_index)
                    .map_or(0, |item| balance::archetype_weight(item.archetype));
                let carried = itemization::total_weight(&self.items);
                let capacity = balance::weight_capacity(self.stats.stability);
                self.left_behind_reason(rejection, carried + candidate_weight, capacity)
            }
        }
    }

    /// Drinks the belt potion at `belt_index` between waves (manage
    /// phase).
    pub fn drink_potion(&mut self, belt_index: usize) -> Value {
        if self.phase != Phase::Manage {
            return rejected("potions are drunk between waves");
        }
        let (used, line) = self.use_potion(belt_index);
        if used {
            self.accepted(&line)
        } else {
            rejected(&line)
        }
    }

    /// Flips the autobattle setting (manage phase).
    pub fn toggle_autobattle(&mut self) -> Value {
        if self.phase != Phase::Manage {
            return rejected("the setting is flipped between waves");
        }
        self.autobattle = !self.autobattle;
        let mode = if self.autobattle { "on" } else { "off" };
        let meaning = if self.autobattle {
            "combat resolves automatically"
        } else {
            "combat steps round by round"
        };
        self.accepted(&format!("autobattle: {mode} — {meaning}"))
    }

    /// Applies the offer at `offer_index` with the `apply_choice`
    /// routing, then advances to the next wave's manage phase. An item
    /// that fits nowhere is REFUSED (the offer stays on screen); a
    /// refused choice counts as nothing taken.
    pub fn choose_reward(&mut self, offer_index: usize) -> Value {
        if self.phase != Phase::Reward {
            return rejected("there is no reward to choose");
        }
        let Some(offer) = self
            .offers
            .as_ref()
            .and_then(|offers| offers.get(offer_index))
            .cloned()
        else {
            return rejected("no offer at that position");
        };
        let (applied, line) = self.apply_choice(&offer);
        if !applied {
            return rejected(&line);
        }
        self.offers = None;
        self.wave += 1;
        self.phase = Phase::Manage;
        self.session_totals.rewards_taken += 1;
        self.accepted(&line)
    }

    /// Forges the offer without taking anything: the wave advances with
    /// `choose_reward`'s advance semantics, and the skip counts in the
    /// session totals.
    pub fn skip_reward(&mut self) -> Value {
        if self.phase != Phase::Reward {
            return rejected("there is no reward to skip");
        }
        self.offers = None;
        self.wave += 1;
        self.phase = Phase::Manage;
        self.session_totals.rewards_skipped += 1;
        self.accepted("you leave the offer behind")
    }

    /// Swaps the items at `{from_zone, from_index}` and `{to_zone,
    /// to_index}` (manage phase) — the drag-and-drop "flip-flop" seam.
    /// Same-zone swaps trade positions freely; a pack↔loadout swap
    /// requires the pack item to match the position's slot type, fit
    /// that slot's capacity (two-handed included), and keep the weight
    /// within capacity after the swap (the displaced item takes the pack
    /// slot — the pack count is unchanged, so it always fits there).
    pub fn swap(
        &mut self,
        from_zone: &str,
        from_index: usize,
        to_zone: &str,
        to_index: usize,
    ) -> Value {
        if self.phase != Phase::Manage {
            return rejected("the loadout is managed between waves");
        }
        let from_pack = from_zone == "pack";
        let to_pack = to_zone == "pack";
        if (!from_pack && from_zone != "loadout") || (!to_pack && to_zone != "loadout") {
            return rejected("the zone is pack or loadout");
        }
        let Some(from_item) = (if from_pack {
            self.pack.get(from_index).cloned()
        } else {
            self.items.get(from_index).cloned()
        }) else {
            return rejected("nothing at that position");
        };
        let Some(to_item) = (if to_pack {
            self.pack.get(to_index).cloned()
        } else {
            self.items.get(to_index).cloned()
        }) else {
            return rejected("nothing at that position");
        };
        if from_pack != to_pack {
            let pack_index = if from_pack { from_index } else { to_index };
            let loadout_index = if from_pack { to_index } else { from_index };
            let (pack_item, displaced) =
                if from_pack { (&from_item, &to_item) } else { (&to_item, &from_item) };
            if let Some(message) =
                self.swap_across_zones(pack_index, loadout_index, pack_item, displaced)
            {
                return rejected(&message);
            }
        } else if from_pack {
            self.pack.swap(from_index, to_index);
        } else {
            self.items.swap(from_index, to_index);
        }
        let name_of = |item: &Item| {
            catalog::lookup(item).map_or("Unknown Item", |row| row.name).to_owned()
        };
        self.accepted(&format!(
            "swapped {} and {}",
            name_of(&from_item),
            name_of(&to_item)
        ))
    }

    /// Swaps a pack item with a loadout item: the pack item takes the
    /// loadout position and the displaced item takes the pack slot (the
    /// pack count is unchanged, so it always fits there). The incoming
    /// item must match the position's slot type, fit that slot's capacity
    /// (two-handed included), and keep the weight within capacity after
    /// the swap (the fit check reads the loadout WITHOUT the displaced
    /// item: its positions and weight free with the swap). `None` when
    /// the swap holds; the failed constraint otherwise.
    fn swap_across_zones(
        &mut self,
        pack_index: usize,
        loadout_index: usize,
        pack_item: &Item,
        displaced: &Item,
    ) -> Option<String> {
        if pack_item.slot.is_none() {
            return Some("no slot — stays carried".to_owned());
        }
        if pack_item.slot != displaced.slot {
            return Some("the slot types differ".to_owned());
        }
        let without: Vec<Item> = self
            .items
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != loadout_index)
            .map(|(_, item)| item.clone())
            .collect();
        if let Some(rejection) =
            itemization::equip_rejection(&without, pack_item, self.stats.stability)
        {
            return Some(self.swap_rejection_reason(rejection, &without, pack_item));
        }
        self.items.remove(loadout_index);
        self.items.insert(loadout_index, pack_item.clone());
        self.pack.remove(pack_index);
        self.pack.insert(pack_index, displaced.clone());
        None
    }

    /// The one-line reason a pack↔loadout swap was rejected, naming the
    /// failed constraint (the swap's fit-check wording, as
    /// `left_behind_reason` reads the loadout the swap lands in).
    fn swap_rejection_reason(
        &self,
        rejection: EquipRejection,
        without: &[Item],
        pack_item: &Item,
    ) -> String {
        match rejection {
            EquipRejection::NoSlot => "no slot — stays carried".to_owned(),
            EquipRejection::SlotFull(slot) => {
                let taken = itemization::slot_positions(without, slot);
                let slot_capacity = balance::slot_capacity(slot);
                let plural = if slot_capacity == 1 { "slot" } else { "slots" };
                format!(
                    "{} {plural} full ({taken}/{slot_capacity})",
                    catalog::slot_display(slot).to_lowercase()
                )
            }
            EquipRejection::Overweight => {
                let carried = itemization::total_weight(without);
                let capacity = balance::weight_capacity(self.stats.stability);
                format!(
                    "too heavy ({}/{capacity})",
                    carried + balance::archetype_weight(pack_item.archetype)
                )
            }
        }
    }

    /// A fresh run: `seed` when given, the current seed otherwise.
    pub fn new_run(&mut self, seed: Option<u64>) -> Value {
        let next = seed.unwrap_or(self.seed);
        *self = Self::new(next);
        // The fresh run's banner is the reply itself, not a message on the
        // new run (engine.game.js's `newRun` does not push).
        json!({"ok": true, "message": "a fresh run begins — wave 1"})
    }
}

/// The round outcome's contract string.
const fn round_outcome_str(outcome: RoundOutcome) -> &'static str {
    match outcome {
        RoundOutcome::Defeat => "defeat",
        RoundOutcome::Stalemate => "stalemate",
        RoundOutcome::Victory => "victory",
        RoundOutcome::Ongoing => "ongoing",
    }
}

/// A rejected action: `{ok: false, message}`, with no message pushed and
/// no state changed.
fn rejected(message: &str) -> Value {
    json!({"ok": false, "message": message})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A snapshot field as JSON (missing reads as null, so the lints'
    /// indexing-slice ban stays satisfied).
    fn field(state: &Value, key: &str) -> Value {
        state.get(key).cloned().unwrap_or(Value::Null)
    }

    /// Drives the battle to its terminal round outcome, guarding against
    /// a hang: rounds that close `ongoing` do not end the fight.
    fn fight_to_end(engine: &mut Engine) -> String {
        let mut guard = 0;
        loop {
            guard += 1;
            assert!(guard <= 10_000, "battle never resolved");
            let value = engine.step();
            let terminal = value.get("kind").is_some_and(|kind| kind == "roundComplete")
                && !value
                    .get("outcome")
                    .is_some_and(|outcome| outcome == "ongoing");
            if terminal {
                return value
                    .get("outcome")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
            }
        }
    }

    #[test]
    fn a_fresh_run_begins_at_the_contract_defaults() {
        // Arrange / Act
        let engine = Engine::new(RUN_SEED);
        let state = engine.get_state();

        // Assert
        assert_eq!(field(&state, "phase"), json!("manage"));
        assert_eq!(field(&state, "wave"), json!(1));
        assert_eq!(field(&state, "health"), json!(START_HEALTH));
        assert_eq!(field(&state, "maxHealth"), json!(START_HEALTH));
        assert_eq!(field(&state, "belt").as_array().map_or(0, Vec::len), 2);
        assert_eq!(field(&field(&state, "chances"), "crit"), json!(0));
        assert_eq!(field(&field(&state, "chances"), "luck"), json!(0));
        assert_eq!(field(&state, "wavePreviewFor"), json!(1));
        assert!(field(&state, "wavePreview")
            .as_array()
            .is_some_and(|rows| !rows.is_empty()));
    }

    #[test]
    fn the_same_seed_replays_the_same_snapshot() {
        // Arrange
        let first = Engine::new(RUN_SEED);
        let second = Engine::new(RUN_SEED);

        // Act
        let first_state = first.get_state().to_string();
        let second_state = second.get_state().to_string();

        // Assert
        assert_eq!(first_state, second_state);
    }

    #[test]
    fn wave_one_is_fightable_to_a_victory() {
        // Arrange
        let mut engine = Engine::new(RUN_SEED);
        engine.start_battle();

        // Act
        let outcome = fight_to_end(&mut engine);

        // Assert: the victory folds into the reward phase with offers.
        assert_eq!(outcome, "victory");
        assert_eq!(engine.phase, Phase::Reward);
        assert_eq!(engine.offers.as_ref().map_or(0, Vec::len), 3);
    }

    #[test]
    fn a_purifying_potion_is_refused_on_a_clean_state() {
        // Arrange
        let mut engine = Engine::new(RUN_SEED);
        let belt_len = engine.potions.len();

        // Act
        let value = engine.drink_potion(1);

        // Assert: refused without spending the potion.
        assert_eq!(value.get("ok"), Some(&json!(false)));
        assert_eq!(engine.potions.len(), belt_len);
    }

    #[test]
    fn a_new_run_keeps_the_seed_and_resets_the_phase() {
        // Arrange
        let mut engine = Engine::new(RUN_SEED);
        engine.start_battle();

        // Act
        let value = engine.new_run(None);

        // Assert
        assert_eq!(value.get("ok"), Some(&json!(true)));
        assert_eq!(engine.seed, RUN_SEED);
        assert_eq!(engine.phase, Phase::Manage);
        assert_eq!(engine.wave, 1);
        assert_eq!(engine.messages, Vec::<String>::new());
    }
}