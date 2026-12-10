//! The presentation state machine: resolve each battle with the pure rules,
//! then reveal its trace on a paced clock.
//!
//! One run, one timeline: generated waves and carried-over run state live
//! here, and every phase transition advances a cursor into the current
//! battle's resolved trace. Mirrors the text POC's "replay, don't stream"
//! approach.

// Bevy system parameters are always owned by the schedule; the lint's
// by-reference suggestion cannot be expressed in a system signature.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Bevy system parameters must be owned"
)]

use bevy::prelude::*;
use game::balance;
use game::battle::{
    self, Battle, BattleResult, DamageReport, DamageType, ItemTrigger, RoundLog, RoundOutcome,
    Strike,
};
use game::components::{Item, UniquenessState};
use game::itemization;
use game::items::EffectKind;
use game::potions;
use game::reward::RewardChoice;

use crate::run::{
    self, PLAYER_SOURCE, ROUND_PAUSE_MS, Run, START_HEALTH, START_MAGICAL_SHIELD,
    START_PHYSICAL_SHIELD, STRIKE_PAUSE_MS, Stage,
};

/// Pause after the stage header, in seconds.
const INTRO_SECS: f32 = 2.2;
/// Pause on the round header line, in seconds.
const ROUND_HEADER_SECS: f32 = 0.35;
// Pacing durations are tiny; f32 precision is ample for them.
#[allow(
    clippy::cast_precision_loss,
    reason = "pacing durations are far below 2^24 ms"
)]
/// Pause between individual strikes, in seconds.
const STRIKE_SECS: f32 = STRIKE_PAUSE_MS as f32 / 1000.0;
/// Pause after a round's triggers, in seconds.
#[allow(
    clippy::cast_precision_loss,
    reason = "pacing durations are far below 2^24 ms"
)]
const ROUND_END_SECS: f32 = ROUND_PAUSE_MS as f32 / 1000.0;
/// Pause on the battle result, in seconds.
const BATTLE_END_SECS: f32 = 0.9;

/// One phase of the run's presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Showing the stage header before the battle resolves.
    StageIntro,
    /// Showing the round header line.
    RoundHeader,
    /// Revealing the round's strikes one at a time.
    Strike,
    /// Showing a round's triggered item effects.
    RoundEnd,
    /// Showing how the battle ended.
    BattleEnd,
    /// Waiting for the player's 1-of-3 reward pick; the clock is frozen.
    Reward,
    /// The out-of-combat manage phase: the player swaps items between the
    /// loadout and the pack and drinks potions from the belt; the clock is
    /// frozen (`inventory-swap`, `active-potion-use`).
    Manage,
    /// The between-rounds pause of the stepping agency layer
    /// (`combat-agency`): one round has been revealed and the next waits on
    /// the player — digits designate a target (setting off) or queue a
    /// potion (setting on), `P` drinks, `Tab` cycles the pack's fire
    /// selection and `F` fires a carried trigger (setting off,
    /// `active-trigger-use`), `R` retreats (once per run, `retreat`),
    /// `Enter` resolves the next round. The clock is frozen.
    StepWait,
    /// Showing the end-of-run summary.
    Epilogue,
}

/// Which defensive or health pool a bar reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// Health.
    Health,
    /// Physical shield.
    Physical,
    /// Magical shield.
    Magical,
}

/// Which list the manage phase's selection reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManageFocus {
    /// The potion belt.
    Belt,
    /// The equipped loadout.
    Loadout,
    /// The backpack.
    Pack,
}

/// Live display state of one combatant, driven by the revealed strikes.
pub struct ViewStats {
    /// Health remaining, never below zero.
    pub health: i32,
    /// Magical shield remaining.
    pub magical_shield: i32,
    /// Starting Health, the bar's full width.
    pub max_health: i32,
    /// Starting magical shield.
    pub max_magical_shield: i32,
    /// Starting physical shield.
    pub max_physical_shield: i32,
    /// The combatant's name, matched against strike sources.
    pub name: String,
    /// Physical shield remaining.
    pub physical_shield: i32,
}

impl ViewStats {
    /// A full-strength view named `name`.
    fn fresh(name: &str, health: i32, magical: i32, physical: i32) -> Self {
        Self {
            health,
            magical_shield: magical,
            max_health: health,
            max_magical_shield: magical,
            max_physical_shield: physical,
            name: name.to_owned(),
            physical_shield: physical,
        }
    }

    /// Whether this combatant can still fight.
    pub const fn alive(&self) -> bool {
        self.health > 0
    }

    /// The current and starting amounts of `layer`, for a bar's numeric label.
    pub const fn values(&self, layer: Layer) -> (i32, i32) {
        match layer {
            Layer::Health => (self.health, self.max_health),
            Layer::Physical => (self.physical_shield, self.max_physical_shield),
            Layer::Magical => (self.magical_shield, self.max_magical_shield),
        }
    }

    /// The fraction of `layer` remaining, clamped to the bar's 0..1 range.
    pub fn fraction(&self, layer: Layer) -> f32 {
        let (current, max) = self.values(layer);
        if max <= 0 {
            return 0.0;
        }
        let ratio = f64::from(current.max(0)) / f64::from(max);
        // The ratio is in 0..=1, so the f64→f32 narrowing cannot drop anything meaningful.
        #[allow(clippy::cast_possible_truncation, reason = "ratio is in 0..=1")]
        let fraction = ratio as f32;
        fraction.clamp(0.0, 1.0)
    }

    /// Folds one strike's damage report into this view.
    fn absorb(&mut self, damage_type: DamageType, report: &DamageReport) {
        self.health -= report.health;
        match damage_type {
            // Poison bypasses shields and lands on Health only.
            DamageType::Poison => {}
            DamageType::Physical => {
                self.physical_shield = (self.physical_shield - report.shield).max(0);
            }
            DamageType::Solar | DamageType::Lunar => {
                self.magical_shield = (self.magical_shield - report.shield).max(0);
            }
        }
    }
}

/// The whole presentation: the current generated wave, the carried run state,
/// and the cursor into the current battle's trace.
#[derive(Resource)]
pub struct Playback {
    /// Reward/result/epilogue banner text.
    pub banner: String,
    /// The belt position the between-rounds pause selects.
    belt_selected: usize,
    /// The resolved battle whose trace is being replayed.
    battle: Option<Battle>,
    /// How the current battle ended.
    battle_result: BattleResult,
    /// Seconds left on the current phase's clock.
    clock: f32,
    /// The designated enemy's id — which is its view's position, the id
    /// being the position at battle construction — driving the volley's
    /// display targeting during the replay (design decision 2,
    /// `combat-agency`). The core keeps its own designation on the battle;
    /// this is the display's copy, so a mid-round kill of the designated
    /// enemy still shows the volley's carry onto the next survivor instead
    /// of losing the designation before the round is revealed.
    designation: Option<usize>,
    /// Whether the run has finished playing out.
    pub done: bool,
    /// Essence gained in the current battle, for the result line.
    essence_gained: i32,
    /// Live display state of the enemies, frontmost first.
    pub foe_views: Vec<ViewStats>,
    /// Stage header text.
    pub header: String,
    /// Battle log lines, oldest first.
    pub log: Vec<String>,
    /// Which list the manage selection reads.
    manage_focus: ManageFocus,
    /// The manage phase's last action or rejection notice.
    manage_notice: String,
    /// Index into the focused manage list.
    manage_selected: usize,
    /// The current 1-of-3 reward offer, while the `Reward` phase waits.
    pub offers: Vec<RewardChoice>,
    /// Bumped whenever the offer cards must be rebuilt or cleared.
    pub offers_generation: u32,
    /// The pack item the between-rounds pause selects for firing (design
    /// decision 1, `active-trigger-use`); `Tab` cycles it, `F` fires.
    pack_selected: usize,
    /// Whether playback is paused.
    pub paused: bool,
    /// The pause key was pressed during an automatic battle: the next round
    /// boundary opens the belt menu instead of advancing (design decision
    /// 4a, `combat-agency`).
    pending_pause: bool,
    /// The current presentation phase.
    phase: Phase,
    /// The player's energy signature before the current battle.
    pre_signature: i32,
    /// Live display state of the player.
    pub player_view: ViewStats,
    /// Cursor into the current battle's trace.
    round_index: usize,
    /// The carried-over run state.
    run: Run,
    /// The current encounter, generated from the wave index.
    stage: Stage,
    /// The between-rounds pause's last action or rejection notice.
    step_notice: String,
    /// How the last resolved round of a stepped battle left the fight
    /// (design decision 1, `combat-agency`); the stepper stops on a
    /// non-`Ongoing` outcome.
    step_outcome: RoundOutcome,
    /// Playback speed factor set by the keyboard.
    pub speed: f32,
    /// Cursor into the current round's strikes.
    strike_index: usize,
    /// Bumped whenever the battle visuals must be rebuilt or cleared.
    pub views_generation: u32,
    /// The 1-based index of the wave being played.
    wave_index: i32,
}

impl Playback {
    /// A one-line state summary for diagnostics (the `PROTO_LOG` logger):
    /// phase, wave, speed, and pause state.
    pub fn debug_summary(&self) -> String {
        format!(
            "phase={:?} wave={} speed={} paused={} header={:?} banner={:?}",
            self.phase, self.wave_index, self.speed, self.paused, self.header, self.banner
        )
    }
    /// A fresh playback of the generated run, starting at wave 1.
    pub fn new() -> Self {
        let run = Run::new();
        let stage = run::stage_at(1);
        let header = stage_header(&stage, &run);
        Self {
            banner: String::new(),
            belt_selected: 0,
            battle: None,
            battle_result: BattleResult::Victory,
            clock: INTRO_SECS,
            designation: None,
            done: false,
            essence_gained: 0,
            foe_views: Vec::new(),
            header,
            log: Vec::new(),
            manage_focus: ManageFocus::Loadout,
            manage_notice: String::new(),
            manage_selected: 0,
            offers: Vec::new(),
            offers_generation: 0,
            pack_selected: 0,
            paused: false,
            pending_pause: false,
            phase: Phase::StageIntro,
            pre_signature: 0,
            player_view: ViewStats::fresh(
                PLAYER_SOURCE,
                START_HEALTH,
                START_MAGICAL_SHIELD,
                START_PHYSICAL_SHIELD,
            ),
            round_index: 0,
            run,
            stage,
            step_notice: String::new(),
            step_outcome: RoundOutcome::Ongoing,
            speed: 1.0,
            strike_index: 0,
            views_generation: 0,
            wave_index: 1,
        }
    }
}

/// Advances the playback clock and steps the state machine as phases expire.
pub fn advance_playback(time: Res<Time>, mut playback: ResMut<Playback>) {
    if playback.paused || playback.done {
        return;
    }
    let elapsed = time.delta_secs() * playback.speed;
    playback.clock -= elapsed;
    // Guarded so a phase that forgets to re-arm the clock cannot hang the run.
    let mut guard = 0;
    while playback.clock <= 0.0 && !playback.done && guard < 64 {
        playback.step();
        guard += 1;
    }
}

impl Playback {
    /// One state-machine step, dispatched by the current phase.
    fn step(&mut self) {
        match self.phase {
            Phase::StageIntro => self.begin_battle(),
            Phase::RoundHeader => self.begin_round(),
            Phase::Strike => self.reveal_strike(),
            Phase::RoundEnd => self.close_round(),
            Phase::BattleEnd => self.finish_battle(),
            // The reward, manage, and between-rounds phases wait for the
            // player (the input system calls [`Playback::pick_reward`] /
            // [`Playback::unequip_selected`] / [`Playback::resume_step`] and
            // friends); their clocks are frozen.
            Phase::Reward | Phase::Manage | Phase::StepWait => {}
            Phase::Epilogue => self.done = true,
        }
    }

    /// Whether the run is waiting for the player's reward pick.
    pub const fn awaiting_reward(&self) -> bool {
        matches!(self.phase, Phase::Reward)
    }

    /// Applies the offer at `index` when the reward phase is waiting, then
    /// enters the manage phase. A no-op at any other time or out of range.
    pub fn pick_reward(&mut self, index: usize) {
        if !self.awaiting_reward() {
            return;
        }
        let Some(offer) = self.offers.get(index) else {
            return;
        };
        let line = run::apply_choice(&mut self.run, offer);
        self.push_log(line);
        self.offers.clear();
        self.offers_generation += 1;
        self.enter_manage();
    }

    /// Whether the manage phase is waiting for the player's swaps.
    pub const fn in_manage(&self) -> bool {
        matches!(self.phase, Phase::Manage)
    }

    /// Switches the manage selection between the loadout, the pack, and the
    /// potion belt.
    pub fn switch_manage_focus(&mut self) {
        self.manage_focus = match self.manage_focus {
            ManageFocus::Loadout => ManageFocus::Pack,
            ManageFocus::Pack => ManageFocus::Belt,
            ManageFocus::Belt => ManageFocus::Loadout,
        };
        self.manage_selected = 0;
        self.refresh_manage();
    }

    /// Moves the manage selection by `delta`, clamped to the focused list.
    pub fn move_manage_selection(&mut self, delta: i32) {
        let len = self.manage_len();
        if len == 0 {
            self.manage_selected = 0;
            return;
        }
        let step = usize::try_from(delta.unsigned_abs()).unwrap_or_default();
        self.manage_selected = if delta < 0 {
            self.manage_selected.saturating_sub(step)
        } else {
            (self.manage_selected + step).min(len - 1)
        };
        self.refresh_manage();
    }

    /// Unequips the selected loadout item into the pack, or reports why the
    /// move was rejected (`inventory-swap`).
    pub fn unequip_selected(&mut self) {
        if self.manage_focus != ManageFocus::Loadout {
            return;
        }
        let Some(candidate) = self.run.items.get(self.manage_selected).cloned() else {
            return;
        };
        let moved = itemization::unequip_to_pack(
            &mut self.run.items,
            &mut self.run.pack,
            self.manage_selected,
        );
        self.manage_notice = match moved {
            Ok(item) => format!("unequipped {}", run::item_line(&item)),
            Err(rejection) => run::move_rejection_reason(&self.run, rejection, &candidate),
        };
        self.clamp_manage_selection();
        self.refresh_manage();
    }

    /// Equips the selected pack item into the loadout, or reports why the
    /// move was rejected (`inventory-swap`).
    pub fn equip_selected(&mut self) {
        if self.manage_focus != ManageFocus::Pack {
            return;
        }
        let Some(candidate) = self.run.pack.get(self.manage_selected).cloned() else {
            return;
        };
        let moved = itemization::equip_from_pack(
            &mut self.run.items,
            &mut self.run.pack,
            self.manage_selected,
            self.run.stats.stability,
        );
        self.manage_notice = match moved {
            Ok(item) => format!("equipped {}", run::item_line(&item)),
            Err(rejection) => run::move_rejection_reason(&self.run, rejection, &candidate),
        };
        self.clamp_manage_selection();
        self.refresh_manage();
    }

    /// Drinks the selected belt potion during the manage phase, or reports
    /// why the use was refused (design decision 7, `active-potion-use`).
    pub fn drink_selected(&mut self) {
        if self.manage_focus != ManageFocus::Belt {
            return;
        }
        self.manage_notice = run::use_potion(&mut self.run, self.manage_selected);
        self.clamp_manage_selection();
        self.refresh_manage();
    }

    /// Leaves the manage phase for the next wave's header.
    pub fn finish_manage(&mut self) {
        if self.in_manage() {
            self.advance_stage();
        }
    }

    /// Flips the autobattle setting during the manage phase (design decision
    /// 4, `combat-agency`): the next battle fights in the new mode.
    pub fn toggle_autobattle(&mut self) {
        if !self.in_manage() {
            return;
        }
        self.manage_notice = run::toggle_autobattle(&mut self.run);
        self.refresh_manage();
    }

    /// Whether the between-rounds pause is waiting for the player's actions
    /// (design decisions 1/4a, `combat-agency`).
    pub const fn awaiting_step(&self) -> bool {
        matches!(self.phase, Phase::StepWait)
    }

    /// The autobattle setting the current and next battles read (design
    /// decision 4, `combat-agency`): on means automatic rounds with the
    /// auto-drink policy and pause-and-queue potions; off means stepped
    /// playback with designation and immediate drinking.
    pub const fn autobattle(&self) -> bool {
        self.run.autobattle
    }

    /// Arms the between-rounds belt pause for the current battle (design
    /// decision 4a, `combat-agency`): with autobattling on, combat otherwise
    /// resolves automatically, and the pause is the player's between-rounds
    /// access to the belt. A no-op while a pause already waits.
    pub const fn request_belt_pause(&mut self) {
        if !self.awaiting_step() {
            self.pending_pause = true;
        }
    }

    /// Resolves the battle's next round after a between-rounds pause (design
    /// decisions 1/4a, `combat-agency`): the player's designation and queued
    /// potion are already on the battle, so the round this resolves is the
    /// one they color.
    pub fn resume_step(&mut self) {
        if self.awaiting_step() {
            self.resolve_next_round();
        }
    }

    /// Designates the standing enemy at formation position `index` (0-based)
    /// as the volley's target during a stepping pause (design decision 2,
    /// `combat-agency`): the designation persists until the enemy falls, and
    /// the display volley follows it while its view stands.
    pub fn step_designate(&mut self, index: usize) {
        if !self.awaiting_step() || self.run.autobattle {
            return;
        }
        let Some((id, name)) = self
            .battle
            .as_ref()
            .and_then(|battle| battle.enemies.get(index))
            .map(|foe| (foe.id, foe.entry.name))
        else {
            self.step_notice = String::from("no enemy standing there");
            self.refresh_step_banner();
            return;
        };
        if let Some(battle) = &mut self.battle {
            battle.designate(id);
        }
        self.designation = Some(id);
        self.step_notice = format!("designated {name}");
        self.refresh_step_banner();
    }

    /// Queues the belt potion at `index` (0-based) during an autobattling
    /// pause (design decision 4a, `combat-agency`): the potion applies at
    /// the start of the character's next turn, and the single slot refuses a
    /// second queue.
    pub fn step_queue(&mut self, index: usize) {
        if !self.awaiting_step() || !self.run.autobattle {
            return;
        }
        let queued = self
            .battle
            .as_mut()
            .is_some_and(|battle| battle.queue_potion(index));
        self.step_notice = if queued {
            "potion queued — it applies at the start of your next turn".to_owned()
        } else if self
            .battle
            .as_ref()
            .is_some_and(|battle| battle.queued_potion.is_some())
        {
            "a potion is already queued — it applies next turn".to_owned()
        } else {
            "no potion on the belt there".to_owned()
        };
        self.refresh_step_banner();
    }

    /// Retreats the battle during a stepping pause (design decisions 1/2/4,
    /// `retreat`): the run's once-per-run retreat ends the fight between
    /// rounds — attrition and earned essence carry as-is, the wave's reward
    /// is forfeit, and the wave repeats — and a spent retreat is refused,
    /// leaving the battle and the run unchanged.
    pub fn step_retreat(&mut self) {
        if !self.awaiting_step() {
            return;
        }
        if self.run.retreat_spent {
            self.step_notice = String::from("the retreat is spent — this run has no retreat left");
            self.refresh_step_banner();
            return;
        }
        self.run.retreat_spent = true;
        if let Some(battle) = self.battle.as_mut() {
            battle.retreat();
        }
        // A retreat is an ending, never a resolved one (design decision 4):
        // the trace ends mid-fight exactly as the rounds left it.
        self.decide_battle(BattleResult::Retreated);
    }

    /// Cycles the between-rounds pack fire selection to the next carried
    /// item (design decision 1, `active-trigger-use`): the selection wraps
    /// through the pack, and firing is agency-only (design decision 3), so
    /// the cycle is inert while autobattling.
    pub fn cycle_pack_selection(&mut self) {
        if !self.awaiting_step() || self.run.autobattle {
            return;
        }
        let len = self.battle_pack_len();
        if len > 0 {
            self.pack_selected = (self.pack_selected + 1) % len;
        }
        self.refresh_step_banner();
    }

    /// Fires the selected pack item's triggered effect during a stepping
    /// pause (design decisions 1/3, `active-trigger-use`): the effect
    /// applies to the battle state now with the effect's own targeting, and
    /// a missing or non-triggered carried item is refused, leaving the
    /// battle unchanged. Firing never spends the item — the once-per-round
    /// bound is the pause's action (design decision 2), so the reserve
    /// survives to fire again.
    pub fn step_fire(&mut self) {
        if !self.awaiting_step() || self.run.autobattle {
            return;
        }
        let fired = self
            .battle
            .as_mut()
            .is_some_and(|battle| battle.use_pack_item(self.pack_selected));
        if fired {
            // A rebuild fire restores a shield the view draws, and poison
            // leaves the shields alone — syncing both from the battle state
            // covers either effect.
            if let Some(battle) = &self.battle {
                self.player_view.physical_shield = battle.player.combatant.physical_shield.current;
                self.player_view.magical_shield = battle.player.combatant.magical_shield.current;
            }
            self.step_notice = String::from("you fire the carried item — the effect lands now");
        } else if self.battle_pack_len() == 0 {
            self.step_notice = String::from("no carried item there");
        } else {
            self.step_notice = String::from("that carried item has no trigger to fire");
        }
        self.refresh_step_banner();
    }

    /// Drinks the selected belt potion immediately during a stepping pause
    /// (design decision 3, `combat-agency`): the effect lands on the battle
    /// state now, and a heal lifts the Health bar with it.
    pub fn drink_step_selected(&mut self) {
        if !self.awaiting_step() || self.run.autobattle {
            return;
        }
        let name = self
            .battle
            .as_ref()
            .and_then(|battle| battle.player.potions.get(self.belt_selected))
            .map_or("potion", |potion| {
                potions::potion_definition(potion.id).name
            });
        let before = self
            .battle
            .as_ref()
            .map_or(0, |battle| battle.player.combatant.health.current);
        let drank = self
            .battle
            .as_mut()
            .is_some_and(|battle| battle.drink(self.belt_selected));
        if drank {
            let after = self
                .battle
                .as_ref()
                .map_or(0, |battle| battle.player.combatant.health.current);
            let restored = after - before;
            self.player_view.health += restored;
            self.step_notice = if restored > 0 {
                format!("you drink the {name} — +{restored} health (now {after})")
            } else {
                format!("you drink the {name} — the effect lands now")
            };
        } else {
            self.step_notice = String::from("no potion on the belt there");
        }
        self.clamp_belt_selection();
        self.refresh_step_banner();
    }

    /// Moves the between-rounds belt selection by `delta`, clamped to the
    /// battle's belt.
    pub fn move_belt_selection(&mut self, delta: i32) {
        if !self.awaiting_step() {
            return;
        }
        let len = self.battle_belt_len();
        if len == 0 {
            self.belt_selected = 0;
            return;
        }
        let step = usize::try_from(delta.unsigned_abs()).unwrap_or_default();
        self.belt_selected = if delta < 0 {
            self.belt_selected.saturating_sub(step)
        } else {
            (self.belt_selected + step).min(len - 1)
        };
        self.refresh_step_banner();
    }

    /// Enters the manage phase: swapping between the loadout and the pack,
    /// out of combat (design decision 2, `inventory-swap`). The clock is
    /// frozen like the reward phase's; `Enter` moves on.
    fn enter_manage(&mut self) {
        self.manage_focus = ManageFocus::Loadout;
        self.manage_selected = 0;
        self.manage_notice.clear();
        self.refresh_manage();
        self.phase = Phase::Manage;
        // Frozen: the phase ends only on the player's `Enter`, so the clock
        // never expires.
        self.clock = f32::INFINITY;
    }

    /// The focused manage list's length.
    const fn manage_len(&self) -> usize {
        match self.manage_focus {
            ManageFocus::Belt => self.run.potions.len(),
            ManageFocus::Loadout => self.run.items.len(),
            ManageFocus::Pack => self.run.pack.len(),
        }
    }

    /// Clamps the selection back into the focused list after a move changed
    /// its length.
    fn clamp_manage_selection(&mut self) {
        let len = self.manage_len();
        if len == 0 {
            self.manage_selected = 0;
        } else {
            self.manage_selected = self.manage_selected.min(len - 1);
        }
    }

    /// Rebuilds the manage banner and refreshes the header, so the loadout
    /// folds (sets, affinity, summary) read the new arrangement live (design
    /// decision 6, `inventory-swap`).
    fn refresh_manage(&mut self) {
        self.banner = manage_banner(self);
        self.header = stage_header(&self.stage, &self.run);
    }

    /// The battle's belt length, for the between-rounds selection.
    const fn battle_belt_len(&self) -> usize {
        match &self.battle {
            Some(battle) => battle.player.potions.len(),
            None => 0,
        }
    }

    /// The battle's pack length, for the between-rounds fire selection.
    const fn battle_pack_len(&self) -> usize {
        match &self.battle {
            Some(battle) => battle.player.pack.len(),
            None => 0,
        }
    }

    /// Clamps the belt selection back into the belt after a drink shortened
    /// it.
    fn clamp_belt_selection(&mut self) {
        let len = self.battle_belt_len();
        self.belt_selected = if len == 0 {
            0
        } else {
            self.belt_selected.min(len - 1)
        };
    }

    /// Rebuilds the between-rounds banner so it reads the latest battle
    /// state.
    fn refresh_step_banner(&mut self) {
        self.banner = step_banner(self);
    }

    /// The current round's log, if the trace has one.
    fn current_round(&self) -> Option<&RoundLog> {
        self.battle
            .as_ref()
            .and_then(|battle| battle.trace.get(self.round_index))
    }

    /// The current strike, if the round has one left to reveal.
    fn current_strike(&self) -> Option<Strike> {
        self.current_round()
            .and_then(|round| round.strikes.get(self.strike_index))
            .cloned()
    }

    /// Generates the current wave's encounter, resolves its first round,
    /// builds fresh views, and starts the trace.
    ///
    /// Both settings step the battle (design decision 1, `combat-agency`):
    /// only the first round resolves now. With autobattling on the later
    /// rounds resolve themselves at each boundary; with it off each waits
    /// for the player's between-round actions.
    fn begin_battle(&mut self) {
        self.stage = run::stage_at(self.wave_index);
        self.pre_signature = self.run.stats.signature();
        let mut battle = Battle::new(run::player_combatant(&self.run), self.stage.foes.clone());
        self.step_outcome = battle::resolve_round(&mut battle);
        self.designation = None;
        self.belt_selected = 0;
        // The pack selection rides the battle, not the pause: the pack is
        // stable within a fight, but manage-phase swapping between fights
        // changes it, so a fresh battle starts the fire selection at zero.
        self.pack_selected = 0;
        self.pending_pause = false;
        self.step_notice.clear();
        self.player_view = ViewStats::fresh(
            PLAYER_SOURCE,
            START_HEALTH,
            START_MAGICAL_SHIELD,
            START_PHYSICAL_SHIELD,
        );
        // Attrition: the bar's full width is the run's budget, and it opens at
        // the Health carried into this fight.
        self.player_view.health = self.run.health;
        self.foe_views = self
            .stage
            .foes
            .iter()
            .map(|foe| {
                ViewStats::fresh(
                    foe.name,
                    foe.health,
                    foe.magical_shield,
                    foe.physical_shield,
                )
            })
            .collect();
        self.log.clear();
        self.banner.clear();
        self.battle = Some(battle);
        self.round_index = 0;
        self.strike_index = 0;
        self.views_generation += 1;
        self.phase = Phase::RoundHeader;
        self.clock = ROUND_HEADER_SECS;
    }

    /// Shows the round header line and starts revealing its strikes.
    fn begin_round(&mut self) {
        if let Some(line) = self.current_round().map(round_header_line) {
            self.push_log(line);
        }
        // Drinks the round applied to Health are revealed at the round's
        // start so the Health bar stays in step with the snapshot: the
        // queued potion (design decision 4a, `combat-agency`) landed before
        // the strikes, the auto-drink (design decision 5,
        // `active-potion-use`) after them. They are cloned out first so the
        // view can be updated while the trace stays borrowed.
        let drinks = self
            .current_round()
            .map(|round| (round.queued_drinks.clone(), round.auto_drinks.clone()));
        if let Some((queued, auto)) = drinks {
            for drink in queued {
                self.player_view.health += drink.restored;
                let definition = potions::potion_definition(drink.potion);
                if drink.restored > 0 {
                    self.push_log(format!(
                        "you drink a {} — +{} health",
                        definition.name, drink.restored
                    ));
                } else {
                    self.push_log(format!("you drink a {}", definition.name));
                }
            }
            for drink in auto {
                self.player_view.health += drink.restored;
                self.push_log(format!(
                    "you drink a healing potion — +{} health",
                    drink.restored
                ));
            }
        }
        self.phase = Phase::Strike;
        self.clock = STRIKE_SECS;
    }

    /// Reveals the next strike, or closes the round once they run out.
    fn reveal_strike(&mut self) {
        let Some(strike) = self.current_strike() else {
            self.push_round_tail();
            self.phase = Phase::RoundEnd;
            self.clock = ROUND_END_SECS;
            return;
        };
        self.apply_strike(&strike);
        self.push_log(strike_line(&strike));
        self.strike_index += 1;
        self.clock = STRIKE_SECS;
    }

    /// Folds a revealed strike into the display state.
    fn apply_strike(&mut self, strike: &Strike) {
        let Some(target) = self.target_view(strike) else {
            return;
        };
        target.absorb(strike.damage_type, &strike.damage);
    }

    /// Resolves who a strike lands on: poison hits its named target, the
    /// player's volley hits the designated enemy while its view stands or
    /// the frontmost enemy otherwise, and enemy strikes hit you.
    fn target_view(&mut self, strike: &Strike) -> Option<&mut ViewStats> {
        if strike.damage_type == DamageType::Poison {
            return self.find_view(&strike.source);
        }
        if strike.source == PLAYER_SOURCE {
            // The designation drives the display volley (design decision 2):
            // the designated enemy takes the hit while its view stands, and
            // a kill carries the rest onto the frontmost survivor — the same
            // carry the core's volley does.
            let designated = self
                .designation
                .filter(|id| self.foe_views.get(*id).is_some_and(ViewStats::alive));
            return match designated {
                Some(id) => self.foe_views.get_mut(id),
                None => self.foe_views.iter_mut().find(|view| view.alive()),
            };
        }
        Some(&mut self.player_view)
    }

    /// Finds a view by the name a strike or trigger carries.
    fn find_view(&mut self, name: &str) -> Option<&mut ViewStats> {
        if self.player_view.name == name {
            return Some(&mut self.player_view);
        }
        self.foe_views.iter_mut().find(|view| view.name == name)
    }

    /// Logs the round's triggered item effects and lifecycle state.
    fn push_round_tail(&mut self) {
        for line in self.round_tail_lines() {
            self.push_log(line);
        }
    }

    /// The round's trigger and lifecycle lines, if the trace has the round.
    fn round_tail_lines(&self) -> Vec<String> {
        let Some(round) = self.current_round() else {
            return Vec::new();
        };
        let mut lines = round
            .item_triggers
            .iter()
            .map(trigger_line)
            .collect::<Vec<_>>();
        if round.state != UniquenessState::Blank {
            lines.push(format!("state: {:?}", round.state));
        }
        lines
    }

    /// Moves to the next round, or to the battle result once the fight ends.
    ///
    /// The battle continues only while the last resolved round left it
    /// standing (design decision 1, `combat-agency`): the next round
    /// resolves now — automatically with autobattling on, or after the
    /// player's between-round actions when it is off, and at a pause the
    /// player armed (design decision 4a).
    fn close_round(&mut self) {
        if self.step_outcome == RoundOutcome::Ongoing {
            if !self.run.autobattle || self.pending_pause {
                self.pending_pause = false;
                self.enter_step_wait();
                return;
            }
            self.resolve_next_round();
            return;
        }
        // The battle is decided: fold the essence in — the stepping resolve
        // only just finished — and show the result.
        let result: BattleResult = self.step_outcome.into();
        self.decide_battle(result);
    }

    /// Records how the battle ended, folds the essence gained in the fight
    /// into the run's totals for display, logs the result, and moves to the
    /// battle-end phase. Shared by the resolved endings and the retreat
    /// ending (design decision 4, `retreat`).
    fn decide_battle(&mut self, result: BattleResult) {
        self.battle_result = result;
        if let Some(battle) = &self.battle {
            self.essence_gained = battle.player.stats.signature() - self.pre_signature;
        }
        self.push_log(result_line(self.battle_result));
        self.push_log(format!("essence gained: {}", self.essence_gained));
        self.phase = Phase::BattleEnd;
        self.clock = BATTLE_END_SECS;
    }

    /// Resolves the battle's next round and reveals it (design decision 1,
    /// `combat-agency`). The player's designation and queued potion are
    /// already on the battle, so the round this resolves is the one they
    /// color.
    fn resolve_next_round(&mut self) {
        if let Some(battle) = &mut self.battle {
            self.step_outcome = battle::resolve_round(battle);
        }
        self.round_index += 1;
        // The strike cursor is a per-round index into the trace, so it
        // restarts with the round or every later round reveals no strikes.
        self.strike_index = 0;
        self.phase = Phase::RoundHeader;
        self.clock = ROUND_HEADER_SECS;
    }

    /// Enters the between-rounds pause: the clock freezes and the banner
    /// opens the player's between-round menu (design decisions 1/4a,
    /// `combat-agency`).
    fn enter_step_wait(&mut self) {
        self.belt_selected = 0;
        self.step_notice.clear();
        self.refresh_step_banner();
        self.phase = Phase::StepWait;
        // Frozen: the phase ends only on the player's `Enter`, so the clock
        // never expires.
        self.clock = f32::INFINITY;
    }

    /// Carries the outcome back into the run and reveals the reward offer or
    /// the end. A retreat repeats the wave without the reward (design
    /// decision 1, `retreat`); only defeat and stalemate end the run.
    fn finish_battle(&mut self) {
        let Some(battle) = self.battle.take() else {
            self.enter_epilogue();
            return;
        };
        run::carry_back(&mut self.run, battle);
        // The fight is over and its trace is gone, so rebuild the visuals to
        // clear the combatants and side bars: without this the reward phase
        // (and a retreated wave's header) would keep drawing the finished
        // fight's sprites. `begin_battle` bumps the same counter to spawn them.
        self.views_generation += 1;
        if self.battle_result == BattleResult::Retreated {
            // The wave repeats, not skips (design decision 1, `retreat`):
            // the counter stays put and the same deterministic encounter is
            // re-fought with the attrition it carried out.
            self.begin_wave();
            return;
        }
        if self.battle_result != BattleResult::Victory {
            self.push_log("the run ends here.".to_owned());
            self.enter_epilogue();
            return;
        }
        self.offers = run::offers_for(self.wave_index);
        self.offers_generation += 1;
        self.banner.clear();
        self.banner.push_str("choose a reward — 1 / 2 / 3");
        self.phase = Phase::Reward;
        // Frozen: the phase ends only on the player's pick, so the clock
        // never expires and the speed and pause keys are inert here.
        self.clock = f32::INFINITY;
    }

    /// Generates the next wave and shows its header.
    fn advance_stage(&mut self) {
        self.wave_index += 1;
        self.begin_wave();
    }

    /// Generates the current wave's encounter and shows its header. A
    /// retreated wave re-enters through it (design decision 1, `retreat`):
    /// the index stays put — generation is deterministic from the index, so
    /// the same encounter is re-fought with the attrition it carried out.
    fn begin_wave(&mut self) {
        self.banner.clear();
        self.stage = run::stage_at(self.wave_index);
        self.header = stage_header(&self.stage, &self.run);
        self.phase = Phase::StageIntro;
        self.clock = INTRO_SECS;
    }

    /// Shows the end-of-run summary — with the waves cleared as the score —
    /// and stops the clock.
    fn enter_epilogue(&mut self) {
        self.banner = epilogue_text(&self.run, self.wave_index - 1);
        self.phase = Phase::Epilogue;
        self.views_generation += 1;
        self.done = true;
    }

    /// Appends a line to the battle log.
    fn push_log(&mut self, line: String) {
        self.log.push(line);
    }

    /// Whether a battle's trace is loaded and its visuals should exist.
    pub const fn has_battle(&self) -> bool {
        self.battle.is_some()
    }

    /// The top panel's title line: the wave number and the stage's name.
    pub fn wave_title(&self) -> String {
        format!("Wave {} — {}", self.wave_index, self.stage.name)
    }

    /// The left panel's inventory section: the equipped loadout, the carried
    /// pack, and the potion belt, each with its count and every entry.
    pub fn inventory_panel(&self) -> String {
        let mut lines = Vec::new();
        inventory_section(
            &mut lines,
            "Loadout",
            &self
                .run
                .items
                .iter()
                .map(run::item_line)
                .collect::<Vec<_>>(),
        );
        inventory_section(
            &mut lines,
            "Pack",
            &self.run.pack.iter().map(run::item_line).collect::<Vec<_>>(),
        );
        let belt = self
            .run
            .potions
            .iter()
            .map(|potion| String::from(potions::potion_definition(potion.id).name))
            .collect::<Vec<_>>();
        inventory_section(&mut lines, "Belt", &belt);
        lines.join("\n")
    }
}

/// Appends one inventory section (a counted header plus its entries, or an
/// "(empty)" placeholder) to `lines`.
fn inventory_section(lines: &mut Vec<String>, name: &str, entries: &[String]) {
    lines.push(format!("{name} ({})", entries.len()));
    if entries.is_empty() {
        lines.push(String::from("  (empty)"));
    } else {
        lines.extend(entries.iter().map(|entry| format!("  {entry}")));
    }
}

/// The manage phase's banner: all three lists with the selection marked, the
/// autobattle setting, the last action or rejection, and the keybindings.
fn manage_banner(playback: &Playback) -> String {
    let mut lines = vec!["=== MANAGE — out of combat ===".to_owned()];
    lines.push(manage_list(
        "loadout",
        &playback.run.items,
        playback.manage_focus == ManageFocus::Loadout,
        playback.manage_selected,
    ));
    lines.push(manage_list(
        "pack",
        &playback.run.pack,
        playback.manage_focus == ManageFocus::Pack,
        playback.manage_selected,
    ));
    lines.push(belt_list(playback));
    lines.push(run::autobattle_line(&playback.run));
    if !playback.manage_notice.is_empty() {
        lines.push(playback.manage_notice.clone());
    }
    lines.push(
        "[tab switch · ↑/↓ select · u unequip · e equip · p drink · a autobattle · enter continue]"
            .to_owned(),
    );
    lines.join("\n")
}

/// The between-rounds banner: the battle state, the formation with the
/// designation marked (setting off), the belt, the pack's fireable items
/// (setting off, design decision 1, `active-trigger-use`), the queue slot
/// (setting on), the retreat's spent state (design decision 2, `retreat`),
/// the last action, and the keybindings (design decisions 1/4a,
/// `combat-agency`).
fn step_banner(playback: &Playback) -> String {
    let Some(battle) = playback.battle.as_ref() else {
        return String::new();
    };
    let mut lines = vec![format!(
        "=== {} — round {} resolves next ===",
        if playback.run.autobattle {
            "PAUSED"
        } else {
            "BETWEEN ROUNDS"
        },
        battle.round + 1
    )];
    lines.push(format!(
        "you {}/{} hp · sig {} · state {:?}",
        battle.player.combatant.health.current,
        battle.player.combatant.health.max,
        battle.player.stats.signature(),
        battle.player.state
    ));
    lines.extend(step_formation_lines(playback, battle));
    lines.extend(step_belt_lines(playback, battle));
    lines.extend(step_pack_lines(playback, battle));
    lines.extend(step_status_lines(playback, battle));
    // The retreat's state rides the run (design decision 2, `retreat`), so
    // the banner shows whether pressing `R` would land or be refused.
    lines.push(if playback.run.retreat_spent {
        "retreat: spent for this run".to_owned()
    } else {
        "retreat: available".to_owned()
    });
    if !playback.step_notice.is_empty() {
        lines.push(playback.step_notice.clone());
    }
    lines.push(if playback.run.autobattle {
        "[digit queue a potion · R retreat · enter resume]".to_owned()
    } else {
        "[digit designate · ↑/↓ belt · Tab pack · F fire · P drink · R retreat · enter next round]"
            .to_owned()
    });
    lines.join("\n")
}

/// The formation lines: numbered and designation-marked with the setting
/// off, informational with it on — designations are ignored then (design
/// decision 4, `combat-agency`).
fn step_formation_lines(playback: &Playback, battle: &Battle) -> Vec<String> {
    if playback.run.autobattle {
        return battle
            .enemies
            .iter()
            .map(|foe| format!("  {} — {}hp", foe.entry.name, foe.combatant.health.current))
            .collect();
    }
    battle
        .enemies
        .iter()
        .enumerate()
        .map(|(index, foe)| {
            let designated = if battle.designated_target == Some(foe.id) {
                " ← designated"
            } else {
                ""
            };
            format!(
                "  [{}] {} — {}hp{}",
                index + 1,
                foe.entry.name,
                foe.combatant.health.current,
                designated
            )
        })
        .collect()
}

/// The belt lines: the capacity header, then each potion with the selection
/// marked in the stepping mode — the queue mode's numbers map to the belt
/// positions directly.
fn step_belt_lines(playback: &Playback, battle: &Battle) -> Vec<String> {
    let mut lines = vec![format!(
        "belt ({}/{})",
        battle.player.potions.len(),
        balance::POTION_BELT_CAPACITY
    )];
    for (index, potion) in battle.player.potions.iter().enumerate() {
        let definition = potions::potion_definition(potion.id);
        let marker = if !playback.run.autobattle && index == playback.belt_selected {
            ">"
        } else {
            " "
        };
        lines.push(format!(
            "  {marker} [{index}] {} — {}",
            definition.name, definition.blurb
        ));
    }
    lines
}

/// The pack's fire lines (design decision 1, `active-trigger-use`): each
/// carried item with the fire selection marked and its triggered effect
/// described — items carry no name of their own, so the effect is the
/// identity. Firing is agency-only (design decision 3), so the lines only
/// appear with the setting off.
fn step_pack_lines(playback: &Playback, battle: &Battle) -> Vec<String> {
    if playback.run.autobattle {
        return Vec::new();
    }
    if battle.player.pack.is_empty() {
        return vec![String::from("pack: nothing carried")];
    }
    let mut lines = vec![format!(
        "pack ({}/{})",
        battle.player.pack.len(),
        balance::pack_capacity()
    )];
    for (index, item) in battle.player.pack.iter().enumerate() {
        let marker = if index == playback.pack_selected {
            ">"
        } else {
            " "
        };
        let description = trigger_description(item).unwrap_or_else(|| String::from("no trigger"));
        lines.push(format!("  {marker} [{index}] {description}"));
    }
    lines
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

/// The status line: the queue slot with the setting on (design decision 4a),
/// the standing designation with it off (design decision 2,
/// `combat-agency`).
fn step_status_lines(playback: &Playback, battle: &Battle) -> Vec<String> {
    if playback.run.autobattle {
        // The queue slot: the pending potion and when it lands, or the
        // empty slot.
        return battle.queued_potion.map_or_else(
            || vec![String::from("queue: empty")],
            |potion| {
                let definition = potions::potion_definition(potion.id);
                vec![format!(
                    "queued: {} — applies at the start of your next turn",
                    definition.name
                )]
            },
        );
    }
    // A standing designation by definition — the core clears it the moment
    // its enemy falls.
    let designated = battle
        .designated_target
        .and_then(|id| battle.enemies.iter().find(|foe| foe.id == id))
        .map_or("none", |foe| foe.entry.name);
    vec![format!("designated: {designated}")]
}

/// The belt's list lines: a header with its capacity, then each potion with
/// the selection marked when the belt is focused.
fn belt_list(playback: &Playback) -> String {
    let focused = playback.manage_focus == ManageFocus::Belt;
    let mut lines = vec![format!(
        "belt ({}/{})",
        playback.run.potions.len(),
        balance::POTION_BELT_CAPACITY
    )];
    if playback.run.potions.is_empty() {
        lines.push("  (empty)".to_owned());
        return lines.join("\n");
    }
    for (index, potion) in playback.run.potions.iter().enumerate() {
        let definition = potions::potion_definition(potion.id);
        let marker = if focused && index == playback.manage_selected {
            ">"
        } else {
            " "
        };
        lines.push(format!(
            "  {marker} [{index}] {} — {}",
            definition.name, definition.blurb
        ));
    }
    lines.join("\n")
}

/// One manage list's lines: a header with its count, then each item with the
/// selection marked when this list is focused.
fn manage_list(name: &str, items: &[Item], focused: bool, selected: usize) -> String {
    let mut lines = vec![format!("{name} ({})", items.len())];
    if items.is_empty() {
        lines.push("  (empty)".to_owned());
        return lines.join("\n");
    }
    for (index, item) in items.iter().enumerate() {
        let marker = if focused && index == selected {
            ">"
        } else {
            " "
        };
        lines.push(format!("  {marker} [{index}] {}", run::item_line(item)));
    }
    lines.join("\n")
}

/// The encounter header: the wave name, the formation, and the loadout.
fn stage_header(stage: &Stage, run: &Run) -> String {
    let mut lines = vec![format!("=== {} ===", stage.name)];
    lines.extend(stage.foes.iter().map(run::foe_line));
    lines.push(format!("loadout: {}", run::loadout_summary(run)));
    lines.push(format!(
        "your strike lands for ~{}",
        run::strike_preview(run)
    ));
    lines.join("\n")
}

/// One resolved round's header line.
fn round_header_line(round: &RoundLog) -> String {
    format!(
        "round {} · you {}hp [phys {} · mag {}] · sig {} · {} foe(s) left",
        round.round,
        round.player_health,
        round.player_physical_shield,
        round.player_magical_shield,
        round.signature,
        round.enemies_remaining,
    )
}

/// One strike's log line, labeling the player's own as "You".
fn strike_line(strike: &Strike) -> String {
    let who = if strike.source == PLAYER_SOURCE {
        "You"
    } else {
        strike.source.as_str()
    };
    format!(
        "{who:<7} {:<8} power {:>2} -> shield {:>2} · health {:>2}",
        format!("{:?}", strike.damage_type).to_lowercase(),
        strike.damage.power,
        strike.damage.shield,
        strike.damage.health,
    )
}

/// One triggered item effect's log line.
fn trigger_line(trigger: &ItemTrigger) -> String {
    match trigger.kind {
        EffectKind::RebuildShield { .. } => format!(
            "an item rebuilds {} shield on {}",
            trigger.restored, trigger.target
        ),
        EffectKind::ApplyPoison(_) => format!("poison seeps into {}", trigger.target),
        other => format!("item effect {:?} -> {}", other, trigger.target),
    }
}

/// How the battle ended.
fn result_line(result: BattleResult) -> String {
    match result {
        BattleResult::Victory => "** Victory **".to_owned(),
        BattleResult::Defeat => "** Defeat **".to_owned(),
        BattleResult::Retreated => {
            "** Retreat ** — the wave's reward is forfeit; the wave repeats".to_owned()
        }
        BattleResult::Stalemate => "** Stalemate **".to_owned(),
    }
}

/// The end-of-run summary card, with the waves cleared as the score.
fn epilogue_text(run: &Run, waves_cleared: i32) -> String {
    let mut lines = vec!["=== RUN COMPLETE ===".to_owned()];
    lines.push(format!(
        "Waves cleared: {waves_cleared} — the run ends here."
    ));
    lines.push("Rewards taken:".to_owned());
    lines.extend(run.acquired.iter().map(|name| format!(" - {name}")));
    lines.push(format!(
        "Essence: solar {} · lunar {} · signature {}",
        run.stats.solar,
        run.stats.lunar,
        run.stats.signature()
    ));
    lines.join("\n")
}
