//! The presentation state machine: drive the live battle exchange by
//! exchange on a paced clock.
//!
//! One run, one timeline: generated waves and carried-over run state live
//! here, and the strike phase steps the current battle once per clock tick
//! (`Battle::step`). The scene reads the live model directly, so there is no
//! trace cursor and no view mirror to drift from it (design decision 5,
//! `incremental-battle-stepping`).

// Bevy system parameters are always owned by the schedule; the lint's
// by-reference suggestion cannot be expressed in a system signature.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Bevy system parameters must be owned"
)]

use bevy::prelude::*;
use game::balance;
use game::battle::{
    Attack, Battle, BattleResult, DamageResponse, DamageType, ItemTrigger, Resistances,
    RoundOutcome, StepEvent, StepOutcome, Strike,
};
use game::catalog;
use game::components::{Item, Slot, UniquenessState};
use game::itemization;
use game::items::{self, EffectKind, ShieldKind};
use game::potions;
use game::reward::RewardChoice;
use game::rng::battle_seed;

use crate::run::{self, PLAYER_SOURCE, ROUND_PAUSE_MS, Run, STRIKE_PAUSE_MS, Stage};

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
/// The strike flash's duration in seconds: the struck combatant's tint
/// decays from full to none across it (task 6.3, design decision 8).
pub const STRIKE_FLASH_SECS: f32 = 0.25;

/// Which combatant the strike flash struck (task 6.3), resolved from the
/// strike's target at the moment it lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Struck {
    /// The player.
    Player,
    /// The enemy with this id.
    Foe(usize),
}

/// Where a dragged carried item can drop and whether the core accepts it,
/// computed from the itemization rules on drag start (design decision 5).
/// The scene outlines the doll slot matching `slot` when `legal` and dims
/// the rest; it computes no legality itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackItemDrag {
    /// The doll slot the item equips into, if it has one.
    pub slot: Option<Slot>,
    /// Whether the core accepts the item into that slot right now.
    pub legal: bool,
}

/// One phase of the run's presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Showing the stage header before the battle resolves.
    StageIntro,
    /// Showing the round header line.
    RoundHeader,
    /// Stepping the battle one exchange at a time.
    Strike,
    /// Pausing at the round's close.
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

/// The whole presentation: the current generated wave, the carried run state,
/// and the live battle the strike phase steps.
#[derive(Resource)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "done, inventory_open, log_visible, paused, and pending_pause are independent playback flags toggled by distinct keys and buttons; collapsing them into an enum would rework how playback state is modeled"
)]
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
    /// Whether the run has finished playing out.
    pub done: bool,
    /// Essence gained in the current battle, for the result line.
    essence_gained: i32,
    /// Stage header text.
    pub header: String,
    /// Bumped whenever the inventory overlay must be rebuilt: raised or
    /// lowered, the loadout or pack changed, the manage selection moved, or
    /// the autobattle setting flipped.
    inventory_generation: u32,
    /// Whether the inventory overlay is raised over the center panel by the
    /// player's toggle; the manage phase raises it regardless.
    inventory_open: bool,
    /// Battle log lines, oldest first.
    pub log: Vec<String>,
    /// Whether the bottom panel's battle log is visible; it starts hidden and
    /// the player toggles it (prototype-playable-ui, design decision 6).
    log_visible: bool,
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
    /// The carried-over run state.
    run: Run,
    /// The current encounter, generated from the wave index.
    stage: Stage,
    /// Bumped whenever the between-rounds agency overlay must be rebuilt:
    /// any between-rounds action changed the belt, the pack, the selection,
    /// or the banner (task 6.1's scene sync key).
    step_generation: u32,
    /// The between-rounds pause's last action or rejection notice.
    step_notice: String,
    /// How the last resolved round of a stepped battle left the fight
    /// (design decision 1, `combat-agency`); the stepper stops on a
    /// non-`Ongoing` outcome.
    step_outcome: RoundOutcome,
    /// Playback speed factor set by the keyboard.
    pub speed: f32,
    /// Seconds left on the strike flash, decayed with the real-time clock
    /// (task 6.3, design decision 7: the timer lives here).
    strike_flash: f32,
    /// The combatant the last strike landed on, while its flash is live.
    struck: Option<Struck>,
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
            done: false,
            essence_gained: 0,
            header,
            inventory_generation: 0,
            inventory_open: false,
            log: Vec::new(),
            log_visible: false,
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
            run,
            stage,
            step_generation: 0,
            step_notice: String::new(),
            step_outcome: RoundOutcome::Ongoing,
            speed: 1.0,
            strike_flash: 0.0,
            struck: None,
            views_generation: 0,
            wave_index: 1,
        }
    }
}

/// Advances the playback clock and steps the state machine as phases expire.
pub fn advance_playback(time: Res<Time>, mut playback: ResMut<Playback>) {
    // The strike flash is a real-time readout (design decision 8), so it
    // decays even while the clock is frozen or the run is done.
    if playback.strike_flash > 0.0 {
        playback.strike_flash -= time.delta_secs();
        if playback.strike_flash <= 0.0 {
            playback.strike_flash = 0.0;
            playback.struck = None;
        }
    }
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
            Phase::Strike => self.step_battle(),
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

    /// Unequips the loadout item at `loadout_index` into the pack, or reports
    /// why the move was rejected (`inventory-swap`). The item-based core the
    /// `U` key and drag-and-drop drops both call (design decision 5).
    pub fn unequip_loadout_item(&mut self, loadout_index: usize) {
        let Some(candidate) = self.run.items.get(loadout_index).cloned() else {
            return;
        };
        let moved =
            itemization::unequip_to_pack(&mut self.run.items, &mut self.run.pack, loadout_index);
        self.manage_notice = match moved {
            Ok(item) => format!("unequipped {}", run::item_line(&item)),
            Err(rejection) => run::move_rejection_reason(&self.run, rejection, &candidate),
        };
        self.clamp_manage_selection();
        self.refresh_manage();
    }

    /// Equips the pack item at `pack_index` into the loadout, or reports why
    /// the move was rejected (`inventory-swap`). The item-based core the `E`
    /// key and drag-and-drop drops both call (design decision 5).
    pub fn equip_pack_item(&mut self, pack_index: usize) {
        let Some(candidate) = self.run.pack.get(pack_index).cloned() else {
            return;
        };
        let moved = itemization::equip_from_pack(
            &mut self.run.items,
            &mut self.run.pack,
            pack_index,
            self.run.stats.stability,
        );
        self.manage_notice = match moved {
            Ok(item) => format!("equipped {}", run::item_line(&item)),
            Err(rejection) => run::move_rejection_reason(&self.run, rejection, &candidate),
        };
        self.clamp_manage_selection();
        self.refresh_manage();
    }

    /// Unequips the selected loadout item into the pack (the `U` key), or
    /// reports why the move was rejected (`inventory-swap`).
    pub fn unequip_selected(&mut self) {
        if self.manage_focus != ManageFocus::Loadout {
            return;
        }
        self.unequip_loadout_item(self.manage_selected);
    }

    /// Equips the selected pack item into the loadout (the `E` key), or
    /// reports why the move was rejected (`inventory-swap`).
    pub fn equip_selected(&mut self) {
        if self.manage_focus != ManageFocus::Pack {
            return;
        }
        self.equip_pack_item(self.manage_selected);
    }

    /// Drag-and-drop legality for the carried item at `pack_index`: the doll
    /// slot it would equip into and whether the core accepts it right now,
    /// computed from the itemization rules (design decision 5).
    pub fn pack_item_drag(&self, pack_index: usize) -> PackItemDrag {
        self.run.pack.get(pack_index).map_or(
            PackItemDrag {
                slot: None,
                legal: false,
            },
            |item| PackItemDrag {
                slot: item.slot,
                legal: itemization::equip_rejection(
                    &self.run.items,
                    item,
                    self.run.stats.stability,
                )
                .is_none(),
            },
        )
    }

    /// Whether a dragged loadout item can drop into the pack right now: the
    /// pack carries by count, so legality is just pack room (design decision
    /// 5).
    pub fn can_unequip_to_pack(&self) -> bool {
        itemization::can_pack(&self.run.pack)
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

    /// Drinks the belt potion at `index` during the manage phase — the mouse
    /// path mirroring the `P` key (design decision 7, `active-potion-use`):
    /// it calls the same `run::use_potion` as `drink_selected`, so a click
    /// logs identically to selecting the potion and pressing `P`.
    pub fn drink_belt_potion(&mut self, index: usize) {
        if !self.in_manage() {
            return;
        }
        self.manage_notice = run::use_potion(&mut self.run, index);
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

    /// Whether the player has the inventory overlay raised; the manage phase
    /// raises it regardless, and the reward, between-rounds, and end phases
    /// keep their own center content.
    pub const fn inventory_open(&self) -> bool {
        self.inventory_open
    }

    /// Raises or lowers the inventory overlay over the center panel.
    pub const fn toggle_inventory(&mut self) {
        self.inventory_open = !self.inventory_open;
        self.inventory_generation += 1;
    }

    /// The inventory overlay's rebuild generation, for the scene's sync key.
    pub const fn inventory_generation(&self) -> u32 {
        self.inventory_generation
    }

    /// Whether the battle log is visible in the bottom panel.
    pub const fn log_visible(&self) -> bool {
        self.log_visible
    }

    /// Shows or hides the battle log; it starts hidden (prototype-playable-ui,
    /// design decision 6).
    pub const fn toggle_log(&mut self) {
        self.log_visible = !self.log_visible;
    }

    /// The pause control's shared path — the `Space` key and the top panel's
    /// pause button both call it: during a battle the pause is the
    /// between-rounds belt pause (design decision 4a, `combat-agency`);
    /// outside one it freezes the clock.
    pub const fn toggle_pause(&mut self) {
        if self.has_battle() && !self.done {
            self.request_belt_pause();
        } else {
            self.paused = !self.paused;
        }
    }

    /// Whether the between-rounds pause is waiting for the player's actions
    /// (design decisions 1/4a, `combat-agency`).
    pub const fn awaiting_step(&self) -> bool {
        matches!(self.phase, Phase::StepWait)
    }

    /// The belt position the between-rounds pause selects, for the agency
    /// overlay's belt quick slots (task 6.1).
    pub const fn belt_selected(&self) -> usize {
        self.belt_selected
    }

    /// The pack item the between-rounds pause selects for firing, for the
    /// agency overlay's pack quick slots (task 6.1).
    pub const fn pack_selected(&self) -> usize {
        self.pack_selected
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

    /// Moves to the battle's next round after a between-rounds pause (design
    /// decisions 1/4a, `combat-agency`): the player's designation and queued
    /// potion are already on the battle, so the round that opens is the one
    /// they color.
    pub const fn resume_step(&mut self) {
        if self.awaiting_step() {
            self.begin_next_round();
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
            // The scene reads the live battle, so a rebuild's restored
            // shield and a poison tick show up without any syncing here.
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

    /// Rebuilds the inventory overlay and refreshes the header, so the
    /// loadout folds (sets, affinity, summary) read the new arrangement live
    /// (design decision 6, `inventory-swap`). The generation bump is what
    /// tells the scene the doll, pack, belt, and highlights changed.
    fn refresh_manage(&mut self) {
        self.header = stage_header(&self.stage, &self.run);
        self.inventory_generation += 1;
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
    /// state, and bumps the agency overlay's rebuild generation (task 6.1):
    /// every between-rounds action changed the belt, the pack, the
    /// selection, or the notice.
    fn refresh_step_banner(&mut self) {
        self.banner = step_banner(self);
        self.step_generation += 1;
    }

    /// The agency overlay's rebuild generation, for the scene's sync key.
    pub const fn step_generation(&self) -> u32 {
        self.step_generation
    }

    /// Generates the current wave's encounter and starts the battle,
    /// unstepped: the strike phase drives it exchange by exchange.
    ///
    /// Both settings step the battle (design decision 1, `combat-agency`):
    /// no round resolves here. With autobattling on the later rounds drive
    /// themselves at each boundary; with it off each waits for the player's
    /// between-round actions.
    fn begin_battle(&mut self) {
        self.stage = run::stage_at(self.wave_index);
        self.pre_signature = self.run.stats.signature();
        // Each fight is seeded from the run seed and the wave index
        // (design D2/D11, `combat-rng`), the same derivation the text POC
        // uses, so a run's chance outcomes replay the same arc.
        let battle = Battle::new_with_seed(
            run::player_combatant(&self.run),
            self.stage.foes.clone(),
            battle_seed(run::RUN_SEED, self.wave_index),
        );
        self.step_outcome = RoundOutcome::Ongoing;
        self.belt_selected = 0;
        // The pack selection rides the battle, not the pause: the pack is
        // stable within a fight, but manage-phase swapping between fights
        // changes it, so a fresh battle starts the fire selection at zero.
        self.pack_selected = 0;
        self.pending_pause = false;
        self.step_notice.clear();
        self.log.clear();
        self.banner.clear();
        // A fresh fight never opens mid-flash: clear any strike flash the
        // previous one left live (task 6.3).
        self.strike_flash = 0.0;
        self.struck = None;
        self.battle = Some(battle);
        self.views_generation += 1;
        self.phase = Phase::RoundHeader;
        self.clock = ROUND_HEADER_SECS;
    }

    /// Shows the round header line and starts stepping the round's
    /// exchanges.
    fn begin_round(&mut self) {
        // The header announces the round the battle is about to open: the
        // core bumps its round counter when the first step opens the round,
        // so the announced number is one past the rounds resolved so far.
        if let Some(battle) = &self.battle {
            self.push_log(round_header_line(battle));
        }
        self.phase = Phase::Strike;
        self.clock = STRIKE_SECS;
    }

    /// Advances the battle by one exchange per clock tick, logging the step
    /// event's line and letting the scene read the live result (design
    /// decision 5, `incremental-battle-stepping`). The round's close hands
    /// the lifecycle line and the round-end pause to the phase machine.
    fn step_battle(&mut self) {
        let Some(outcome) = self.battle.as_mut().map(Battle::step) else {
            // Unreachable today — the strike phase only runs with a battle
            // loaded — but ending the round as a stalemate keeps the machine
            // from hanging should the invariant ever break.
            self.step_outcome = RoundOutcome::Stalemate;
            self.phase = Phase::RoundEnd;
            self.clock = ROUND_END_SECS;
            return;
        };
        match outcome {
            StepOutcome::Exchange(event) => {
                // A strike event tints the combatant it landed on while the
                // flash is live (task 6.3); poison ticks are strike events
                // too, so they flash the poisoned combatant as well.
                if let StepEvent::Strike(strike) = &event {
                    self.set_strike_flash(&strike.target);
                }
                self.push_log(step_line(&event));
                self.clock = STRIKE_SECS;
            }
            StepOutcome::RoundComplete(outcome) => {
                self.step_outcome = outcome;
                // The round's lifecycle line, from the live state the
                // round's close just ticked.
                if let Some(battle) = &self.battle
                    && battle.player.state != UniquenessState::Blank
                {
                    self.push_log(format!("state: {:?}", battle.player.state));
                }
                self.phase = Phase::RoundEnd;
                self.clock = ROUND_END_SECS;
            }
        }
    }

    /// Records the strike flash on the combatant the strike landed on (task
    /// 6.3, design decision 7): the flash timer lives here and decays with
    /// `Res<Time>` in [`advance_playback`]. A strike on the player is named
    /// [`PLAYER_SOURCE`]; an enemy's target is its formation name.
    fn set_strike_flash(&mut self, target: &str) {
        self.struck = if target == PLAYER_SOURCE {
            Some(Struck::Player)
        } else {
            self.battle
                .as_ref()
                .and_then(|battle| battle.enemies.iter().find(|foe| foe.entry.name == target))
                .map(|foe| Struck::Foe(foe.id))
        };
        self.strike_flash = STRIKE_FLASH_SECS;
    }

    /// Moves to the next round, or to the battle result once the fight ends.
    ///
    /// The battle continues only while the last resolved round left it
    /// standing (design decision 1, `combat-agency`): the next round opens
    /// now — automatically with autobattling on, or after the player's
    /// between-round actions when it is off, and at a pause the player armed
    /// (design decision 4a).
    fn close_round(&mut self) {
        if self.step_outcome == RoundOutcome::Ongoing {
            if !self.run.autobattle || self.pending_pause {
                self.pending_pause = false;
                self.enter_step_wait();
                return;
            }
            self.begin_next_round();
            return;
        }
        // The battle is decided: fold the essence in — the stepping only
        // just finished — and show the result.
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

    /// Moves to the battle's next round header (design decision 1,
    /// `combat-agency`). The strike phase's steps open and drive the round
    /// itself; the player's designation and queued potion are already on the
    /// battle, so the round that opens is the one they color.
    const fn begin_next_round(&mut self) {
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
        // The fight is over: a live flash dies with it, so nothing outside a
        // battle ever flashes (task 6.3).
        self.strike_flash = 0.0;
        self.struck = None;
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
        self.offers = run::offers_for(&self.run, self.wave_index);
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

    /// Whether a battle is loaded and its visuals should exist.
    pub const fn has_battle(&self) -> bool {
        self.battle.is_some()
    }

    /// The live battle the strike phase steps, for the scene's direct reads
    /// of the combatants (design decision 5, `incremental-battle-stepping`).
    pub const fn battle(&self) -> Option<&Battle> {
        self.battle.as_ref()
    }

    /// The struck combatant and the flash's remaining seconds while the
    /// strike flash is live, for the scene's end-of-chain tint (task 6.3,
    /// design decision 7: the timer lives in playback).
    pub fn strike_flash(&self) -> Option<(Struck, f32)> {
        match self.struck {
            Some(struck) if self.strike_flash > 0.0 => Some((struck, self.strike_flash)),
            _ => None,
        }
    }

    /// The manage phase's focused list, for the doll overlay's highlights.
    pub const fn manage_focus(&self) -> ManageFocus {
        self.manage_focus
    }

    /// The manage phase's selection within the focused list.
    pub const fn manage_selected(&self) -> usize {
        self.manage_selected
    }

    /// The manage phase's last action or rejection notice.
    pub fn manage_notice(&self) -> &str {
        &self.manage_notice
    }

    /// The carried run state, for the doll overlay's doll, pack, and belt.
    pub const fn run(&self) -> &Run {
        &self.run
    }

    /// The top panel's title line: the wave number and the stage's name.
    pub fn wave_title(&self) -> String {
        format!("Wave {} — {}", self.wave_index, self.stage.name)
    }

    /// The left panel's always-live readout: the attacks the player brings,
    /// per-type resistances, the energy signature, and every equipped item
    /// with the numbers it contributes. In battle it reads the live
    /// combatant; out of combat it folds the run's loadout the same way
    /// [`Battle::new`] does, so the panel is faithful in both.
    #[allow(
        clippy::too_many_lines,
        reason = "one cohesive panel renderer; the attack, resistance, energy, and equipment sections are a single readout and splitting them would scatter the line-building"
    )]
    pub fn stats_panel(&self) -> String {
        let (attacks, resistances, stats) = self.battle.as_ref().map_or_else(
            || {
                let mut attacks = vec![Attack {
                    damage_type: DamageType::Physical,
                    potency: run::BASE_POTENCY,
                }];
                attacks.extend(items::granted_attacks(
                    self.run.items.iter().chain(&self.run.pack),
                ));
                let mut resistances = Resistances::neutral();
                items::apply_resistance(
                    self.run.items.iter().chain(&self.run.pack),
                    &mut resistances,
                );
                catalog::apply_set_resistance(&self.run.items, &mut resistances);
                (attacks, resistances, self.run.stats)
            },
            |battle| {
                let mut attacks = battle.player.combatant.attacks.clone();
                attacks.extend(items::granted_attacks(
                    battle.player.items.iter().chain(&battle.player.pack),
                ));
                (
                    attacks,
                    battle.player.combatant.resistances,
                    battle.player.stats,
                )
            },
        );
        let mut lines = vec![String::from("ATTACKS")];
        lines.extend(
            attacks
                .iter()
                .map(|attack| format!("  {} {}", type_abbr(attack.damage_type), attack.potency)),
        );
        lines.push(String::from("RESISTANCES"));
        lines.push(format!(
            "  phys {} · sol {}",
            response_text(resistances.response(DamageType::Physical)),
            response_text(resistances.response(DamageType::Solar)),
        ));
        lines.push(format!(
            "  lun {} · poi {}",
            response_text(resistances.response(DamageType::Lunar)),
            response_text(resistances.response(DamageType::Poison)),
        ));
        lines.push(String::from("ENERGY"));
        lines.push(format!(
            "  solar {} · lunar {} · stability {}",
            stats.solar, stats.lunar, stats.stability
        ));
        lines.push(String::from("EQUIPMENT"));
        if self.run.items.is_empty() {
            lines.push(String::from("  (none)"));
        } else {
            for item in &self.run.items {
                lines.push(format!(
                    "  {} — {}",
                    item_identity(item),
                    contribution_text(item)
                ));
            }
        }
        lines.join("\n")
    }
}

/// The damage type's three-letter abbreviation for the panel.
const fn type_abbr(damage_type: DamageType) -> &'static str {
    match damage_type {
        DamageType::Physical => "PHY",
        DamageType::Solar => "SOL",
        DamageType::Lunar => "LUN",
        DamageType::Poison => "POI",
    }
}

/// A resistance's panel text: a positive flat resistance reads as damage
/// taken minus the amount, a negative one (a vulnerability) as damage taken
/// plus its magnitude, immunity as itself, and a neutral zero as an em dash.
fn response_text(response: DamageResponse) -> String {
    match response {
        DamageResponse::Immune => String::from("immune"),
        DamageResponse::Resistant(reduction) if reduction > 0 => format!("-{reduction}"),
        DamageResponse::Resistant(reduction) if reduction < 0 => format!("+{}", -reduction),
        DamageResponse::Resistant(_) => String::from("—"),
    }
}

/// An item's panel identity: its slot (or "carried") and archetype.
fn item_identity(item: &Item) -> String {
    let slot = item
        .slot
        .map_or_else(|| String::from("carried"), |slot| slot.to_string());
    format!("{slot} {}", format!("{:?}", item.archetype).to_lowercase())
}

/// The numbers one equipped item contributes: its potency per-mille, granted
/// attacks, resistance bonuses, shield rebuilds, poison and purification
/// effects, stability lever, and essence modifier — or a note that it has no
/// combat effect.
fn contribution_text(item: &Item) -> String {
    let mut parts: Vec<String> = Vec::new();
    for effect in &item.effects {
        match effect.kind {
            EffectKind::Potency(potency) => parts.push(format!("pot +{potency}‰")),
            EffectKind::GrantAttack(attack) => parts.push(format!(
                "grants {} {}",
                type_abbr(attack.damage_type),
                attack.potency
            )),
            EffectKind::Resistance {
                amount,
                damage_type,
            } => parts.push(format!("{} res +{amount}", type_abbr(damage_type))),
            EffectKind::RebuildShield { amount, which } => {
                let kind = match which {
                    ShieldKind::Magical => "MAG",
                    ShieldKind::Physical => "PHY",
                };
                parts.push(format!("rebuilds {kind} +{amount}"));
            }
            EffectKind::ApplyPoison(_) => parts.push(String::from("poisons")),
            EffectKind::Purify => parts.push(String::from("purifies")),
            EffectKind::Stability(amount) => parts.push(format!("stability {amount:+}")),
            // The chance batch (`combat-rng`, design D9): passive folds
            // into the combatant's profile, listed like the other grants.
            EffectKind::CounterChance(amount) => parts.push(format!("counter +{amount}‰")),
            EffectKind::CritChance(amount) => parts.push(format!("crit chance +{amount}‰")),
            EffectKind::CritDamage(amount) => parts.push(format!("crit damage +{amount}‰")),
            EffectKind::Dodge(amount) => parts.push(format!("dodge +{amount}‰")),
            EffectKind::Luck(amount) => parts.push(format!("luck +{amount}‰")),
            EffectKind::StunChance(amount) => parts.push(format!("stun chance +{amount}‰")),
        }
    }
    if item.energy_modifier != 0 {
        parts.push(format!("essence {:+}%", item.energy_modifier));
    }
    if parts.is_empty() {
        return String::from("no combat effect");
    }
    parts.join(" · ")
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

/// One round's header line, read from the live battle: the round about to
/// open (`battle.round` counts the rounds resolved so far), the player's
/// standing pools and signature, and the formation's size.
fn round_header_line(battle: &Battle) -> String {
    format!(
        "round {} · you {}hp [phys {} · mag {}] · sig {} · {} foe(s) left",
        battle.round + 1,
        battle.player.combatant.health.current,
        battle.player.combatant.physical_shield.current,
        battle.player.combatant.magical_shield.current,
        battle.player.stats.signature(),
        battle.enemies.len(),
    )
}

/// One exchange's log line, from the step event the core recorded (design
/// decision 3, `incremental-battle-stepping`). The chance exchanges
/// (`combat-rng`, design D13) name their actors like every other line.
fn step_line(event: &StepEvent) -> String {
    match event {
        StepEvent::AutoDrink(drink) => {
            format!("you drink a healing potion — +{} health", drink.restored)
        }
        StepEvent::Dodge(dodge) => format!(
            "{} dodges {} — the strike is nullified",
            label_name(&dodge.attacker),
            label_name(&dodge.victim)
        ),
        StepEvent::ItemTrigger(trigger) => trigger_line(trigger),
        StepEvent::QueuedDrink(drink) => {
            let definition = potions::potion_definition(drink.potion);
            if drink.restored > 0 {
                format!(
                    "you drink a {} — +{} health",
                    definition.name, drink.restored
                )
            } else {
                format!("you drink a {}", definition.name)
            }
        }
        StepEvent::Strike(strike) => strike_line(strike),
        StepEvent::Stun(stun) => format!(
            "{} is stunned — it holds its next attack",
            label_name(&stun.target)
        ),
    }
}

/// One strike's log line: who struck, what it carried, and — the per-hit
/// identity the trace now records — whom it landed on, labeling the
/// player's own as "You" and marking the crits (`combat-rng`, design D5).
fn strike_line(strike: &Strike) -> String {
    let who = label_name(&strike.source);
    let target = label_name(&strike.target);
    let crit = if strike.crit { " — crit!" } else { "" };
    format!(
        "{who:<7} {:<8} power {:>2} -> shield {:>2} · health {:>2} on {target}{crit}",
        format!("{:?}", strike.damage_type).to_lowercase(),
        strike.damage.power,
        strike.damage.shield,
        strike.damage.health,
    )
}

/// A combatant name for the log, labeling the player's own as "You".
fn label_name(name: &str) -> &str {
    if name == PLAYER_SOURCE { "You" } else { name }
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
