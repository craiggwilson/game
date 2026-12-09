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
    self, Battle, BattleResult, DamageReport, DamageType, ItemTrigger, RoundLog, Strike,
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

    /// The fraction of `layer` remaining, clamped to the bar's 0..1 range.
    pub fn fraction(&self, layer: Layer) -> f32 {
        let (current, max) = match layer {
            Layer::Health => (self.health, self.max_health),
            Layer::Physical => (self.physical_shield, self.max_physical_shield),
            Layer::Magical => (self.magical_shield, self.max_magical_shield),
        };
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
    /// The resolved battle whose trace is being replayed.
    battle: Option<Battle>,
    /// How the current battle ended.
    battle_result: BattleResult,
    /// Seconds left on the current phase's clock.
    clock: f32,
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
    /// Whether playback is paused.
    pub paused: bool,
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
    /// A fresh playback of the generated run, starting at wave 1.
    pub fn new() -> Self {
        let run = Run::new();
        let stage = run::stage_at(1);
        let header = stage_header(&stage, &run);
        Self {
            banner: String::new(),
            battle: None,
            battle_result: BattleResult::Victory,
            clock: INTRO_SECS,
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
            paused: false,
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
            // The reward and manage phases wait for the player (the input
            // system calls [`Playback::pick_reward`] /
            // [`Playback::unequip_selected`] and friends); their clocks are
            // frozen.
            Phase::Reward | Phase::Manage => {}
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

    /// Generates the current wave's encounter, resolves its battle, builds
    /// fresh views, and starts the trace.
    fn begin_battle(&mut self) {
        self.stage = run::stage_at(self.wave_index);
        self.pre_signature = self.run.stats.signature();
        let mut battle = Battle::new(run::player_combatant(&self.run), self.stage.foes.clone());
        self.battle_result = battle::resolve_battle(&mut battle);
        self.essence_gained = battle.player.stats.signature() - self.pre_signature;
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
        // An auto-drink fired mid-round in the resolved battle; revealing it
        // at the round's start keeps the Health bar in step with the snapshot
        // (design decision 5, `active-potion-use`). The drinks are cloned out
        // first so the view can be updated while the trace stays borrowed.
        if let Some(drinks) = self.current_round().map(|round| round.auto_drinks.clone()) {
            for drink in drinks {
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
    /// player's volley hits the frontmost enemy, and enemy strikes hit you.
    fn target_view(&mut self, strike: &Strike) -> Option<&mut ViewStats> {
        if strike.damage_type == DamageType::Poison {
            return self.find_view(&strike.source);
        }
        if strike.source == PLAYER_SOURCE {
            return self.foe_views.iter_mut().find(|view| view.alive());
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

    /// Moves to the next round, or to the battle result once the trace ends.
    fn close_round(&mut self) {
        self.round_index += 1;
        let more_rounds = self
            .battle
            .as_ref()
            .is_some_and(|battle| self.round_index < battle.trace.len());
        if more_rounds {
            self.phase = Phase::RoundHeader;
            self.clock = ROUND_HEADER_SECS;
            return;
        }
        self.push_log(result_line(self.battle_result));
        self.push_log(format!("essence gained: {}", self.essence_gained));
        self.phase = Phase::BattleEnd;
        self.clock = BATTLE_END_SECS;
    }

    /// Carries the outcome back into the run and reveals the reward offer or
    /// the end.
    fn finish_battle(&mut self) {
        let Some(battle) = self.battle.take() else {
            self.enter_epilogue();
            return;
        };
        run::carry_back(&mut self.run, battle);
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
}

/// The manage phase's banner: all three lists with the selection marked, the
/// last action or rejection, and the keybindings.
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
    if !playback.manage_notice.is_empty() {
        lines.push(playback.manage_notice.clone());
    }
    lines.push(
        "[tab switch · ↑/↓ select · u unequip · e equip · p drink · enter continue]".to_owned(),
    );
    lines.join("\n")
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
