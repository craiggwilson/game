//! Round-based combat over plain data.
//!
//! This is the primary combat model: one player against a formation of N
//! enemies, resolved in rounds until one side is gone. Every function here
//! is a pure function over plain data so a whole battle can be unit-tested
//! without a running app; the thin ECS wrapper lives in [`crate::systems`].
//!
//! The instant [`crate::combat::resolve_combat`] stays available as a
//! single-clash primitive. A 1v1 with no shields is the degenerate case of
//! this model.
//!
//! All modifiers are exact integer per-mille math (see [`crate::balance`]),
//! so the same inputs always produce the same round-by-round outcome.

use bevy::ecs::component::Component;

use crate::balance;
use crate::catalog;
use crate::combat::{self, Reward};
use crate::components::{Health, Item, UniquenessState};
use crate::itemization;
use crate::items::{self, EffectKind, ItemEffect, ShieldKind};
use crate::potions::{self, Potion, PotionBelt, PotionId};
use crate::reward::{self, InnateAbility};
use crate::rng::Rng;
use crate::rules::{self, CharacterStats};

/// How the player is named in a [`RoundLog`]'s strikes.
const PLAYER_NAME: &str = "player";

/// How an attack is classified.
///
/// The type picks which defensive layer the attack lands on: physical takes
/// the physical shield, solar and lunar take the magical shield, and poison
/// bypasses both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageType {
    /// Elemental damage driven by the lunar half of the signature.
    Lunar,
    /// Weapon and body damage that takes the physical shield.
    Physical,
    /// Corrosive damage that bypasses both shields.
    Poison,
    /// Elemental damage driven by the solar half of the signature.
    Solar,
}

/// How a combatant answers damage of one type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageResponse {
    /// Takes damage of this type adjusted by a flat amount: a positive value
    /// is a resistance that removes that much up front, and a negative value
    /// is a vulnerability that amplifies the hit by its magnitude.
    Resistant(i32),
    /// Takes no damage of this type at all.
    Immune,
}

impl DamageResponse {
    /// How much power this response removes from an incoming hit, never more
    /// than the hit carried. A vulnerability (a negative
    /// [`DamageResponse::Resistant`])
    /// removes a negative amount — that is, it amplifies the hit. Note this
    /// also means a zero-power hit against a vulnerability lands as the
    /// vulnerability's magnitude; real attacks always carry potency, so this
    /// edge never fires in play.
    #[must_use]
    pub fn reduces(&self, power: i32) -> i32 {
        let carried = power.max(0);
        match self {
            Self::Immune => carried,
            Self::Resistant(reduction) => (*reduction).min(carried),
        }
    }
}

/// What one attack did to its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamageReport {
    /// Health the target actually lost, after the zero floor.
    pub health: i32,
    /// Power the target's matching shield absorbed; zero for poison, which
    /// lands on Health directly.
    pub shield: i32,
    /// Power that reached the target once resistance and immunity were
    /// applied.
    pub power: i32,
}

/// Per-type resistance and immunity profile.
///
/// A loadout can carry attacks of more than one type, so a combatant that
/// is immune or resistant to one is still beatable with another.
#[derive(Debug, Clone, Copy)]
pub struct Resistances {
    /// Response to lunar damage.
    pub lunar: DamageResponse,
    /// Response to physical damage.
    pub physical: DamageResponse,
    /// Response to poison.
    pub poison: DamageResponse,
    /// Response to solar damage.
    pub solar: DamageResponse,
}

impl Default for Resistances {
    fn default() -> Self {
        Self::neutral()
    }
}

impl Resistances {
    /// The response to one damage type.
    #[must_use]
    pub const fn response(&self, damage_type: DamageType) -> DamageResponse {
        match damage_type {
            DamageType::Lunar => self.lunar,
            DamageType::Physical => self.physical,
            DamageType::Poison => self.poison,
            DamageType::Solar => self.solar,
        }
    }

    /// A profile that resists nothing and is immune to nothing.
    #[must_use]
    pub const fn neutral() -> Self {
        let none = DamageResponse::Resistant(balance::DEFAULT_RESISTANCE);
        Self {
            lunar: none,
            physical: none,
            poison: none,
            solar: none,
        }
    }
}

/// A combatant's chance profile: the combat knobs the loadout grants, in
/// per-mille (`combat-rng`, design D3).
///
/// The player's folds from the items it carries — equipped and packed alike,
/// the same fold resistances take (see [`crate::items::apply_chances`]);
/// every enemy copies the formation's fixed base profile
/// ([`balance::ENEMY_CHANCES`]), the same at every wave. The slots roll on
/// the battle's seeded stream in the fixed order the round model pins
/// (design D4): the defender's dodge per incoming strike, the attacker's
/// crit per physical strike, the attacker's stun per landed strike, and the
/// defender's counter per landed incoming strike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Chances {
    /// Per-mille chance a landed incoming strike draws a counterattack.
    pub counter_chance: i32,
    /// Per-mille chance a physical strike crits.
    pub crit_chance: i32,
    /// Per-mille bonus added to 1000 on a crit, capped by
    /// [`balance::MAX_CRIT_DAMAGE_PERMILLES`].
    pub crit_damage: i32,
    /// Per-mille chance an incoming strike is nullified.
    pub dodge: i32,
    /// Per-mille luck feeding the run layer's offer generation.
    pub luck: i32,
    /// Per-mille chance a landed strike stuns its target.
    pub stun_chance: i32,
}

/// A depletable defensive layer that absorbs damage before Health.
///
/// Shields never recover on their own; putting one back is an item or
/// ability effect (see [`Shield::rebuild`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shield {
    /// Shield points remaining, never below zero.
    pub current: i32,
    /// Most shield points this combatant can hold.
    pub max: i32,
}

impl Shield {
    /// Creates a shield holding its full `max`.
    #[must_use]
    pub const fn new(max: i32) -> Self {
        Self { current: max, max }
    }

    /// Restores `amount` shield points, up to the shield's maximum, and
    /// returns how much was actually restored.
    ///
    /// This is the rebuild hook items and abilities will use; the specific
    /// rebuild mechanics are deferred to the items phase.
    #[must_use]
    pub fn rebuild(&mut self, amount: i32) -> i32 {
        let standing = self.current;
        self.current = (standing + amount).min(self.max);
        self.current - standing
    }
}

/// An active poison status.
///
/// Poison ticks Health every round, ignoring both shields, until its rounds
/// run out or a cleansing effect removes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoisonStatus {
    /// Health removed per round, before the target's poison resistance.
    pub damage_per_tick: i32,
    /// Rounds still to tick, counting the round the status was applied in.
    pub rounds: u32,
}

/// One typed attack in a combatant's loadout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attack {
    /// What kind of damage this attack deals.
    pub damage_type: DamageType,
    /// Raw offensive power of this attack, before the energy factor.
    pub potency: i32,
}

/// The live battle state of one combatant.
///
/// Both sides of a battle share this shape so the resolution functions stay
/// side-agnostic. The player layers energy and lifecycle state on top (see
/// [`PlayerCombatant`]); enemies strike with the raw potencies in their stat
/// table entry.
///
/// This is also an ECS component: the battle systems drive the round loop
/// over it directly, with no read-back glue that could drift from the pure
/// model. It cannot be `Copy` because a loadout is a `Vec`.
#[derive(Component, Debug, Clone)]
pub struct BattleCombatant {
    /// Every attack this combatant brings, all of which fire each round in
    /// this order.
    pub attacks: Vec<Attack>,
    /// The combatant's chance profile: crit, dodge, stun, counter, and
    /// luck (design D3, `combat-rng`).
    pub chances: Chances,
    /// Health: the resource both sides whittle down.
    pub health: Health,
    /// Absorbs solar and lunar damage before Health. Physical damage and
    /// poison bypass it.
    pub magical_shield: Shield,
    /// Absorbs physical damage before Health. Solar and lunar take the
    /// magical shield instead; poison bypasses both.
    pub physical_shield: Shield,
    /// Poison currently afflicting this combatant.
    pub poison: Option<PoisonStatus>,
    /// Per-type resistance and immunity.
    pub resistances: Resistances,
    /// Stunned since the last attack phase (design D6, `combat-rng`): the
    /// next attack phase — the enemy phase for an enemy, the volley for the
    /// player — skips and consumes the flag. A stun blocks only the attack
    /// phase: poison ticks, item effects, auto-drink, and essence on defeat
    /// are untouched.
    pub stunned: bool,
}

impl BattleCombatant {
    /// Lands one attack of `damage_type` and `power` on this combatant.
    ///
    /// Resistance and immunity are applied once, up front, so they mitigate
    /// whatever the damage would hit — the matching shield, Health once that
    /// shield is broken, or a poison tick. Physical takes the physical
    /// shield, solar and lunar the magical one, with overflow past a broken
    /// shield carrying into Health; poison bypasses both and lands on Health
    /// directly.
    pub fn apply_damage(&mut self, damage_type: DamageType, power: i32) -> DamageReport {
        let reached = power - self.resistances.response(damage_type).reduces(power);
        if reached <= 0 {
            return DamageReport {
                health: 0,
                shield: 0,
                power: 0,
            };
        }
        // Poison bypasses both shields and lands on Health directly.
        if damage_type == DamageType::Poison {
            return DamageReport {
                health: lose_health(self, reached),
                shield: 0,
                power: reached,
            };
        }
        let physical = matches!(damage_type, DamageType::Physical);
        let standing = if physical {
            self.physical_shield.current
        } else {
            self.magical_shield.current
        };
        let absorbed = standing.min(reached);
        if physical {
            self.physical_shield.current = standing - absorbed;
        } else {
            self.magical_shield.current = standing - absorbed;
        }
        DamageReport {
            health: lose_health(self, reached - absorbed),
            shield: absorbed,
            power: reached,
        }
    }

    /// Afflicts this combatant with `poison`.
    ///
    /// Reapplying never weakens a status already running: the stronger tick
    /// and the longer duration win.
    pub fn apply_poison(&mut self, poison: PoisonStatus) {
        let strongest = self.poison.map_or(poison, |active| PoisonStatus {
            damage_per_tick: active.damage_per_tick.max(poison.damage_per_tick),
            rounds: active.rounds.max(poison.rounds),
        });
        self.poison = Some(strongest);
    }

    /// Removes an active poison status, as a cleansing effect would.
    #[must_use]
    pub const fn cleanse(&mut self) -> Option<PoisonStatus> {
        self.poison.take()
    }

    /// Creates a combatant from its stat block, unresisted to every damage
    /// type and carrying a single [`DamageType::Physical`] attack.
    ///
    /// Callers that need an elemental or poison attack, a wider loadout, or a
    /// resistance profile, set those fields on the result.
    #[must_use]
    pub fn new(health: i32, magical_shield: i32, physical_shield: i32, potency: i32) -> Self {
        Self {
            attacks: vec![Attack {
                damage_type: DamageType::Physical,
                potency,
            }],
            chances: Chances::default(),
            health: Health::new(health),
            magical_shield: Shield::new(magical_shield),
            physical_shield: Shield::new(physical_shield),
            poison: None,
            resistances: Resistances::neutral(),
            stunned: false,
        }
    }

    /// Ticks the poison on this combatant, spending one round of it and
    /// removing the status once it runs out.
    ///
    /// Poison damage lands on Health regardless of either shield, though the
    /// combatant's poison resistance still applies. Returns `None` when there
    /// was nothing to tick.
    pub fn tick_poison(&mut self) -> Option<DamageReport> {
        let status = self.poison?;
        self.poison = match status.rounds.checked_sub(1) {
            Some(0) | None => None,
            Some(remaining) => Some(PoisonStatus {
                damage_per_tick: status.damage_per_tick,
                rounds: remaining,
            }),
        };
        Some(self.apply_damage(DamageType::Poison, status.damage_per_tick))
    }
}

/// A stat table entry defining one enemy.
///
/// Formations are built from these entries, so enemy content is a data
/// problem: a new enemy is a table row, not code.
#[derive(Debug, Clone)]
pub struct EnemyEntry {
    /// Every attack this enemy brings, all of which fire each round in this
    /// order.
    pub attacks: Vec<Attack>,
    /// Essence granted to the player the instant this enemy is defeated.
    pub essence: Reward,
    /// Health this enemy starts with.
    pub health: i32,
    /// Innate ability this enemy brings to the fight, currently only a
    /// poison it applies to whatever it strikes.
    ///
    /// The player never gains poison innately; theirs comes from an item or
    /// ability.
    pub innate_poison: Option<PoisonStatus>,
    /// Magical shield this enemy starts with.
    pub magical_shield: i32,
    /// Human-readable name, used by the trace and the simulation harness.
    pub name: &'static str,
    /// Physical shield this enemy starts with.
    pub physical_shield: i32,
    /// Per-type resistance and immunity.
    pub resistances: Resistances,
}

impl EnemyEntry {
    /// Creates an enemy from its stat table row.
    ///
    /// The loadout defaults to a single [`DamageType::Physical`] attack, and
    /// essence and resistances take theirs; set them on the returned entry
    /// when the table needs something unusual.
    #[must_use]
    pub fn new(name: &'static str, health: i32, potency: i32) -> Self {
        Self {
            attacks: vec![Attack {
                damage_type: DamageType::Physical,
                potency,
            }],
            essence: balance::DEFAULT_ENEMY_ESSENCE,
            health,
            innate_poison: None,
            magical_shield: balance::BATTLE_START_MAGICAL_SHIELD,
            name,
            physical_shield: balance::BATTLE_START_PHYSICAL_SHIELD,
            resistances: Resistances::neutral(),
        }
    }

    /// The live battle state this entry starts a fight with.
    #[must_use]
    pub fn combatant(&self) -> BattleCombatant {
        BattleCombatant {
            attacks: self.attacks.clone(),
            chances: Chances::default(),
            health: Health::new(self.health),
            magical_shield: Shield::new(self.magical_shield),
            physical_shield: Shield::new(self.physical_shield),
            poison: None,
            resistances: self.resistances,
            stunned: false,
        }
    }
}

/// A formation member: its stat table entry plus its live battle state.
///
/// The entry travels alongside the live state so a defeated enemy still
/// knows what it drops, and the essence can be granted at the moment of
/// defeat rather than lumped at victory.
#[derive(Debug, Clone)]
pub struct Enemy {
    /// Live battle state.
    pub combatant: BattleCombatant,
    /// The stat table entry this enemy was built from.
    pub entry: EnemyEntry,
    /// Stable identity assigned from the entry's position at battle
    /// construction (design decision 2, `combat-agency`): the fallen
    /// partition shifts positions, so a designation refers to this id
    /// rather than to a position that moves under a kill.
    pub id: usize,
}

/// The player side of a battle: a combatant plus the state that ticks once
/// per round.
#[derive(Debug, Clone)]
pub struct PlayerCombatant {
    /// The autobattle setting: gates the auto-drink policy (design decision
    /// 6, `active-potion-use`). Combat stays fully automatic either way; the
    /// flag is the seam the deferred human-agency layer hangs from.
    pub autobattle: bool,
    /// The player's body.
    pub combatant: BattleCombatant,
    /// Innate abilities granted at milestones: permanent grants that are not
    /// items — no weight, no condition, never degraded — whose potency folds
    /// into the same aggregation the items use (see [`crate::reward`]).
    pub innates: Vec<InnateAbility>,
    /// Items whose energy modifier scales the essence from each defeat, whose
    /// condition corruption degrades every round, and whose combat effects
    /// (see [`crate::items`]) shape the fight while equipped.
    pub items: Vec<Item>,
    /// Items carried in the backpack: their explicit effects fold into the
    /// same aggregation points as the equipped items' (potency, granted
    /// attacks, resistance, purify), but they contribute no loadout identity
    /// and never degrade — the pack is safe storage (design decision 4,
    /// `backpack`).
    pub pack: Vec<Item>,
    /// A potency buff readied before the fight (a potion drunk between
    /// waves): attack power for the rest of this battle, folded into the same
    /// additive per-mille path the item bonuses use, with no round decay
    /// (design decision 3, `active-potion-use`). Zero when none is readied;
    /// it dies with the battle.
    pub potency_buff: i32,
    /// The potion belt carried into the fight: consumables the autobattle
    /// policy may drink (design decision 2, `active-potion-use`). Potions
    /// occupy no slot and never enter the aura fold.
    pub potions: PotionBelt,
    /// Energy and stability driving the energy factor.
    pub stats: CharacterStats,
    /// Lifecycle state; corruption and transformation modify potency.
    pub state: UniquenessState,
}

/// A round-based battle in progress: one player against a formation.
#[derive(Debug, Clone)]
pub struct Battle {
    /// The enemy id the player has designated as their volley's target,
    /// absent by default and absent again once the designated enemy falls
    /// (design decision 2, `combat-agency`).
    pub designated_target: Option<usize>,
    /// Enemies still standing, frontmost first.
    pub enemies: Vec<Enemy>,
    /// Whether the battle has ended by retreat (design decision 4,
    /// `retreat`): a retreated battle resolves no further rounds and its
    /// trace ends mid-fight. Always false until [`Battle::retreat`] ends it —
    /// resolution never sets it.
    pub ended: bool,
    /// The player.
    pub player: PlayerCombatant,
    /// The one queue slot (design decision 4a, `combat-agency`): a potion
    /// queued between rounds, consumed and applied at the start of the
    /// character's next turn.
    pub queued_potion: Option<Potion>,
    /// The battle's seeded chance stream (`combat-rng`, design D2): every
    /// chance roll draws from it in the round's fixed order, so the same
    /// seed and inputs replay the same trace.
    rng: Rng,
    /// Rounds resolved so far.
    pub round: u32,
    /// The step machine's state for the round in progress, absent between
    /// rounds and after [`Battle::new`]: the next [`Battle::step`] opens the
    /// round (design decision 1, `incremental-battle-stepping`).
    stepping: Option<Stepping>,
    /// One entry per resolved round, in order, for the simulation harness
    /// and a future presentation layer.
    pub trace: Vec<RoundLog>,
}

impl Battle {
    /// Starts a battle between `player` and a formation built from `entries`,
    /// on the canonical default seed `0` (design D2, `combat-rng`): existing
    /// callers keep their signature, and the seed is the documented knob a
    /// run layer varies per fight via [`Battle::new_with_seed`].
    #[must_use]
    pub fn new(player: PlayerCombatant, entries: Vec<EnemyEntry>) -> Self {
        Self::new_with_seed(player, entries, 0)
    }

    /// Starts a battle between `player` and a formation built from `entries`,
    /// seeding the battle's chance stream from `seed`.
    ///
    /// The formation keeps the order it was given in; the first entry is
    /// the frontmost enemy. Each enemy takes its entry's position as its
    /// stable [`Enemy::id`]. The player's equipped items shape the fight
    /// before the first round: item resistance bonuses and the completed
    /// sets' resistance bonuses are folded into the profile the mitigation
    /// math already reads, and the carried items' chance effects fold into
    /// the player's [`Chances`] profile — equipped and packed alike, the
    /// same fold resistances take — while every enemy copies the formation's
    /// fixed [`balance::ENEMY_CHANCES`] base profile. Granted attacks and
    /// potency are folded in where the volley is built, since both depend on
    /// the loadout rather than on the profile.
    #[must_use]
    pub fn new_with_seed(mut player: PlayerCombatant, entries: Vec<EnemyEntry>, seed: u64) -> Self {
        items::apply_resistance(
            player.items.iter().chain(&player.pack),
            &mut player.combatant.resistances,
        );
        items::apply_chances(
            player.items.iter().chain(&player.pack),
            &mut player.combatant.chances,
        );
        // Set completion counts equipped members only (design decision 6,
        // `item-sets`), so the pack stays out of this fold.
        catalog::apply_set_resistance(&player.items, &mut player.combatant.resistances);
        Self {
            designated_target: None,
            enemies: entries
                .into_iter()
                .enumerate()
                .map(|(id, entry)| {
                    let mut combatant = entry.combatant();
                    // Every enemy carries the formation's fixed base chance
                    // profile (design D3): wave generation stays a pure
                    // function of the wave index.
                    combatant.chances = balance::ENEMY_CHANCES;
                    Enemy {
                        combatant,
                        entry,
                        id,
                    }
                })
                .collect(),
            ended: false,
            player,
            queued_potion: None,
            rng: Rng::new(seed),
            round: 0,
            stepping: None,
            trace: Vec::new(),
        }
    }

    /// Clears the designation, returning targeting to the frontmost-first
    /// auto rule.
    pub const fn clear_designation(&mut self) {
        self.designated_target = None;
    }

    /// Designates the enemy with `id` as the target of the player's volley
    /// (design decision 2, `combat-agency`). The designation persists across
    /// rounds until the designated enemy falls, which clears it to the auto
    /// rule.
    pub const fn designate(&mut self, id: usize) {
        self.designated_target = Some(id);
    }

    /// Drinks the belt potion at `index` between rounds (design decision 3,
    /// `combat-agency`), consuming it and applying its effect to the battle
    /// state now: healing restores Health capped at its maximum, purifying
    /// cleanses the corrupted state, and the potency buff colors the rest of
    /// this battle. Reports whether a potion was there to drink.
    pub fn drink(&mut self, index: usize) -> bool {
        let Some(potion) = self.player.potions.get(index).copied() else {
            return false;
        };
        potions::consume(&mut self.player.potions, index);
        apply_potion(&mut self.player, potion);
        true
    }

    /// Queues the belt potion at `index` for the start of the character's
    /// next turn (design decision 4a, `combat-agency`): the potion is
    /// consumed from the belt now and the round loop applies it just before
    /// the next strike phase. The single slot refuses a second queue while
    /// one is pending, leaving the belt and the existing queue unchanged.
    /// Reports whether the potion was queued.
    pub fn queue_potion(&mut self, index: usize) -> bool {
        if self.queued_potion.is_some() {
            return false;
        }
        let Some(potion) = self.player.potions.get(index).copied() else {
            return false;
        };
        potions::consume(&mut self.player.potions, index);
        self.queued_potion = Some(potion);
        true
    }

    /// Ends the battle as retreated (design decisions 1/4, `retreat`): the
    /// player withdrew between rounds, so the designation and the queued
    /// potion are dropped, the battle is marked ended — no further rounds
    /// resolve — and the trace stays as-is, ending mid-fight. Resolution
    /// never produces the retreat itself; the stepper reads [`Battle::ended`]
    /// and stops. The once-per-run bound is the run's to track (design
    /// decision 2), so the seam always accepts.
    pub const fn retreat(&mut self) {
        self.designated_target = None;
        self.queued_potion = None;
        self.ended = true;
    }

    /// Fires the triggered effect(s) of the pack item at `index` between
    /// rounds (design decisions 1/4, `active-trigger-use`): the effect
    /// applies to the battle state now, with the effect's own targeting — a
    /// poison application poisons the frontmost surviving enemy, and a
    /// shield rebuild restores the player's targeted shield toward its
    /// maximum. Reports whether a triggered effect was there to fire: false
    /// for a missing index or an item whose effects are all passive.
    /// Resolution never fires a pack trigger on its own — active use is an
    /// external action like designation and drinking, so determinism is
    /// preserved. The once-per-round bound is the between-round prompt's to
    /// enforce (design decision 2), so the seam always accepts.
    pub fn use_pack_item(&mut self, index: usize) -> bool {
        let Some(item) = self.player.pack.get(index) else {
            return false;
        };
        // The effect's condition does not gate active use: the player spends
        // the round's action to fire now, so a gated trigger fires on command
        // just as its ungated siblings do.
        let firing: Vec<ItemEffect> = item
            .effects
            .iter()
            .copied()
            .filter(|effect| effect.kind.is_triggered())
            .collect();
        if firing.is_empty() {
            return false;
        }
        // Copied out so the effects can be iterated while the player and the
        // formation are mutated underneath them.
        for effect in firing {
            apply_triggered_effect(self, effect);
        }
        true
    }

    /// Advances the battle by a single exchange — one poison tick, one
    /// triggered item effect, the queued potion, one volley attack, the
    /// auto-drink, one enemy attack, a dodge, or a stun application —
    /// applied to the live model in the round's exact phase order (design
    /// decision 1, `incremental-battle-stepping`).
    ///
    /// The round's phase script runs poison ticks, the equipped items'
    /// triggered effects, the queued potion's turn-start application, the
    /// player's volley, the autobattle's auto-drink (before the enemy phase,
    /// when the formation still stands), a counterattack from every survivor,
    /// and one energy and lifecycle tick — in that order. Each phase is a
    /// small helper that records at most one exchange and writes the next
    /// position; a position that records no exchange is advanced past within
    /// the same call, so every `Exchange` is a real recorded exchange. When
    /// the round closes the step returns `RoundComplete`, carrying the same
    /// [`RoundOutcome`] the per-round resolution reports; the caller pauses
    /// for between-round agency on `Ongoing` and stops on the terminal
    /// outcomes.
    ///
    /// [`Battle::resolve_round`] drives these steps to the round close and
    /// [`Battle::resolve`] the rounds to the battle's end, so stepping per
    /// exchange, per round, and resolving whole all produce the same trace
    /// and result.
    pub fn step(&mut self) -> StepOutcome {
        let mut stepping = self.stepping.take().unwrap_or_else(|| self.open_round());
        loop {
            // Take the position out so each phase helper can mutate the
            // battle and the accumulating log while it computes the next
            // position. The placeholder is never observed: every helper
            // overwrites it before the loop turns or returns.
            let position = std::mem::replace(&mut stepping.position, Position::Close);
            let event = match position {
                Position::Close => return self.close_round(stepping.log),
                Position::Poison { idx } => self.advance_poison(idx, &mut stepping),
                Position::Item { effects, next } => self.advance_item(effects, next, &mut stepping),
                Position::QueuedPotion => self.advance_queued_potion(&mut stepping),
                Position::Volley(plan) => self.advance_volley(plan, &mut stepping),
                Position::VolleyStun { plan, foe, target } => {
                    self.advance_volley_stun(plan, foe, target, &mut stepping)
                }
                Position::VolleyCounter { plan, foe, target } => {
                    self.advance_volley_counter(plan, foe, target, &mut stepping)
                }
                Position::AutoDrink => self.advance_auto_drink(&mut stepping),
                Position::Enemy { foe, strike } => self.advance_enemy(foe, strike, &mut stepping),
                Position::EnemyStun { foe, strike } => {
                    self.advance_enemy_stun(foe, strike, &mut stepping)
                }
                Position::EnemyCounter { foe, strike } => {
                    self.advance_enemy_counter(foe, strike, &mut stepping)
                }
            };
            if let Some(event) = event {
                self.stepping = Some(stepping);
                return StepOutcome::Exchange(event);
            }
        }
    }

    /// Closes the round: the energy and lifecycle tick — skipped for a dead
    /// player — the round-level snapshot, and the log push, then the outcome
    /// the round left the fight on. Consumes the round's accumulating log.
    fn close_round(&mut self, mut log: RoundLog) -> StepOutcome {
        let cleared = self.enemies.is_empty();
        let fallen = self.player.combatant.health.current <= 0;
        // A dead player does not get a state tick.
        if !fallen {
            tick_state(&mut self.player);
        }
        snapshot(self, &mut log);
        self.trace.push(log);
        let outcome = if cleared {
            RoundOutcome::Victory
        } else if fallen {
            RoundOutcome::Defeat
        } else if self.round >= balance::MAX_BATTLE_ROUNDS {
            RoundOutcome::Stalemate
        } else {
            RoundOutcome::Ongoing
        };
        StepOutcome::RoundComplete(outcome)
    }

    /// Advances the poison phase: ticks the poison on the combatant at `idx`
    /// — the player at `0`, an enemy at `1..=enemies.len()` — recording a
    /// strike when it lands. Once every combatant is ticked, the phase drops
    /// the fallen and hands off to the item phase. Writes the next position
    /// to `stepping` and returns the recorded exchange, if any.
    fn advance_poison(&mut self, idx: usize, stepping: &mut Stepping) -> Option<StepEvent> {
        if idx > self.enemies.len() {
            // The poison phase is spent: drop the fallen, then the item
            // phase snapshots its firing list.
            collect_the_fallen(self);
            stepping.position = self.item_position();
            return None;
        }
        stepping.position = Position::Poison { idx: idx + 1 };
        self.step_poison(idx, &mut stepping.log)
    }

    /// Advances the item phase: fires the `next`-th triggered effect whose
    /// condition holds, recording what it did. Once the list is spent, the
    /// phase hands off to the queued potion. Writes the next position to
    /// `stepping` and returns the recorded exchange, if any.
    fn advance_item(
        &mut self,
        effects: Vec<ItemEffect>,
        next: usize,
        stepping: &mut Stepping,
    ) -> Option<StepEvent> {
        let Some(effect) = effects.get(next).copied() else {
            // The item phase is spent.
            stepping.position = Position::QueuedPotion;
            return None;
        };
        stepping.position = Position::Item {
            effects,
            next: next + 1,
        };
        if let Some(trigger) = apply_triggered_effect(self, effect) {
            stepping.log.item_triggers.push(trigger.clone());
            return Some(StepEvent::ItemTrigger(trigger));
        }
        None
    }

    /// Advances the queued-potion phase: applies the queued potion at the
    /// start of the character's turn, or hands off to the volley when the
    /// slot is empty. A stunned player holds its volley (design D6,
    /// `combat-rng`): the skip consumes the stun, logs nothing, and hands
    /// off to what follows the volley. The volley's position is computed
    /// after the application so a readied potency buff colors that turn's
    /// volley. Writes the next position to `stepping` and returns the
    /// recorded exchange, if any.
    fn advance_queued_potion(&mut self, stepping: &mut Stepping) -> Option<StepEvent> {
        let Some(potion) = self.queued_potion.take() else {
            stepping.position = self.volley_entry();
            return None;
        };
        let drink = apply_potion(&mut self.player, potion);
        stepping.log.queued_drinks.push(drink);
        stepping.position = self.volley_entry();
        Some(StepEvent::QueuedDrink(drink))
    }

    /// The volley's entry position: the phase-entry snapshot of the
    /// effective loadout and the potency modifiers the volley reads — or,
    /// for a stunned player, the skip that consumes the stun and logs
    /// nothing (design D6, `combat-rng`): the absence of the volley plus
    /// the stun exchange is self-contained. A stun blocks only the attack
    /// phase; poison ticks, item effects, auto-drink, and the enemy
    /// phase's counter slots are untouched.
    fn volley_entry(&mut self) -> Position {
        if self.player.combatant.stunned {
            self.player.combatant.stunned = false;
            return self.after_volley();
        }
        self.volley_position()
    }

    /// Advances the volley: fires the plan's `next`-th attack at the
    /// designated — else frontmost — enemy, rolling the exchange's slots
    /// in the fixed order (design D4, `combat-rng`): the defender's dodge,
    /// then the attacker's crit on a physical strike. A nullified strike
    /// rolls nothing further; a landed strike hands its stun and counter
    /// rolls to the tail positions. When the plan is spent or the formation
    /// is gone, the phase hands off to what follows the volley. Writes the
    /// next position to `stepping` and returns the recorded exchange, if
    /// any.
    fn advance_volley(
        &mut self,
        mut plan: VolleyPlan,
        stepping: &mut Stepping,
    ) -> Option<StepEvent> {
        let Some(attack) = plan.attacks.get(plan.next).copied() else {
            // The volley is spent; the formation decides what follows.
            stepping.position = self.after_volley();
            return None;
        };
        let Some(target) = strike_target(self) else {
            // The formation is gone; the rest of the volley ends.
            stepping.position = self.after_volley();
            return None;
        };
        // The defender's dodge slot rolls first: a nullified strike deals
        // no damage and rolls nothing further.
        let (target_name, dodge_chance) = {
            // Bound before the draw so the foe borrow does not outlive it;
            // `strike_target` indexes the live formation, so the lookup
            // cannot miss, and the fallback keeps the volley resolvable
            // regardless.
            let Some(foe) = self.enemies.get(target) else {
                stepping.position = self.after_volley();
                return None;
            };
            (foe.entry.name.to_owned(), foe.combatant.chances.dodge)
        };
        if self.rng.roll(dodge_chance) {
            let dodge = Dodge {
                attacker: PLAYER_NAME.to_owned(),
                victim: target_name,
            };
            stepping.log.dodges.push(dodge.clone());
            plan.next += 1;
            stepping.position = self.after_volley_attack(plan);
            return Some(StepEvent::Dodge(dodge));
        }
        let (power, crit) = self.volley_power(&plan, attack);
        let damage = {
            let Some(foe) = self.enemies.get_mut(target) else {
                stepping.position = self.after_volley();
                return None;
            };
            foe.combatant.apply_damage(attack.damage_type, power)
        };
        // The foe borrow ended; re-check the formation after every attack so
        // a kill retargets the next one.
        let foe_id = self.enemies.get(target).map_or(0, |foe| foe.id);
        collect_the_fallen(self);
        let strike = Strike {
            damage,
            damage_type: attack.damage_type,
            crit,
            source: PLAYER_NAME.to_owned(),
            target: target_name,
        };
        stepping.log.strikes.push(strike.clone());
        plan.next += 1;
        stepping.position = if self.enemies.iter().any(|foe| foe.id == foe_id) {
            // The landed strike's tail: the stun roll, then the counter
            // roll. A fallen enemy is neither stunned nor counters.
            Position::VolleyStun {
                plan,
                foe: target,
                target: strike.target.clone(),
            }
        } else {
            self.after_volley_attack(plan)
        };
        Some(StepEvent::Strike(strike))
    }

    /// The volley attack's power with the attacker's crit slot rolled:
    /// physical strikes only scale — magic is magic, it hits and is blunted
    /// by resistance (design D5) — and the roll happens whatever the chance
    /// (design D4). Returns the power and whether the strike crit.
    fn volley_power(&mut self, plan: &VolleyPlan, attack: Attack) -> (i32, bool) {
        let power = combat::effective_power_with_item_bonus(
            attack.potency,
            &plan.stats,
            &plan.uniqueness,
            plan.item_bonus,
        );
        let crit = attack.damage_type == DamageType::Physical
            && self.rng.roll(self.player.combatant.chances.crit_chance);
        let power = if crit {
            scale_crit(power, self.player.combatant.chances.crit_damage)
        } else {
            power
        };
        (power, crit)
    }

    /// Advances a landed volley attack's stun roll: the attacker's stun
    /// slot (design D4, `combat-rng`) — the player's, the volley's
    /// author — marking the enemy at `foe` stunned and recording the
    /// exchange when it fires. The counter roll follows. Writes the next
    /// position to `stepping` and returns the recorded exchange, if any.
    fn advance_volley_stun(
        &mut self,
        plan: VolleyPlan,
        foe: usize,
        target: String,
        stepping: &mut Stepping,
    ) -> Option<StepEvent> {
        let stun_chance = self.player.combatant.chances.stun_chance;
        if self.rng.roll(stun_chance) {
            if let Some(foe) = self.enemies.get_mut(foe) {
                // Re-stunning refreshes the skip (design D6).
                foe.combatant.stunned = true;
            }
            let stun = Stun {
                target: target.clone(),
            };
            stepping.log.stuns.push(stun.clone());
            stepping.position = Position::VolleyCounter { plan, foe, target };
            return Some(StepEvent::Stun(stun));
        }
        stepping.position = Position::VolleyCounter { plan, foe, target };
        None
    }

    /// Advances a landed volley attack's counter roll: the defender's
    /// counter slot (design D4, `combat-rng`). On a fire, the enemy at
    /// `foe` immediately answers with its own attacking strike — mitigated
    /// and shielded like any hit, rolling nothing of its own (counters
    /// never chain, design D7). An enemy with no attacks counters with
    /// nothing. A counter that fells the player ends the volley: the rest
    /// of the plan does not fire and the round closes in Defeat. Writes
    /// the next position to `stepping` and returns the recorded exchange,
    /// if any.
    fn advance_volley_counter(
        &mut self,
        plan: VolleyPlan,
        foe: usize,
        target: String,
        stepping: &mut Stepping,
    ) -> Option<StepEvent> {
        let counter_chance = self
            .enemies
            .get(foe)
            .map_or(0, |foe| foe.combatant.chances.counter_chance);
        if !self.rng.roll(counter_chance) {
            stepping.position = self.after_volley_attack(plan);
            return None;
        }
        // The enemy's counter is its own attacking strike: the same damage
        // type and raw potency the enemy phase lands.
        let Some(counter) = self
            .enemies
            .get(foe)
            .and_then(|foe| foe.combatant.attacks.first().copied())
        else {
            stepping.position = self.after_volley_attack(plan);
            return None;
        };
        // The struck combatant counters the attacker: the counter lands on
        // the player (design D7), mitigated and shielded like any hit.
        let damage = self
            .player
            .combatant
            .apply_damage(counter.damage_type, counter.potency);
        let strike = Strike {
            crit: false,
            damage,
            damage_type: counter.damage_type,
            source: target,
            target: PLAYER_NAME.to_owned(),
        };
        stepping.log.strikes.push(strike.clone());
        stepping.position = if self.player.combatant.health.current <= 0 {
            // A counter that fells the player ends the volley: the rest of
            // the plan must not keep firing, and the round closes in
            // Defeat (the same tail-skip a felled player gets in the
            // enemy phase).
            Position::Close
        } else {
            self.after_volley_attack(plan)
        };
        Some(StepEvent::Strike(strike))
    }

    /// Advances the auto-drink phase: the autobattler's defensive sip — a
    /// near-death player carrying a healing potion drinks one — landing
    /// before the enemy phase, when the formation still stands. The entry
    /// also freezes the player's counter snapshot (design D7,
    /// `combat-rng`), so a counter answers exactly as the volley would have
    /// and a kill mid-phase cannot color it. Writes the next position to
    /// `stepping` and returns the recorded exchange, if any.
    fn advance_auto_drink(&mut self, stepping: &mut Stepping) -> Option<StepEvent> {
        let mut drunk = None;
        {
            let player = &mut self.player;
            if potions::should_auto_drink(
                &player.combatant.health,
                &player.potions,
                player.autobattle,
            ) {
                // The policy already checked the belt carries a healing
                // potion, so the lookup cannot miss; the fallback keeps the
                // round resolvable regardless.
                if let Some(index) = potions::find_healing(&player.potions) {
                    let restored = potions::heal(
                        &mut player.combatant.health,
                        balance::HEALING_POTION_RESTORE,
                    );
                    potions::consume(&mut player.potions, index);
                    drunk = Some(AutoDrink { restored });
                }
            }
        }
        stepping.player_counter = Some(self.counter_plan());
        stepping.position = Position::Enemy { foe: 0, strike: 0 };
        if let Some(drink) = drunk {
            stepping.log.auto_drinks.push(drink);
            return Some(StepEvent::AutoDrink(drink));
        }
        None
    }

    /// Advances the enemy phase: foe `foe`'s `strike`-th attack counters the
    /// player, rolling the exchange's slots in the fixed order (design D4,
    /// `combat-rng`): the defender's dodge, then the attacker's crit on a
    /// physical strike. A stunned foe holds its strike (design D6): the
    /// skip consumes the stun and logs nothing. A nullified strike rolls
    /// nothing further; a landed strike hands its stun and counter rolls to
    /// the tail positions. A foe's innate poison lands with its last
    /// strike — or, for a foe with no attacks, at its position — once
    /// per foe however wide the loadout. Writes the next position to
    /// `stepping` and returns the recorded exchange, if any.
    fn advance_enemy(
        &mut self,
        foe: usize,
        strike: usize,
        stepping: &mut Stepping,
    ) -> Option<StepEvent> {
        let Some(enemy) = self.enemies.get(foe) else {
            // The formation is stable through the enemy phase, so the foe
            // index cannot miss; the fallback simply ends the phase.
            stepping.position = self.next_foe(foe);
            return None;
        };
        // A stunned enemy holds its strike: the skip consumes the stun and
        // logs nothing (design D6, `combat-rng`).
        if enemy.combatant.stunned {
            return self.enemy_strike_stunned(foe, stepping);
        }
        let attack_count = enemy.combatant.attacks.len();
        // Copied out: the foe borrow must end before the rolls mutate it.
        let name = enemy.entry.name.to_owned();
        let crit_chance = enemy.combatant.chances.crit_chance;
        let innate_poison = enemy.entry.innate_poison;
        let Some(attacking) = enemy.combatant.attacks.get(strike).copied() else {
            // A foe with no attacks left still applies its innate poison.
            if let Some(poison) = innate_poison {
                self.player.combatant.apply_poison(poison);
            }
            stepping.position = self.next_foe(foe);
            return None;
        };
        // The defender's (the player's) dodge slot rolls first: a
        // nullified strike deals no damage and rolls nothing further.
        if self.rng.roll(self.player.combatant.chances.dodge) {
            let dodge = Dodge {
                attacker: name,
                victim: PLAYER_NAME.to_owned(),
            };
            stepping.log.dodges.push(dodge.clone());
            self.land_last_strike_poison(strike, attack_count, innate_poison);
            stepping.position = self.after_enemy_strike(foe, strike);
            return Some(StepEvent::Dodge(dodge));
        }
        // The attacker's crit slot: physical strikes only (design D5).
        let crit = attacking.damage_type == DamageType::Physical && self.rng.roll(crit_chance);
        let power = if crit {
            scale_crit(attacking.potency, enemy.combatant.chances.crit_damage)
        } else {
            attacking.potency
        };
        let damage = self
            .player
            .combatant
            .apply_damage(attacking.damage_type, power);
        let landed = Strike {
            damage,
            damage_type: attacking.damage_type,
            crit,
            source: name,
            target: PLAYER_NAME.to_owned(),
        };
        stepping.log.strikes.push(landed.clone());
        self.land_last_strike_poison(strike, attack_count, innate_poison);
        stepping.position = if self.player.combatant.health.current <= 0 {
            // A strike that fells the player ends its tail: a fallen
            // combatant is neither stunned nor counters.
            self.after_enemy_strike(foe, strike)
        } else {
            Position::EnemyStun { foe, strike }
        };
        Some(StepEvent::Strike(landed))
    }

    /// Lands the foe's innate poison with its last strike, once per foe
    /// however wide the loadout is: the attack was made, however it
    /// landed.
    fn land_last_strike_poison(
        &mut self,
        strike: usize,
        attack_count: usize,
        innate_poison: Option<PoisonStatus>,
    ) {
        if strike + 1 == attack_count
            && let Some(poison) = innate_poison
        {
            self.player.combatant.apply_poison(poison);
        }
    }

    /// Records a stunned foe's held strike: the skip consumes the stun and
    /// logs nothing (design D6, `combat-rng`) — the absence of the strike
    /// plus the stun exchange is self-contained. The foe's innate poison
    /// lands with its strikes, so a skipped phase does not land it.
    fn enemy_strike_stunned(&mut self, foe: usize, stepping: &mut Stepping) -> Option<StepEvent> {
        if let Some(enemy) = self.enemies.get_mut(foe) {
            enemy.combatant.stunned = false;
        }
        stepping.position = self.next_foe(foe);
        None
    }

    /// Advances a landed enemy strike's stun roll: the attacker's stun
    /// slot (design D4, `combat-rng`), marking the player stunned and
    /// recording the exchange when it fires. The counter roll follows.
    /// Writes the next position to `stepping` and returns the recorded
    /// exchange, if any.
    fn advance_enemy_stun(
        &mut self,
        foe: usize,
        strike: usize,
        stepping: &mut Stepping,
    ) -> Option<StepEvent> {
        let stun_chance = self
            .enemies
            .get(foe)
            .map_or(0, |foe| foe.combatant.chances.stun_chance);
        stepping.position = Position::EnemyCounter { foe, strike };
        if self.rng.roll(stun_chance) {
            // Re-stunning refreshes the skip (design D6).
            self.player.combatant.stunned = true;
            let stun = Stun {
                target: PLAYER_NAME.to_owned(),
            };
            stepping.log.stuns.push(stun.clone());
            return Some(StepEvent::Stun(stun));
        }
        None
    }

    /// Advances a landed enemy strike's counter roll: the defender's
    /// counter slot (design D4, `combat-rng`). On a fire, the player
    /// immediately answers the foe at `foe` with the volley plan's first
    /// attack through the same fold the volley uses (design D7) — an empty
    /// loadout counters with nothing, and the counter strike rolls nothing
    /// of its own (counters never chain). A counter kill removes the enemy
    /// from the phase's remaining strikes: the formation partitions, so the
    /// next standing foe slides into the dead one's position. Writes the
    /// next position to `stepping` and returns the recorded exchange, if
    /// any.
    fn advance_enemy_counter(
        &mut self,
        foe: usize,
        strike: usize,
        stepping: &mut Stepping,
    ) -> Option<StepEvent> {
        let counter_chance = self.player.combatant.chances.counter_chance;
        if !self.rng.roll(counter_chance) {
            stepping.position = self.after_enemy_strike(foe, strike);
            return None;
        }
        // The counter rides the phase-entry snapshot: the volley's first
        // attack and the modifiers the volley reads, frozen before the
        // phase so a kill's essence cannot color it.
        let Some(CounterPlan {
            attack: Some(attack),
            item_bonus,
            stats,
            uniqueness,
        }) = stepping.player_counter.as_ref()
        else {
            stepping.position = self.after_enemy_strike(foe, strike);
            return None;
        };
        let (target_name, foe_id) = {
            // Bound before the draw so the foe borrow does not outlive it;
            // the foe struck this phase, so the lookup cannot miss, and the
            // fallback keeps the phase resolvable regardless.
            let Some(enemy) = self.enemies.get(foe) else {
                stepping.position = self.after_enemy_strike(foe, strike);
                return None;
            };
            (enemy.entry.name.to_owned(), enemy.id)
        };
        let power =
            combat::effective_power_with_item_bonus(attack.potency, stats, uniqueness, *item_bonus);
        let damage = {
            let Some(enemy) = self.enemies.get_mut(foe) else {
                stepping.position = self.after_enemy_strike(foe, strike);
                return None;
            };
            enemy.combatant.apply_damage(attack.damage_type, power)
        };
        collect_the_fallen(self);
        let counter = Strike {
            damage,
            damage_type: attack.damage_type,
            crit: false,
            source: PLAYER_NAME.to_owned(),
            target: target_name,
        };
        stepping.log.strikes.push(counter.clone());
        stepping.position = if self.enemies.iter().any(|foe| foe.id == foe_id) {
            self.after_enemy_strike(foe, strike)
        } else if foe < self.enemies.len() {
            // The counter kill slid the next standing foe into the dead
            // one's position.
            Position::Enemy { foe, strike: 0 }
        } else {
            Position::Close
        };
        Some(StepEvent::Strike(counter))
    }

    /// The position after foe `foe`'s `strike`-th attack: that foe's next
    /// attack, or the next foe once the loadout is spent.
    fn after_enemy_strike(&self, foe: usize, strike: usize) -> Position {
        let attack_count = self
            .enemies
            .get(foe)
            .map_or(0, |foe| foe.combatant.attacks.len());
        if strike + 1 < attack_count {
            Position::Enemy {
                foe,
                strike: strike + 1,
            }
        } else {
            self.next_foe(foe)
        }
    }

    /// Resolves a single round of battle and reports how it left the fight
    /// (design decision 1, `combat-agency`).
    ///
    /// One round runs poison ticks, the equipped items' triggered effects,
    /// the queued potion's turn-start application, the player's strike, the
    /// autobattle's auto-drink (before the enemy phase, when the formation
    /// still stands), a counterattack from every survivor, and one energy and
    /// lifecycle tick — in that order — landing the progression on
    /// [`Battle::trace`]. It drives [`Battle::step`] to the round close, so
    /// resolving a round whole produces the same exchanges as stepping it one
    /// at a time.
    pub fn resolve_round(&mut self) -> RoundOutcome {
        loop {
            match self.step() {
                StepOutcome::Exchange(_) => {}
                StepOutcome::RoundComplete(outcome) => return outcome,
            }
        }
    }

    /// Resolves a battle to its end: rounds until the formation is cleared or
    /// the player falls.
    ///
    /// A loop wrapper over [`Battle::resolve_round`], capped by
    /// [`balance::MAX_BATTLE_ROUNDS`] exactly as the inline round loop it
    /// replaces: each round runs poison ticks, the equipped items' triggered
    /// effects, the player's strike at the frontmost surviving enemy (or the
    /// designated one), the autobattle's auto-drink (before the enemy phase,
    /// when the formation still stands), a counterattack from every survivor,
    /// and one energy and lifecycle tick — in that order. The whole
    /// progression lands on [`Battle::trace`].
    pub fn resolve(&mut self) -> BattleResult {
        let mut outcome = RoundOutcome::Stalemate;
        while self.round < balance::MAX_BATTLE_ROUNDS {
            outcome = self.resolve_round();
            if outcome != RoundOutcome::Ongoing {
                break;
            }
        }
        outcome.into()
    }

    /// The position after foe `foe` strikes: the next foe, or round close
    /// when the last foe has struck.
    const fn next_foe(&self, foe: usize) -> Position {
        if foe + 1 < self.enemies.len() {
            Position::Enemy {
                foe: foe + 1,
                strike: 0,
            }
        } else {
            Position::Close
        }
    }

    /// Opens the next round: bumps the round counter and starts the log from
    /// the round-start snapshot, with the machine at the poison phase.
    fn open_round(&mut self) -> Stepping {
        self.round += 1;
        Stepping {
            log: round_log(self),
            player_counter: None,
            position: Position::Poison { idx: 0 },
        }
    }

    /// The item phase's entry position: the phase-entry snapshot of the
    /// equipped items' triggered effects whose conditions hold.
    fn item_position(&self) -> Position {
        let combatant = &self.player.combatant;
        let effects: Vec<ItemEffect> = self
            .player
            .items
            .iter()
            .flat_map(|item| &item.effects)
            .copied()
            .filter(|effect| effect.kind.is_triggered() && effect.fires(combatant))
            .collect();
        Position::Item { effects, next: 0 }
    }

    /// Ticks the poison on the combatant at `idx` — the player at `0`, an
    /// enemy at `1..=enemies.len()` — recording a strike when it lands.
    fn step_poison(&mut self, idx: usize, log: &mut RoundLog) -> Option<StepEvent> {
        if idx == 0 {
            let report = self.player.combatant.tick_poison()?;
            let strike = Strike {
                damage: report,
                damage_type: DamageType::Poison,
                crit: false,
                source: PLAYER_NAME.to_owned(),
                target: PLAYER_NAME.to_owned(),
            };
            log.strikes.push(strike.clone());
            return Some(StepEvent::Strike(strike));
        }
        // `advance_poison` only calls this while `idx - 1` is a live foe, so
        // the lookup cannot miss; the `?` keeps it total regardless.
        let foe = self.enemies.get_mut(idx - 1)?;
        let name = foe.entry.name.to_owned();
        let report = foe.combatant.tick_poison()?;
        let strike = Strike {
            damage: report,
            damage_type: DamageType::Poison,
            crit: false,
            source: name.clone(),
            target: name,
        };
        log.strikes.push(strike.clone());
        Some(StepEvent::Strike(strike))
    }

    /// The position after the volley: round close when the formation is
    /// cleared, else the auto-drink.
    const fn after_volley(&self) -> Position {
        if self.enemies.is_empty() {
            Position::Close
        } else {
            Position::AutoDrink
        }
    }

    /// The position after the volley's next queued attack: the following
    /// attack of the same plan, or what follows the volley once the plan is
    /// spent.
    fn after_volley_attack(&self, plan: VolleyPlan) -> Position {
        if plan.next >= plan.attacks.len() {
            self.after_volley()
        } else {
            Position::Volley(plan)
        }
    }

    /// The volley's entry position: the phase-entry snapshot of the
    /// effective loadout and the potency modifiers the volley reads.
    fn volley_position(&self) -> Position {
        Position::Volley(VolleyPlan {
            attacks: effective_loadout(self),
            item_bonus: self.potency_modifiers(),
            next: 0,
            stats: self.player.stats,
            uniqueness: self.player.state.clone(),
        })
    }

    /// The player's counter snapshot (design D7, `combat-rng`): the
    /// volley's first attack and the same fold the volley reads.
    fn counter_plan(&self) -> CounterPlan {
        CounterPlan {
            attack: effective_loadout(self).first().copied(),
            item_bonus: self.potency_modifiers(),
            stats: self.player.stats,
            uniqueness: self.player.state.clone(),
        }
    }

    /// The additive per-mille potency modifiers the volley and the counter
    /// read: the items' bonuses, the innate grants, the affinity, the
    /// completed sets, and the readied buff.
    fn potency_modifiers(&self) -> i32 {
        items::potency_bonus(self.player.items.iter().chain(&self.player.pack))
            + reward::innate_potency(&self.player.innates)
            + itemization::affinity_bonus(&self.player.items)
                .map_or(0, |bonus| bonus.potency_permilles)
            + catalog::set_potency_bonus(&self.player.items)
            + self.player.potency_buff
    }
}

/// How a round-based battle ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleResult {
    /// The player's Health reached zero.
    Defeat,
    /// The player withdrew between rounds; neither side eliminated (design
    /// decision 1, `retreat`). Resolution alone never produces this ending —
    /// only the retreat seam ([`Battle::retreat`]) does (design decision 4).
    Retreated,
    /// The round cap was reached with both sides still standing.
    ///
    /// Only reachable when neither side can damage the other — both immune
    /// to each other's damage type, say — which would otherwise never end.
    Stalemate,
    /// Every enemy in the formation was defeated.
    Victory,
}

/// One attack or poison tick inside a round.
///
/// A combatant with a multi-attack loadout produces one of these per attack,
/// in loadout order, so a renderer can replay a round strike by strike. The
/// target is recorded beside the source, so the trace is self-contained: a
/// consumer reconstructs the fight from the log alone, without re-deriving
/// which combatant each strike landed on (design decision 3,
/// `incremental-battle-stepping`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Strike {
    /// Whether the strike crit: a physical strike whose power the attacker's
    /// crit damage scaled before mitigation (design D5, `combat-rng`). Ever
    /// set only on physical strikes; counters and poison ticks never carry
    /// it.
    pub crit: bool,
    /// What the strike did.
    pub damage: DamageReport,
    /// Damage type the strike carried.
    pub damage_type: DamageType,
    /// Who struck, or — for a poison tick — who is poisoned.
    pub source: String,
    /// Who the strike landed on: the enemy the volley hit, the player an
    /// enemy counterattack struck, or — for a poison tick — the poisoned
    /// combatant. A strike on the player is named `"player"`.
    pub target: String,
}

/// One dodge: a strike nullified by the defender's dodge slot.
///
/// (design D4, `combat-rng`). The strike deals no damage and rolls nothing
/// further; the exchange names both combatants so the trace stays
/// self-contained.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dodge {
    /// Who struck.
    pub attacker: String,
    /// Who nullified the strike.
    pub victim: String,
}

/// One stun application: the target skips its next attack phase (design D6,
/// `combat-rng`). The stun is recorded when it lands, not when the phase
/// consumes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stun {
    /// Who was stunned.
    pub target: String,
}

/// One triggered item effect that fired in a round.
///
/// Triggered effects are the kinds that act on the fight rather than shaping
/// the combatant continuously, so they land as events a renderer can show
/// instead of as strikes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemTrigger {
    /// What the effect did.
    pub kind: EffectKind,
    /// Shield points the effect actually put back: the gap a rebuild closed,
    /// or zero for an effect that is not a rebuild, or one that found the
    /// shield already full.
    pub restored: i32,
    /// Who the effect acted on — the player's name for a rebuild of the
    /// player's own shield, or the enemy's name for a poison it applied.
    pub target: String,
}

/// One auto-drink event: the autobattler consumed a healing potion before
/// the enemy phase (design decision 5, `active-potion-use`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoDrink {
    /// Health the drink restored: the gap it closed, capped at maximum.
    pub restored: i32,
}

/// One queued-potion application at the start of the character's turn
/// (design decision 4a, `combat-agency`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueuedDrink {
    /// Which potion was applied.
    pub potion: PotionId,
    /// Health a healing potion restored: the gap it closed, capped at
    /// maximum; zero for the other effects.
    pub restored: i32,
}

/// One resolved round, captured so a simulation or renderer can show the
/// progression without re-running the battle.
///
/// The snapshot fields are the player's state at the end of the round; the
/// enemies' contribution is the strike list plus how many are still
/// standing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundLog {
    /// Auto-drink events that fired, in the order they resolved.
    pub auto_drinks: Vec<AutoDrink>,
    /// Dodges that nullified a strike, in the order they resolved.
    pub dodges: Vec<Dodge>,
    /// Enemies still standing at the end of the round.
    pub enemies_remaining: usize,
    /// Triggered item effects that fired, in the order they resolved.
    pub item_triggers: Vec<ItemTrigger>,
    /// Player Health at the end of the round.
    pub player_health: i32,
    /// Player magical shield at the end of the round.
    pub player_magical_shield: i32,
    /// Player physical shield at the end of the round.
    pub player_physical_shield: i32,
    /// Queued potions applied at the start of this round's character turn,
    /// in the order they resolved (design decision 4a, `combat-agency`).
    pub queued_drinks: Vec<QueuedDrink>,
    /// 1-based round number.
    pub round: u32,
    /// Player energy signature at the end of the round.
    pub signature: i32,
    /// Player lifecycle state at the end of the round.
    pub state: UniquenessState,
    /// Every exchange that happened, in resolution order.
    pub strikes: Vec<Strike>,
    /// Stuns applied, in the order they landed.
    pub stuns: Vec<Stun>,
}

/// Advances the player's lifecycle by one round.
///
/// Degrades items while corrupted, then purifies while an equipped item
/// carries a purification effect, expires transformations, re-evaluates the
/// uniqueness threshold, then corruption. The purify hook sits after the
/// degrade step so the tick's rot is paid first, then the charm opens the
/// gate: a character at or past the uniqueness threshold becomes Unique in
/// this same tick. Running it here is what lets a mid-battle essence gain
/// push the signature across the corruption margin.
fn tick_state(player: &mut PlayerCombatant) {
    if matches!(player.state, UniquenessState::Corrupted) {
        // Degradation folds through the equipment only: pack items keep full
        // condition (design decision 4, `backpack`).
        rules::degrade_items(&mut player.items, player.stats.degradation_rate());
    }
    if let Some(next) =
        rules::purify_equipped(&player.state, player.items.iter().chain(&player.pack))
    {
        player.state = next;
    }
    if let Some(next) = rules::tick_transformed(&player.state) {
        player.state = next;
    }
    let kind = if player.stats.solar >= player.stats.lunar {
        crate::components::TransformationKind::Solar
    } else {
        crate::components::TransformationKind::Lunar
    };
    if let Some(next) = rules::uniqueness_transition(
        &player.state,
        &player.stats,
        kind,
        balance::DEFAULT_UNIQUE_ABILITY,
    ) {
        player.state = next;
    }
    if let Some(next) = rules::corruption_transition(&player.state, &player.stats) {
        player.state = next;
    }
}

/// Applies `potion`'s effect to the player's battle state and reports what
/// it did.
///
/// Healing restores Health capped at the maximum; purifying cleanses the
/// corrupted state through the same [`rules::purify`] transition the
/// between-wave use takes (a clean state simply gains nothing); the potency
/// buff sets the rest-of-battle attack bonus the volley's additive fold
/// reads. Shared by the between-round drink and the queued potion's turn-
/// start application, so the effects live in one place.
fn apply_potion(player: &mut PlayerCombatant, potion: Potion) -> QueuedDrink {
    let restored = match potion.id {
        PotionId::Healing => potions::heal(
            &mut player.combatant.health,
            balance::HEALING_POTION_RESTORE,
        ),
        PotionId::Purifying => {
            if let Some(state) = rules::purify(&player.state) {
                player.state = state;
            }
            0
        }
        PotionId::Potency => {
            player.potency_buff = balance::POTENCY_POTION_PERMILLES;
            0
        }
    };
    QueuedDrink {
        potion: potion.id,
        restored,
    }
}

/// Removes every enemy at zero Health from the formation, granting each
/// one's essence to the player's signature as it goes.
///
/// Poison can kill an enemy that is not frontmost, so the whole formation is
/// re-checked rather than just its head.
fn collect_the_fallen(battle: &mut Battle) {
    // `partition` yields the matching half first, so the standing enemies
    // come back ahead of the fallen ones.
    let (survivors, fallen): (Vec<Enemy>, Vec<Enemy>) = battle
        .enemies
        .drain(..)
        .partition(|enemy| enemy.combatant.health.current > 0);
    battle.enemies = survivors;
    for enemy in fallen {
        rules::apply_reward(
            &mut battle.player.stats,
            &enemy.entry.essence,
            &battle.player.items,
        );
    }
    // The designation is absent once its enemy falls (design decision 2,
    // `combat-agency`): targeting falls back to the frontmost-first rule.
    if battle
        .designated_target
        .is_some_and(|id| !battle.enemies.iter().any(|enemy| enemy.id == id))
    {
        battle.designated_target = None;
    }
}

/// The player's effective loadout: its own attacks plus whatever an equipped
/// item grants, in that order.
///
/// Folding granted attacks in here is what lets them fire with the volley and
/// reuse the frontmost and carry-over targeting, instead of needing a path of
/// their own.
fn effective_loadout(battle: &Battle) -> Vec<Attack> {
    let mut attacks = battle.player.combatant.attacks.clone();
    attacks.extend(items::granted_attacks(
        battle.player.items.iter().chain(&battle.player.pack),
    ));
    attacks
}

/// The formation index the player's next strike hits: the designated enemy
/// when it stands, else the frontmost survivor (design decision 2,
/// `combat-agency`). A fallen or cleared designation is simply absent, so
/// this falls back to the auto rule with no special-casing.
fn strike_target(battle: &Battle) -> Option<usize> {
    battle
        .designated_target
        .and_then(|id| battle.enemies.iter().position(|enemy| enemy.id == id))
        .or_else(|| (!battle.enemies.is_empty()).then_some(0))
}

/// Applies ONE triggered item effect to the battle state: a shield rebuild
/// restores the player's targeted shield toward its maximum, and a poison
/// application poisons the frontmost surviving enemy — a cleared formation
/// has nobody left to poison, so the effect lands on nobody. Returns the
/// [`ItemTrigger`] describing what the effect did, or `None` when there is
/// nothing to fire for the effect's kind.
///
/// Shared by the round's item phase and the pack's active-use seam
/// ([`Battle::use_pack_item`]), so an effect fired between rounds behaves
/// exactly like the same effect firing from the equip phase.
fn apply_triggered_effect(battle: &mut Battle, effect: ItemEffect) -> Option<ItemTrigger> {
    match effect.kind {
        EffectKind::RebuildShield { amount, which } => {
            let shield = match which {
                ShieldKind::Magical => &mut battle.player.combatant.magical_shield,
                ShieldKind::Physical => &mut battle.player.combatant.physical_shield,
            };
            Some(ItemTrigger {
                kind: effect.kind,
                restored: shield.rebuild(amount),
                target: PLAYER_NAME.to_owned(),
            })
        }
        EffectKind::ApplyPoison(poison) => {
            // The item poisons whatever the volley would strike: the
            // frontmost survivor. A cleared formation has nobody left to
            // poison, so the effect simply does not fire.
            let enemy = battle.enemies.first_mut()?;
            let target = enemy.entry.name.to_owned();
            enemy.combatant.apply_poison(poison);
            Some(ItemTrigger {
                kind: effect.kind,
                restored: 0,
                target,
            })
        }
        // Passive kinds shape the combatant continuously and are folded
        // into the resolution elsewhere, so there is nothing here to fire
        // for them. Purify folds into state progression and Stability
        // into the itemization fold, neither in the item phase; the chance
        // kinds fold into the combatant's profile (design D9,
        // `combat-rng`), and Luck into the run layer's offer generation.
        EffectKind::CounterChance(_)
        | EffectKind::CritChance(_)
        | EffectKind::CritDamage(_)
        | EffectKind::Dodge(_)
        | EffectKind::GrantAttack(_)
        | EffectKind::Luck(_)
        | EffectKind::Potency(_)
        | EffectKind::Purify
        | EffectKind::Resistance { .. }
        | EffectKind::Stability(_)
        | EffectKind::StunChance(_) => None,
    }
}

/// How a single [`Battle::resolve_round`] left the battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundOutcome {
    /// The player's Health reached zero.
    Defeat,
    /// Neither side has fallen and the round cap is reached.
    Stalemate,
    /// Every enemy in the formation was defeated.
    Victory,
    /// Both sides still stand and the round cap has not been reached.
    Ongoing,
}

impl From<RoundOutcome> for BattleResult {
    /// Maps a round's outcome to the battle-level result. `Ongoing` maps to
    /// `Stalemate` only as the loop wrapper's cap-bound end — a stepper
    /// stops before the cap and never maps it.
    fn from(outcome: RoundOutcome) -> Self {
        match outcome {
            RoundOutcome::Victory => Self::Victory,
            RoundOutcome::Defeat => Self::Defeat,
            RoundOutcome::Stalemate | RoundOutcome::Ongoing => Self::Stalemate,
        }
    }
}

/// The single exchange a [`Battle::step`] call recorded this round.
///
/// A thin mirror of [`RoundLog`]'s event fields, so a per-exchange driver —
/// the prototype's strike phase — gets the same per-hit identity (who struck,
/// whom it acted on) that the round's log records, without a parallel event
/// schema (design decision 3, `incremental-battle-stepping`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepEvent {
    /// The autobattler's defensive sip landed before the enemy phase.
    AutoDrink(AutoDrink),
    /// A strike was nullified by the defender's dodge (design D4,
    /// `combat-rng`).
    Dodge(Dodge),
    /// A triggered item effect fired.
    ItemTrigger(ItemTrigger),
    /// The queued potion was applied at the start of the character's turn.
    QueuedDrink(QueuedDrink),
    /// A strike landed: a volley attack, an enemy counterattack, or a poison
    /// tick.
    Strike(Strike),
    /// A stun was applied: the target skips its next attack phase (design
    /// D6, `combat-rng`).
    Stun(Stun),
}

/// What a single [`Battle::step`] call did.
///
/// `Exchange` carries the one exchange the step recorded; `RoundComplete`
/// carries the [`RoundOutcome`] of the round the step closed. The caller
/// pauses for between-round agency on `Ongoing` and stops on the terminal
/// outcomes (design decision 2, `incremental-battle-stepping`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepOutcome {
    /// One exchange resolved; the round is still in progress.
    Exchange(StepEvent),
    /// The round closed; carries how it left the fight.
    RoundComplete(RoundOutcome),
}

/// The step machine's state for the round in progress: the log as it
/// accumulates, the machine's position through the round's phase script,
/// and the player's counter snapshot for the enemy phase.
///
/// Private machinery behind [`Battle::step`]; absent from [`Battle`] between
/// rounds.
#[derive(Debug, Clone)]
struct Stepping {
    /// The round's log as it accumulates, refreshed by the round-level
    /// snapshot at round close.
    log: RoundLog,
    /// The machine's position through the round's phase script.
    position: Position,
    /// The player's counter snapshot, frozen when the enemy phase opens
    /// (design D7, `combat-rng`); absent before it.
    player_counter: Option<CounterPlan>,
}

/// The player's counter snapshot, frozen when the enemy phase opens
/// (design D7, `combat-rng`): the volley's first attack and the potency
/// modifiers the volley reads, so a counter answers a landed strike exactly
/// as the volley would have — and a kill mid-phase cannot color it. An
/// empty loadout counters with nothing (`attack: None`).
#[derive(Debug, Clone)]
struct CounterPlan {
    /// The volley plan's first attack, if the loadout has one.
    attack: Option<Attack>,
    /// The additive per-mille potency modifiers the volley folds.
    item_bonus: i32,
    /// The player's stats at the phase entry.
    stats: CharacterStats,
    /// The player's lifecycle state at the phase entry.
    uniqueness: UniquenessState,
}

/// One position in the round's phase script.
///
/// The step machine walks these in the round's exact phase order — poison
/// ticks, item effects, the queued potion, the volley, the auto-drink, the
/// enemy counterattacks, then the round-level close. A position that records
/// no exchange (a combatant without poison, an item effect that does not
/// fire, the absent queued potion) is advanced past within the same
/// [`Battle::step`] call, so every `Exchange` is a real recorded exchange.
#[derive(Debug, Clone)]
enum Position {
    /// The auto-drink's single exchange, or its absence. Reached only when
    /// the formation still stands.
    AutoDrink,
    /// Round close: the state tick, the snapshot, and the log push.
    Close,
    /// The enemy phase, at foe `foe` and that foe's `strike`-th attack.
    Enemy { foe: usize, strike: usize },
    /// A landed enemy strike's stun roll (design D4, `combat-rng`), then
    /// the counter roll.
    EnemyStun { foe: usize, strike: usize },
    /// A landed enemy strike's counter roll: the player answers with the
    /// volley plan's first attack (design D7, `combat-rng`).
    EnemyCounter { foe: usize, strike: usize },
    /// The item phase, firing the `next`-th of `effects` — the phase-entry
    /// snapshot of triggered effects whose conditions hold.
    Item {
        effects: Vec<ItemEffect>,
        next: usize,
    },
    /// The poison phase, walking the player (`idx` 0) and then each enemy
    /// (`idx` `1..=enemies.len()`) in formation order.
    Poison { idx: usize },
    /// The queued potion's single exchange, or its absence.
    QueuedPotion,
    /// A landed volley attack's stun roll: the enemy at `foe` is the stun
    /// target, named `target` (design D4, `combat-rng`).
    VolleyStun {
        plan: VolleyPlan,
        foe: usize,
        target: String,
    },
    /// A landed volley attack's counter roll: the enemy at `foe`, named
    /// `target`, answers with its own attacking strike (design D7,
    /// `combat-rng`).
    VolleyCounter {
        plan: VolleyPlan,
        foe: usize,
        target: String,
    },
    /// The volley, firing the `next`-th attack of its frozen working set.
    Volley(VolleyPlan),
}

/// The volley's phase-entry snapshot: the effective loadout and the potency
/// modifiers it reads, frozen when the volley opens. A kill mid-volley grants
/// essence that moves the player's signature, and the volley must not feel
/// it — every attack reads the loadout and modifiers as they stood at entry
/// (design decision 3, `incremental-battle-stepping`). `next` is the cursor
/// through `attacks`.
#[derive(Debug, Clone)]
struct VolleyPlan {
    attacks: Vec<Attack>,
    item_bonus: i32,
    next: usize,
    stats: CharacterStats,
    uniqueness: UniquenessState,
}

/// The end-of-round snapshot a [`RoundLog`] starts from.
fn round_log(battle: &Battle) -> RoundLog {
    RoundLog {
        auto_drinks: Vec::new(),
        dodges: Vec::new(),
        enemies_remaining: battle.enemies.len(),
        item_triggers: Vec::new(),
        player_health: battle.player.combatant.health.current,
        player_magical_shield: battle.player.combatant.magical_shield.current,
        player_physical_shield: battle.player.combatant.physical_shield.current,
        queued_drinks: Vec::new(),
        round: battle.round,
        signature: battle.player.stats.signature(),
        state: battle.player.state.clone(),
        strikes: Vec::new(),
        stuns: Vec::new(),
    }
}

/// Refreshes a round log's snapshot of the player after the round resolves.
fn snapshot(battle: &Battle, log: &mut RoundLog) {
    log.enemies_remaining = battle.enemies.len();
    log.player_health = battle.player.combatant.health.current;
    log.player_magical_shield = battle.player.combatant.magical_shield.current;
    log.player_physical_shield = battle.player.combatant.physical_shield.current;
    log.signature = battle.player.stats.signature();
    log.state = battle.player.state.clone();
}

/// Removes `amount` from `target`'s Health and returns how much was
/// actually lost, so the trace never reports damage past the zero floor.
fn lose_health(target: &mut BattleCombatant, amount: i32) -> i32 {
    let standing = target.health.current;
    target.health.current = (standing - amount).max(0);
    standing - target.health.current
}

/// Scales a crit's power by the attacker's crit damage bonus with the house
/// rounding (design D5, `combat-rng`): the bonus joins 1000 before the
/// scale, so resistance, shield, and Health apply to the crit-scaled power
/// exactly as they apply to a plain hit. The bonus itself is capped by the
/// profile's fold ([`crate::items::apply_chances`]).
const fn scale_crit(power: i32, crit_damage: i32) -> i32 {
    (power * (1000 + crit_damage) + 500) / 1000
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::{ItemArchetype, SetId, Slot};
    use crate::potions::{Potion, PotionId};
    use crate::wave;

    fn poison() -> PoisonStatus {
        PoisonStatus {
            damage_per_tick: balance::POISON_DAMAGE_PER_TICK,
            rounds: balance::POISON_ROUNDS,
        }
    }

    fn attack(damage_type: DamageType, potency: i32) -> Attack {
        Attack {
            damage_type,
            potency,
        }
    }

    fn player(health: i32, solar: i32, lunar: i32, stability: i32) -> PlayerCombatant {
        PlayerCombatant {
            autobattle: true,
            combatant: BattleCombatant::new(
                health,
                balance::BATTLE_START_MAGICAL_SHIELD,
                balance::BATTLE_START_PHYSICAL_SHIELD,
                10,
            ),
            innates: Vec::new(),
            items: Vec::new(),
            pack: Vec::new(),
            potency_buff: 0,
            potions: Vec::new(),
            stats: CharacterStats::new(solar, lunar, stability),
            state: UniquenessState::Blank,
        }
    }

    #[test]
    fn physical_damage_takes_the_physical_shield_only() {
        let mut target = BattleCombatant::new(20, 10, 10, 0);
        let report = target.apply_damage(DamageType::Physical, 6);
        assert_eq!(
            report,
            DamageReport {
                health: 0,
                shield: 6,
                power: 6
            }
        );
        assert_eq!(target.physical_shield.current, 4);
        assert_eq!(target.magical_shield.current, 10);
        assert_eq!(target.health.current, 20);
    }

    #[test]
    fn solar_and_lunar_damage_take_the_magical_shield_only() {
        for damage_type in [DamageType::Solar, DamageType::Lunar] {
            let mut target = BattleCombatant::new(20, 10, 10, 0);
            let report = target.apply_damage(damage_type, 6);
            assert_eq!(
                report,
                DamageReport {
                    health: 0,
                    shield: 6,
                    power: 6
                }
            );
            assert_eq!(target.magical_shield.current, 4);
            assert_eq!(target.physical_shield.current, 10);
            assert_eq!(target.health.current, 20);
        }
    }

    #[test]
    fn overflow_past_a_broken_shield_carries_into_health() {
        let mut target = BattleCombatant::new(20, 10, 3, 0);
        let report = target.apply_damage(DamageType::Physical, 10);
        assert_eq!(target.physical_shield.current, 0);
        assert_eq!(
            report,
            DamageReport {
                health: 7,
                shield: 3,
                power: 10
            }
        );
        assert_eq!(target.health.current, 13);
    }

    #[test]
    fn a_broken_shield_stops_absorbing() {
        let mut target = BattleCombatant::new(20, 10, 0, 0);
        let report = target.apply_damage(DamageType::Physical, 8);
        assert_eq!(
            report,
            DamageReport {
                health: 8,
                shield: 0,
                power: 8
            }
        );
        assert_eq!(target.health.current, 12);
    }

    #[test]
    fn health_never_goes_below_zero() {
        let mut target = BattleCombatant::new(5, 0, 0, 0);
        let report = target.apply_damage(DamageType::Physical, 50);
        assert_eq!(target.health.current, 0);
        assert_eq!(report.health, 5);
    }

    #[test]
    fn poison_bypasses_the_shield() {
        let mut target = BattleCombatant::new(20, 10, 10, 0);
        let report = target.apply_damage(DamageType::Poison, 4);
        assert_eq!(
            report,
            DamageReport {
                health: 4,
                shield: 0,
                power: 4
            }
        );
        assert_eq!(target.health.current, 16);
        assert_eq!(target.physical_shield.current, 10);
        assert_eq!(target.magical_shield.current, 10);
    }

    #[test]
    fn immunity_nullifies_a_type() {
        let mut target = BattleCombatant::new(20, 10, 10, 0);
        target.resistances.physical = DamageResponse::Immune;
        let report = target.apply_damage(DamageType::Physical, 50);
        assert_eq!(
            report,
            DamageReport {
                health: 0,
                shield: 0,
                power: 0
            }
        );
        assert_eq!(target.physical_shield.current, 10);
        assert_eq!(target.health.current, 20);
    }

    #[test]
    fn resistance_reduces_what_the_hit_lands_on() {
        let mut target = BattleCombatant::new(20, 10, 10, 0);
        target.resistances.physical = DamageResponse::Resistant(4);
        // The reduction comes off the shield while it stands...
        let report = target.apply_damage(DamageType::Physical, 10);
        assert_eq!(
            report,
            DamageReport {
                health: 0,
                shield: 6,
                power: 6
            }
        );
        // ...and off Health once it is broken, applied only once either way.
        target.physical_shield.current = 0;
        let report = target.apply_damage(DamageType::Physical, 10);
        assert_eq!(
            report,
            DamageReport {
                health: 6,
                shield: 0,
                power: 6
            }
        );
    }

    #[test]
    fn a_resistance_larger_than_the_hit_absorbs_it_all() {
        let mut target = BattleCombatant::new(20, 10, 10, 0);
        target.resistances.solar = DamageResponse::Resistant(50);
        let report = target.apply_damage(DamageType::Solar, 5);
        // Resistance swallows the whole hit, so nothing reaches Health.
        assert_eq!(
            report,
            DamageReport {
                health: 0,
                shield: 0,
                power: 0
            }
        );
        assert_eq!(target.health.current, 20);
    }

    #[test]
    fn vulnerability_amplifies_the_hit() {
        let mut target = BattleCombatant::new(20, 10, 10, 0);
        target.resistances.physical = DamageResponse::Resistant(-5);
        // A negative resistance is a vulnerability: it adds to the hit
        // instead of subtracting, so 10 power lands as 15.
        let report = target.apply_damage(DamageType::Physical, 10);
        assert_eq!(
            report,
            DamageReport {
                health: 5,
                shield: 10,
                power: 15
            }
        );
        assert_eq!(target.physical_shield.current, 0);
        assert_eq!(target.health.current, 15);
    }

    #[test]
    fn an_immune_type_can_be_countered_with_another() {
        // Physically immune, but not to the elements: a solar loadout still
        // gets through, chewing the magical shield instead.
        let mut target = BattleCombatant::new(20, 10, 10, 0);
        target.resistances.physical = DamageResponse::Immune;
        assert_eq!(target.apply_damage(DamageType::Physical, 10).power, 0);
        assert_eq!(target.apply_damage(DamageType::Solar, 10).shield, 10);
    }

    #[test]
    fn poison_ticks_health_each_round_past_the_shield() {
        let mut target = BattleCombatant::new(20, 10, 10, 0);
        target.apply_poison(poison());
        // Three rounds of ticking, then the status is spent.
        for expected in [18, 16, 14] {
            let report = target.tick_poison().expect("poison should still tick");
            assert_eq!(
                report,
                DamageReport {
                    health: 2,
                    shield: 0,
                    power: 2
                }
            );
            assert_eq!(target.health.current, expected);
            assert_eq!(target.physical_shield.current, 10);
        }
        assert!(target.tick_poison().is_none());
        assert!(target.poison.is_none());
    }

    #[test]
    fn poison_respects_poison_resistance_and_immunity() {
        let mut resistant = BattleCombatant::new(20, 10, 10, 0);
        resistant.resistances.poison = DamageResponse::Resistant(2);
        resistant.apply_poison(poison());
        assert_eq!(resistant.tick_poison().expect("ticks").health, 0);
        assert_eq!(resistant.health.current, 20);

        let mut immune = BattleCombatant::new(20, 10, 10, 0);
        immune.resistances.poison = DamageResponse::Immune;
        immune.apply_poison(poison());
        // Immunity stops the damage but the status still runs its course.
        assert_eq!(immune.tick_poison().expect("ticks").health, 0);
        assert!(immune.poison.is_some());
    }

    #[test]
    fn cleansing_removes_poison_before_it_ticks_again() {
        let mut target = BattleCombatant::new(20, 10, 10, 0);
        target.apply_poison(poison());
        assert_eq!(target.cleanse(), Some(poison()));
        assert!(target.tick_poison().is_none());
        assert_eq!(target.health.current, 20);
    }

    #[test]
    fn reapplying_poison_never_weakens_it() {
        let mut target = BattleCombatant::new(20, 10, 10, 0);
        target.apply_poison(poison());
        target.tick_poison();
        // A weaker but longer application keeps the stronger tick and takes
        // the longer duration.
        target.apply_poison(PoisonStatus {
            damage_per_tick: 1,
            rounds: 5,
        });
        assert_eq!(
            target.poison,
            Some(PoisonStatus {
                damage_per_tick: balance::POISON_DAMAGE_PER_TICK,
                rounds: 5,
            })
        );
        // A weaker and shorter one changes nothing.
        target.apply_poison(PoisonStatus {
            damage_per_tick: 1,
            rounds: 1,
        });
        assert_eq!(target.poison.map(|status| status.rounds), Some(5));
    }

    #[test]
    fn rebuilding_a_shield_never_exceeds_its_maximum() {
        let mut shield = Shield::new(10);
        shield.current = 4;
        assert_eq!(shield.rebuild(3), 3);
        assert_eq!(shield.current, 7);
        // Only the gap to the maximum is restored.
        assert_eq!(shield.rebuild(100), 3);
        assert_eq!(shield.current, 10);
    }

    #[test]
    fn a_weak_formation_is_cleared_and_grants_essence_per_kill() {
        let mut battle = Battle::new(
            player(100, 0, 0, 80),
            vec![EnemyEntry::new("Rat", 4, 1), EnemyEntry::new("Bat", 4, 1)],
        );
        assert_eq!(battle.resolve(), BattleResult::Victory);
        // One round per enemy: the player one-shots each before it strikes.
        assert_eq!(battle.round, 2);
        assert_eq!(battle.enemies.len(), 0);
        assert_eq!(battle.trace.len(), 2);
        // Both defeats fed the signature immediately.
        assert_eq!(
            battle.player.stats.solar,
            2 * balance::DEFAULT_ENEMY_ESSENCE.solar
        );
        assert_eq!(
            battle.player.stats.lunar,
            2 * balance::DEFAULT_ENEMY_ESSENCE.lunar
        );
        // The player's Health was never touched.
        assert_eq!(battle.player.combatant.health.current, 100);
    }

    #[test]
    fn a_strong_formation_wins_and_the_player_falls() {
        // The player is too weak to break the brute's shield and too frail
        // to survive its counterattacks.
        let mut battle = Battle::new(player(6, 0, 0, 80), vec![EnemyEntry::new("Brute", 40, 9)]);
        battle.player.combatant.attacks = vec![attack(DamageType::Physical, 1)];
        assert_eq!(battle.resolve(), BattleResult::Defeat);
        assert_eq!(battle.player.combatant.health.current, 0);
        // The brute survived, so it dropped nothing.
        assert_eq!(battle.player.stats.signature(), 0);
    }

    #[test]
    fn every_survivor_strikes_back_in_the_same_round() {
        // Tanky enough that nobody falls inside the round cap, so round one
        // shows the whole exchange.
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![
                EnemyEntry::new("Rat", 800, 1),
                EnemyEntry::new("Bat", 800, 1),
                EnemyEntry::new("Ooze", 800, 1),
            ],
        );
        assert_eq!(battle.resolve(), BattleResult::Stalemate);
        let first = battle.trace.first().expect("one round logged");
        assert_eq!(first.round, 1);
        // One player strike plus a counterattack from all three survivors.
        let sources: Vec<&str> = first
            .strikes
            .iter()
            .map(|strike| strike.source.as_str())
            .collect();
        assert_eq!(sources, ["player", "Rat", "Bat", "Ooze"]);
        assert_eq!(first.enemies_remaining, 3);
    }

    #[test]
    fn the_player_targets_the_frontmost_survivor() {
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Rat", 4, 1), EnemyEntry::new("Bat", 800, 1)],
        );
        assert_eq!(battle.resolve(), BattleResult::Stalemate);
        // Round one killed the frontmost rat, so the bat is what is left.
        assert_eq!(battle.enemies.len(), 1);
        assert_eq!(
            battle.enemies.first().map(|enemy| enemy.entry.name),
            Some("Bat")
        );
    }

    #[test]
    fn every_recorded_strike_names_its_target() {
        // A poison-breather: its innate poison lands with the first
        // counterattack, so the resolved trace carries all three recorded
        // strike kinds — volley, counterattack, and poison tick.
        let mut viper = EnemyEntry::new("Viper", 800, 1);
        viper.innate_poison = Some(poison());
        let mut battle = Battle::new(player(500, 0, 0, 80), vec![viper]);
        assert_eq!(battle.resolve(), BattleResult::Stalemate);

        // Every strike names both parties, and both are attributable from
        // the log alone: the player or the named foe — no formation
        // re-derivation needed.
        let known = [PLAYER_NAME, "Viper"];
        let mut poison_ticks = 0;
        for round in &battle.trace {
            for strike in &round.strikes {
                assert!(
                    known.contains(&strike.source.as_str())
                        && known.contains(&strike.target.as_str()),
                    "strike {strike:?} names an unknown combatant"
                );
                if strike.damage_type == DamageType::Poison {
                    // A poison tick acts on whoever carries the poison.
                    assert_eq!(strike.source, strike.target);
                    poison_ticks += 1;
                }
            }
        }
        assert!(poison_ticks > 0, "the trace should carry poison ticks");

        // Round one is the cleanest check: the volley names the foe it hit
        // and the counterattack names the player, without re-deriving
        // either.
        let first = battle.trace.first().expect("the battle recorded a round");
        let pairs: Vec<(&str, &str)> = first
            .strikes
            .iter()
            .map(|strike| (strike.source.as_str(), strike.target.as_str()))
            .collect();
        assert_eq!(pairs, [("player", "Viper"), ("Viper", "player")]);
    }

    #[test]
    fn stepping_a_round_yields_the_same_exchanges_as_the_round_log() {
        // Tanky enough that the round ends on neither side falling, and a
        // multi-attack loadout so the volley itself is several exchanges.
        let make = || {
            let mut battle = Battle::new(
                player(500, 0, 0, 80),
                vec![
                    EnemyEntry::new("Rat", 800, 1),
                    EnemyEntry::new("Bat", 800, 1),
                    EnemyEntry::new("Ooze", 800, 1),
                ],
            );
            battle.player.combatant.attacks = vec![
                attack(DamageType::Physical, 1),
                attack(DamageType::Physical, 1),
            ];
            battle
        };

        // Drive the round exchange by exchange.
        let mut stepped = make();
        let mut events = Vec::new();
        loop {
            match stepped.step() {
                StepOutcome::Exchange(event) => events.push(event),
                StepOutcome::RoundComplete(outcome) => {
                    assert_eq!(outcome, RoundOutcome::Ongoing);
                    break;
                }
            }
        }

        // Resolve the same round whole.
        let mut resolved = make();
        assert_eq!(resolved.resolve_round(), RoundOutcome::Ongoing);

        // Every step was a strike, in the same order as the round log.
        let expected: Vec<&Strike> = resolved
            .trace
            .first()
            .expect("the round recorded a log")
            .strikes
            .iter()
            .collect();
        assert!(!events.is_empty(), "the round should record exchanges");
        assert_eq!(events.len(), expected.len());
        for (event, strike) in events.iter().zip(expected) {
            match event {
                StepEvent::Strike(landed) => assert_eq!(landed, strike),
                other => panic!("expected a strike, got {other:?}"),
            }
        }
    }

    #[test]
    fn a_mid_battle_kill_can_push_the_player_into_corruption() {
        // Stability 40 puts the corruption margin at signature 60. The first
        // kill leaves the player calm; the second drops a hoard that pushes
        // the signature to 65, and the state tick at the end of that round
        // is what corrupts.
        let hoard = Reward {
            solar: 30,
            lunar: 25,
        };
        let mut battle = Battle::new(
            player(100, 0, 0, 40),
            vec![
                EnemyEntry::new("Rat", 4, 1),
                EnemyEntry {
                    essence: hoard,
                    ..EnemyEntry::new("Bat", 4, 1)
                },
                EnemyEntry::new("Ooze", 4, 1),
            ],
        );
        assert_eq!(battle.resolve(), BattleResult::Victory);
        assert_eq!(battle.player.stats.signature(), 73);
        assert_eq!(battle.player.state, UniquenessState::Corrupted);
        let states: Vec<&UniquenessState> = battle.trace.iter().map(|round| &round.state).collect();
        // Calm after the first kill; corrupted from the round the hoard
        // lands on, and it stays corrupted for the rest of the fight.
        assert_eq!(states.first().copied(), Some(&UniquenessState::Blank));
        assert_eq!(states.get(1).copied(), Some(&UniquenessState::Corrupted));
    }

    #[test]
    fn corruption_is_re_evaluated_every_round() {
        // Signature 61 is one point past the margin at stability 40, so the
        // very first state tick corrupts.
        let mut battle = Battle::new(
            player(100, 40, 21, 40),
            vec![EnemyEntry::new("Brute", 400, 1)],
        );
        assert_eq!(battle.resolve(), BattleResult::Stalemate);
        assert_eq!(
            battle.trace.first().map(|round| &round.state),
            Some(&UniquenessState::Corrupted)
        );
    }

    #[test]
    fn a_charm_saves_a_corrupted_character_in_the_same_tick() {
        // Signature 100 sits past the corruption margin over stability 60
        // (80) and exactly at the uniqueness threshold, with containment
        // holding at 60. The player starts corrupted; the first state tick
        // pays its rot, the charm purifies, and uniqueness fires in the
        // same tick.
        let mut carrier = player(100, 100, 0, 60);
        carrier.state = UniquenessState::Corrupted;
        carrier.items = vec![item_with(EffectKind::Purify)];
        let mut battle = Battle::new(carrier, vec![dummy()]);
        assert_eq!(battle.resolve(), BattleResult::Stalemate);

        let first = battle.trace.first().expect("one round logged");
        assert!(matches!(first.state, UniquenessState::Unique { .. }));
        // Purification never touches the signature: it is still 100.
        assert_eq!(first.signature, 100);
        // Unique is permanent, so the save holds for the whole fight.
        assert!(
            battle
                .trace
                .iter()
                .all(|round| matches!(round.state, UniquenessState::Unique { .. }))
        );
    }

    #[test]
    fn without_a_charm_the_tick_leaves_corruption_persisting() {
        // The same corrupted character at the same signature, carrying no
        // purification item: the tick's rot is paid and the corruption
        // stays — the charm is what opens the gate.
        let mut carrier = player(100, 100, 0, 60);
        carrier.state = UniquenessState::Corrupted;
        let mut battle = Battle::new(carrier, vec![dummy()]);
        assert_eq!(battle.resolve(), BattleResult::Stalemate);

        assert!(
            battle
                .trace
                .iter()
                .all(|round| round.state == UniquenessState::Corrupted)
        );
    }

    #[test]
    fn an_innately_poisonous_enemy_poisons_the_player() {
        let mut entry = EnemyEntry::new("Snake", 800, 1);
        entry.innate_poison = Some(poison());
        let mut battle = Battle::new(player(500, 0, 0, 80), vec![entry]);
        assert_eq!(battle.resolve(), BattleResult::Stalemate);
        // The player carries no poison item, yet it is poisoned and bleeding
        // Health past its shield.
        assert!(battle.player.combatant.poison.is_some());
        assert!(battle.player.combatant.health.current < 500);
    }

    #[test]
    fn poison_killing_an_enemy_still_grants_its_essence() {
        let mut battle = Battle::new(player(100, 0, 0, 80), vec![EnemyEntry::new("Ooze", 6, 1)]);
        // An item lands the poison before the fight proper, and the Ooze is
        // immune to the player's elemental attack, so poison is the only
        // thing that can kill it.
        battle.player.combatant.attacks = vec![attack(DamageType::Solar, 10)];
        let ooze = battle.enemies.first_mut().expect("one enemy");
        ooze.combatant.resistances.solar = DamageResponse::Immune;
        ooze.combatant.apply_poison(PoisonStatus {
            damage_per_tick: balance::POISON_DAMAGE_PER_TICK,
            rounds: balance::POISON_ROUNDS,
        });
        assert_eq!(battle.resolve(), BattleResult::Victory);
        assert_eq!(
            battle.player.stats.signature(),
            balance::DEFAULT_ENEMY_ESSENCE.solar + balance::DEFAULT_ENEMY_ESSENCE.lunar
        );
    }

    #[test]
    fn a_stalemate_stops_at_the_round_cap() {
        // Both sides are immune to the other's damage type, so neither can
        // win; the cap is what ends it.
        let mut battle = Battle::new(
            player(100, 0, 0, 80),
            vec![EnemyEntry::new("Wraith", 100, 1)],
        );
        battle.player.combatant.attacks = vec![attack(DamageType::Solar, 10)];
        battle.player.combatant.resistances.physical = DamageResponse::Immune;
        let wraith = battle.enemies.first_mut().expect("one enemy");
        wraith.combatant.resistances.solar = DamageResponse::Immune;
        assert_eq!(battle.resolve(), BattleResult::Stalemate);
        assert_eq!(battle.round, balance::MAX_BATTLE_ROUNDS);
        assert_eq!(battle.trace.len(), balance::MAX_BATTLE_ROUNDS as usize);
    }

    /// The player's strikes from one round, in the order they fired.
    fn player_strikes_of(round: &RoundLog) -> Vec<&Strike> {
        round
            .strikes
            .iter()
            .filter(|strike| strike.source == PLAYER_NAME)
            .collect()
    }

    #[test]
    fn a_mixed_loadout_counts_an_immunity_out() {
        // The Golem shrugs off physical entirely, so the player's physical
        // attack is nullified and the solar one is what does the work —
        // chewing the magical shield instead.
        //
        // Tanky enough to outlast the round cap, so the fight is still
        // running when the trace is read.
        let mut golem = EnemyEntry::new("Golem", 900, 1);
        golem.resistances.physical = DamageResponse::Immune;
        let mut battle = Battle::new(player(500, 0, 0, 80), vec![golem]);
        battle.player.combatant.attacks = vec![
            attack(DamageType::Physical, 10),
            attack(DamageType::Solar, 10),
        ];
        assert_eq!(battle.resolve(), BattleResult::Stalemate);

        let fired = player_strikes_of(battle.trace.first().expect("one round logged"));
        assert_eq!(fired.len(), 2);
        // The physical attack is nullified outright: nothing reaches the
        // Golem, so neither shield nor Health moves.
        assert_eq!(
            fired.first().map(|strike| strike.damage),
            Some(DamageReport {
                health: 0,
                shield: 0,
                power: 0
            })
        );
        // The solar one lands past the broken magical shield: 13 power, 8
        // absorbed, 5 through to Health.
        assert_eq!(
            fired.get(1).map(|strike| strike.damage),
            Some(DamageReport {
                health: 5,
                shield: 8,
                power: 13
            })
        );

        let golem = battle.enemies.first().expect("the golem survived");
        // Broken by the solar attack.
        assert_eq!(golem.combatant.magical_shield.current, 0);
        // Untouched: the physical attack never got past the immunity, so the
        // shield it would have taken is still standing.
        assert_eq!(golem.combatant.physical_shield.current, 8);
    }

    #[test]
    fn a_kill_carries_the_rest_of_the_volley_onto_the_next_enemy() {
        // Two attacks in one round: the first drops the frontmost rat, and
        // the second re-targets the bat instead of fizzling on a corpse.
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![
                EnemyEntry::new("Rat", 4, 1),
                // Both attacks keep landing on the bat, so it has to outlast
                // the round cap at two strikes a round.
                EnemyEntry::new("Bat", 2000, 1),
            ],
        );
        battle.player.combatant.attacks = vec![
            attack(DamageType::Physical, 10),
            attack(DamageType::Physical, 10),
        ];
        assert_eq!(battle.resolve(), BattleResult::Stalemate);

        let first = battle.trace.first().expect("one round logged");
        let fired = player_strikes_of(first);
        assert_eq!(fired.len(), 2);
        // The second attack hit a living target — a full 8-point shield and
        // 5 carried through to Health. Had it fizzled on the dead rat, the
        // volley would have logged only the first strike.
        assert_eq!(
            fired.get(1).map(|strike| strike.damage),
            Some(DamageReport {
                health: 5,
                shield: 8,
                power: 13
            })
        );
        // One kill, and the bat is the survivor.
        assert_eq!(first.enemies_remaining, 1);
        assert_eq!(
            battle.enemies.first().map(|enemy| enemy.entry.name),
            Some("Bat")
        );
    }

    #[test]
    fn each_attack_meets_the_targets_resistance_for_its_own_type() {
        // The Wraith resists solar but not physical, so the same loadout is
        // reduced on one attack and full on the other.
        let mut wraith = EnemyEntry::new("Wraith", 1200, 1);
        wraith.resistances.solar = DamageResponse::Resistant(5);
        let mut battle = Battle::new(player(500, 0, 0, 80), vec![wraith]);
        battle.player.combatant.attacks = vec![
            attack(DamageType::Physical, 10),
            attack(DamageType::Solar, 10),
        ];
        assert_eq!(battle.resolve(), BattleResult::Stalemate);

        let fired = player_strikes_of(battle.trace.first().expect("one round logged"));
        // Physical is untouched by the resistance: 13 power, 8 absorbed by
        // the shield, 5 through to Health.
        assert_eq!(
            fired.first().map(|strike| strike.damage),
            Some(DamageReport {
                health: 5,
                shield: 8,
                power: 13
            })
        );
        // Solar loses 5 to resistance up front, and the 8 that remain are
        // swallowed whole by the magical shield.
        assert_eq!(
            fired.get(1).map(|strike| strike.damage),
            Some(DamageReport {
                health: 0,
                shield: 8,
                power: 8
            })
        );
    }

    #[test]
    fn an_enemy_fires_its_whole_loadout_at_the_player() {
        // The Viper brings a bite and a venom coat: both land, and the
        // poison is the one that ignores the player's shields.
        let mut viper = EnemyEntry::new("Viper", 800, 4);
        viper.attacks = vec![
            attack(DamageType::Physical, 4),
            attack(DamageType::Poison, 3),
        ];
        let mut battle = Battle::new(player(500, 0, 0, 80), vec![viper]);
        assert_eq!(battle.resolve(), BattleResult::Stalemate);

        let first = battle.trace.first().expect("one round logged");
        let viper: Vec<&Strike> = first
            .strikes
            .iter()
            .filter(|strike| strike.source == "Viper")
            .collect();
        let reports: Vec<DamageReport> = viper.iter().map(|strike| strike.damage).collect();
        assert_eq!(
            reports,
            [
                // The bite: absorbed by the physical shield.
                DamageReport {
                    health: 0,
                    shield: 4,
                    power: 4
                },
                // The venom: straight past both shields onto Health.
                DamageReport {
                    health: 3,
                    shield: 0,
                    power: 3
                },
            ]
        );
    }

    /// An item carrying one effect, at full condition and no energy modifier,
    /// so a test varies the effect and nothing else. Singularity never
    /// completes (threshold 0), so the fixture stays out of set-bonus math.
    fn item_with(kind: EffectKind) -> Item {
        Item {
            archetype: ItemArchetype::Physical,
            condition: 100,
            effects: vec![ItemEffect { kind, when: None }],
            energy_modifier: 0,
            set: SetId::Singularity,
            slot: Some(Slot::Body),
            two_handed: false,
        }
    }

    /// A focused player — stability 80 against an empty signature, which caps
    /// the energy factor at +250 per-mille — carrying `items`.
    fn carrying(items: Vec<Item>) -> PlayerCombatant {
        PlayerCombatant {
            items,
            ..player(500, 0, 0, 80)
        }
    }

    /// The same focused player, additionally carrying `packed` in the pack —
    /// the active-use tests vary the pack and nothing else.
    fn carrying_pack(items: Vec<Item>, packed: Vec<Item>) -> PlayerCombatant {
        PlayerCombatant {
            pack: packed,
            ..carrying(items)
        }
    }

    /// A tanky foe with no shields and no attack of its own, so every point of
    /// power the player brings lands on Health and nothing else moves.
    fn dummy() -> EnemyEntry {
        let mut dummy = EnemyEntry::new("Dummy", 900, 0);
        dummy.magical_shield = 0;
        dummy.physical_shield = 0;
        dummy
    }

    /// Pins every enemy's chance profile inert. The shipped enemy profile is
    /// non-zero placeholders (Craig 2026-12-15), so a test that pins a
    /// player-side rule — or an enemy-side rule on one slot — sets the foe
    /// profile it needs instead of inheriting the formation default.
    fn inert_enemies(battle: &mut Battle) {
        for enemy in &mut battle.enemies {
            enemy.combatant.chances = Chances::default();
        }
    }

    /// A rebuild gated on the physical shield dropping below 4.
    fn gated_rebuild() -> Item {
        Item {
            archetype: ItemArchetype::Physical,
            condition: 100,
            effects: vec![ItemEffect {
                kind: EffectKind::RebuildShield {
                    amount: 3,
                    which: ShieldKind::Physical,
                },
                when: Some(items::Condition::ShieldBelow {
                    threshold: 4,
                    which: ShieldKind::Physical,
                }),
            }],
            energy_modifier: 0,
            set: SetId::Singularity,
            slot: Some(Slot::Body),
            two_handed: false,
        }
    }

    /// A Massive Rift member with no effects of its own, so the set-bonus
    /// tests vary completion and nothing else.
    fn rift_member() -> Item {
        Item::new(
            0,
            ItemArchetype::Physical,
            SetId::MassiveRift,
            Some(Slot::Body),
        )
    }

    /// A Petrificant Guard member with no effects of its own.
    fn petrificant_member() -> Item {
        Item::new(
            0,
            ItemArchetype::Physical,
            SetId::Petrificant,
            Some(Slot::Body),
        )
    }

    #[test]
    fn a_granted_attack_fires_with_the_volley() {
        // The Golem shrugs off physical entirely, so the strike the item
        // grants is the only one that can reach it.
        let mut golem = EnemyEntry::new("Golem", 900, 0);
        golem.resistances.physical = DamageResponse::Immune;
        let mut battle = Battle::new(
            carrying(vec![item_with(EffectKind::GrantAttack(Attack {
                damage_type: DamageType::Solar,
                potency: 10,
            }))]),
            vec![golem],
        );
        assert_eq!(battle.resolve(), BattleResult::Stalemate);

        let fired = player_strikes_of(battle.trace.first().expect("one round logged"));
        assert_eq!(fired.len(), 2);
        // The player's own physical strike is nullified by the immunity...
        assert_eq!(fired.first().map(|strike| strike.damage.power), Some(0));
        // ...and the granted solar one lands: 13 power against the full
        // 8-point magical shield, 5 through to Health.
        assert_eq!(
            fired.get(1).map(|strike| strike.damage),
            Some(DamageReport {
                health: 5,
                shield: 8,
                power: 13
            })
        );
    }

    #[test]
    fn a_potency_item_raises_the_volley() {
        // Stability 80 against an empty signature caps the energy factor at
        // +250 per-mille, so a 10-potency strike lands as 13.
        let mut bare = Battle::new(carrying(Vec::new()), vec![dummy()]);
        assert_eq!(bare.resolve(), BattleResult::Stalemate);
        assert_eq!(
            player_strikes_of(bare.trace.first().expect("one round logged"))
                .first()
                .map(|strike| strike.damage),
            Some(DamageReport {
                health: 13,
                shield: 0,
                power: 13
            })
        );

        // Stacking another +250 per-mille on the same factor lands 15, with
        // no new math path: one additive term inside the existing `scale`.
        let mut empowered = Battle::new(
            carrying(vec![item_with(EffectKind::Potency(250))]),
            vec![dummy()],
        );
        assert_eq!(empowered.resolve(), BattleResult::Stalemate);
        assert_eq!(
            player_strikes_of(empowered.trace.first().expect("one round logged"))
                .first()
                .map(|strike| strike.damage),
            Some(DamageReport {
                health: 15,
                shield: 0,
                power: 15
            })
        );
    }

    #[test]
    fn an_innate_ability_raises_the_volley() {
        // An awakened potency folds through the same additive per-mille path
        // an item effect uses: stability 80 caps the energy factor at +250,
        // and the innate's +100 lifts the 10-potency strike from 13 to 14 —
        // no new math path. The grant is not an item, so it occupies no
        // weight and nothing can degrade it.
        let awakened = PlayerCombatant {
            innates: vec![InnateAbility {
                blurb: "+10% attack potency",
                name: "Test Mark",
                potency_permilles: balance::INNATE_POTENCY_PERMILLES,
                stability: 0,
            }],
            ..player(500, 0, 0, 80)
        };
        let mut battle = Battle::new(awakened, vec![dummy()]);
        assert_eq!(battle.resolve(), BattleResult::Stalemate);
        assert_eq!(
            player_strikes_of(battle.trace.first().expect("one round logged"))
                .first()
                .map(|strike| strike.damage.power),
            Some(14)
        );
        // The bare player from the same stats lands one point lower.
        let mut bare = Battle::new(carrying(Vec::new()), vec![dummy()]);
        assert_eq!(bare.resolve(), BattleResult::Stalemate);
        assert_eq!(
            player_strikes_of(bare.trace.first().expect("one round logged"))
                .first()
                .map(|strike| strike.damage.power),
            Some(13)
        );
    }

    #[test]
    fn stacked_potency_items_stop_at_the_cap() {
        // Two items at the cap would stack to +1000 per-mille; the cap holds
        // them at +500, which is where one alone lands.
        let mut capped = Battle::new(
            carrying(vec![
                item_with(EffectKind::Potency(balance::MAX_ITEM_POTENCY_PERMILLES)),
                item_with(EffectKind::Potency(balance::MAX_ITEM_POTENCY_PERMILLES)),
            ]),
            vec![dummy()],
        );
        assert_eq!(capped.resolve(), BattleResult::Stalemate);
        // +250 energy factor plus the capped +500 from items: 18.
        assert_eq!(
            player_strikes_of(capped.trace.first().expect("one round logged"))
                .first()
                .map(|strike| strike.damage.power),
            Some(18)
        );
    }

    #[test]
    fn a_matched_set_grants_its_affinity_bonus() {
        // Balanced Alignment needs one physical and one magic item. Neither
        // carries a potency effect, so the only lift over a bare player is the
        // affinity's +150 per-mille: the capped energy factor 250 plus 150
        // scales a 10-potency strike to 14 (from 13 bare).
        let mut matched = Battle::new(
            carrying(vec![
                Item::new(
                    0,
                    ItemArchetype::Physical,
                    SetId::Singularity,
                    Some(Slot::Body),
                ),
                Item::new(
                    0,
                    ItemArchetype::Magic,
                    SetId::Singularity,
                    Some(Slot::Body),
                ),
            ]),
            vec![dummy()],
        );
        assert_eq!(matched.resolve(), BattleResult::Stalemate);
        assert_eq!(
            player_strikes_of(matched.trace.first().expect("one round logged"))
                .first()
                .map(|strike| strike.damage.power),
            Some(14)
        );

        // Two physical items match no affinity, so the strike lands at the
        // bare player's 13 — the +1 is entirely the affinity.
        let mut unmatched = Battle::new(
            carrying(vec![
                Item::new(
                    0,
                    ItemArchetype::Physical,
                    SetId::Singularity,
                    Some(Slot::Body),
                ),
                Item::new(
                    0,
                    ItemArchetype::Physical,
                    SetId::Singularity,
                    Some(Slot::Body),
                ),
            ]),
            vec![dummy()],
        );
        assert_eq!(unmatched.resolve(), BattleResult::Stalemate);
        assert_eq!(
            player_strikes_of(unmatched.trace.first().expect("one round logged"))
                .first()
                .map(|strike| strike.damage.power),
            Some(13)
        );
    }

    #[test]
    fn a_carried_potency_item_folds_its_effect_as_aura() {
        // The same +250 per-mille carried in the pack instead of equipped
        // joins the same additive path: the 10-potency strike lands at 15,
        // exactly as the equipped item does (design decision 3, `backpack`).
        let carried = PlayerCombatant {
            pack: vec![Item {
                slot: None,
                ..item_with(EffectKind::Potency(250))
            }],
            ..carrying(Vec::new())
        };
        let mut battle = Battle::new(carried, vec![dummy()]);
        assert_eq!(battle.resolve(), BattleResult::Stalemate);
        assert_eq!(
            player_strikes_of(battle.trace.first().expect("one round logged"))
                .first()
                .map(|strike| strike.damage.power),
            Some(15)
        );
    }

    #[test]
    fn a_carried_pair_matches_no_affinity() {
        // Carried items contribute no loadout identity: a physical and a
        // magic item in the pack match no affinity, so the strike lands at
        // the bare player's 13 — the equipped pair lands at 14.
        let packed = PlayerCombatant {
            pack: vec![
                Item::new(0, ItemArchetype::Physical, SetId::Singularity, None),
                Item::new(0, ItemArchetype::Magic, SetId::Singularity, None),
            ],
            ..carrying(Vec::new())
        };
        let mut battle = Battle::new(packed, vec![dummy()]);
        assert_eq!(battle.resolve(), BattleResult::Stalemate);
        assert_eq!(
            player_strikes_of(battle.trace.first().expect("one round logged"))
                .first()
                .map(|strike| strike.damage.power),
            Some(13)
        );
    }

    #[test]
    fn a_completed_set_folds_its_potency_into_the_strikes() {
        // Two Massive Rift members complete the set: its +200 per-mille
        // rides the same additive path as the affinity, on top of the capped
        // energy factor. Two physical members match no affinity, so the whole
        // lift is the set's: the focused 10-potency strike lands at 15, where
        // the same pair from no set lands at 13.
        let mut rift = Battle::new(carrying(vec![rift_member(), rift_member()]), vec![dummy()]);
        assert_eq!(rift.resolve(), BattleResult::Stalemate);
        assert_eq!(
            player_strikes_of(rift.trace.first().expect("one round logged"))
                .first()
                .map(|strike| strike.damage.power),
            Some(15)
        );
    }

    #[test]
    fn a_completed_set_folds_its_resistance_into_the_profile() {
        // Two Petrificant members complete the set before the first round:
        // its +4 physical resistance lands on the profile the mitigation
        // math reads.
        let battle = Battle::new(
            carrying(vec![petrificant_member(), petrificant_member()]),
            vec![dummy()],
        );
        assert_eq!(
            battle
                .player
                .combatant
                .resistances
                .response(DamageType::Physical),
            DamageResponse::Resistant(
                balance::DEFAULT_RESISTANCE + balance::PETRIFICANT_RESISTANCE
            )
        );
        // A type no completed set covers is untouched.
        assert_eq!(
            battle
                .player
                .combatant
                .resistances
                .response(DamageType::Solar),
            DamageResponse::Resistant(balance::DEFAULT_RESISTANCE)
        );
    }

    #[test]
    fn a_resistance_item_reduces_incoming_damage() {
        // A 10-power bite against an 8-point shield lands 2 on Health...
        let mut bare = Battle::new(
            carrying(Vec::new()),
            vec![EnemyEntry::new("Brute", 900, 10)],
        );
        assert_eq!(bare.resolve(), BattleResult::Stalemate);
        assert_eq!(
            bare.trace.first().expect("one round logged").player_health,
            498
        );

        // ...and a +4 physical resistance item takes 4 off the front, so the
        // shield swallows the whole hit and Health is untouched.
        let mut guarded = Battle::new(
            carrying(vec![item_with(EffectKind::Resistance {
                amount: 4,
                damage_type: DamageType::Physical,
            })]),
            vec![EnemyEntry::new("Brute", 900, 10)],
        );
        assert_eq!(guarded.resolve(), BattleResult::Stalemate);
        assert_eq!(
            guarded
                .trace
                .first()
                .expect("one round logged")
                .player_health,
            500
        );
    }

    #[test]
    fn a_rebuild_item_restores_a_depleted_shield() {
        let mut battle = Battle::new(
            carrying(vec![item_with(EffectKind::RebuildShield {
                amount: 3,
                which: ShieldKind::Physical,
            })]),
            vec![dummy()],
        );
        // Knocked down before the first round so the item phase has a gap to
        // close; the Dummy deals no damage of its own.
        battle.player.combatant.physical_shield.current = 2;
        assert_eq!(battle.resolve(), BattleResult::Stalemate);

        let first = battle.trace.first().expect("one round logged");
        // The round log records the effect and what it actually put back.
        assert_eq!(
            first.item_triggers,
            vec![ItemTrigger {
                kind: EffectKind::RebuildShield {
                    amount: 3,
                    which: ShieldKind::Physical,
                },
                restored: 3,
                target: PLAYER_NAME.to_owned(),
            }]
        );
        assert_eq!(first.player_physical_shield, 5);
    }

    #[test]
    fn a_rebuild_item_never_exceeds_the_shield_maximum() {
        let mut battle = Battle::new(
            carrying(vec![item_with(EffectKind::RebuildShield {
                amount: 3,
                which: ShieldKind::Physical,
            })]),
            vec![dummy()],
        );
        assert_eq!(battle.resolve(), BattleResult::Stalemate);

        // The shield starts full, so there is no gap to close and nothing is
        // restored past the maximum.
        let first = battle.trace.first().expect("one round logged");
        assert_eq!(
            first
                .item_triggers
                .first()
                .expect("the effect fired")
                .restored,
            0
        );
        assert_eq!(first.player_physical_shield, 8);
    }

    #[test]
    fn a_gated_rebuild_fires_only_while_its_condition_holds() {
        let mut battle = Battle::new(carrying(vec![gated_rebuild()]), vec![dummy()]);
        battle.player.combatant.physical_shield.current = 2;
        assert_eq!(battle.resolve(), BattleResult::Stalemate);

        let first = battle.trace.first().expect("one round logged");
        // Below the threshold, the effect fires and closes 3 of the gap...
        assert_eq!(first.item_triggers.len(), 1);
        assert_eq!(first.player_physical_shield, 5);

        // ...and once the shield is back above the threshold, it waits.
        let second = battle.trace.get(1).expect("two rounds logged");
        assert_eq!(second.item_triggers.len(), 0);
        assert_eq!(second.player_physical_shield, 5);
    }

    #[test]
    fn a_gated_rebuild_is_skipped_while_its_condition_fails() {
        let mut battle = Battle::new(carrying(vec![gated_rebuild()]), vec![dummy()]);
        assert_eq!(battle.resolve(), BattleResult::Stalemate);

        // A standing shield is not below the threshold, so the effect never
        // fires and the trace stays clean.
        assert!(
            battle
                .trace
                .iter()
                .all(|round| round.item_triggers.is_empty())
        );
        assert_eq!(
            battle
                .trace
                .first()
                .expect("one round logged")
                .player_physical_shield,
            8
        );
    }

    #[test]
    fn a_poison_item_gives_the_player_a_source() {
        let mut battle = Battle::new(
            carrying(vec![item_with(EffectKind::ApplyPoison(poison()))]),
            vec![dummy()],
        );
        assert_eq!(battle.resolve(), BattleResult::Stalemate);

        let first = battle.trace.first().expect("one round logged");
        // The item phase lands the status on the frontmost foe.
        assert_eq!(
            first.item_triggers,
            vec![ItemTrigger {
                kind: EffectKind::ApplyPoison(poison()),
                restored: 0,
                target: "Dummy".to_owned(),
            }]
        );
        // From the next round on it ticks the foe's Health past both shields.
        let ticks = battle
            .trace
            .get(1)
            .expect("two rounds logged")
            .strikes
            .iter()
            .filter(|strike| strike.damage_type == DamageType::Poison)
            .count();
        assert_eq!(ticks, 1);
        let foe = battle.enemies.first().expect("the Dummy survived");
        assert!(foe.combatant.poison.is_some());
    }

    // The active-use layer (design decisions 1/4, `active-trigger-use`): the
    // pack's fire seam lands a carried trigger now with the effect's own
    // targeting, while resolution keeps the pack dormant.

    #[test]
    fn firing_a_carried_poison_poisons_the_frontmost_survivor() {
        // Arrange: a poison item in the pack, and a formation whose frontmost
        // enemy falls in the first round — the volley strikes the front, so
        // the foe behind becomes the frontmost survivor.
        let mut runt = EnemyEntry::new("Runt", 5, 0);
        runt.magical_shield = 0;
        runt.physical_shield = 0;
        let mut battle = Battle::new(
            carrying_pack(vec![], vec![item_with(EffectKind::ApplyPoison(poison()))]),
            vec![runt, dummy()],
        );
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        assert_eq!(battle.enemies.len(), 1, "the Runt fell to the volley");

        // Act: fire the pack item between rounds.
        assert!(battle.use_pack_item(0));

        // Assert: the poison lands on the frontmost survivor.
        let foe = battle.enemies.first().expect("the Dummy survived");
        assert_eq!(foe.entry.name, "Dummy");
        assert_eq!(foe.combatant.poison, Some(poison()));
    }

    #[test]
    fn firing_a_carried_rebuild_restores_the_targeted_shield() {
        // Arrange: a physical rebuild item in the pack — an amount past the
        // shield's maximum, so the fire proves the restore and the cap in one
        // pass — with the physical shield knocked down.
        let mut battle = Battle::new(
            carrying_pack(
                vec![],
                vec![item_with(EffectKind::RebuildShield {
                    amount: 10,
                    which: ShieldKind::Physical,
                })],
            ),
            vec![dummy()],
        );
        battle.player.combatant.physical_shield.current = 2;

        // Act: fire the pack item between rounds.
        assert!(battle.use_pack_item(0));

        // Assert: the targeted shield is restored toward its maximum — and
        // never past it — while the other shield is untouched.
        let shields = &battle.player.combatant;
        assert_eq!(shields.physical_shield.current, shields.physical_shield.max);
        assert_eq!(shields.magical_shield.current, shields.magical_shield.max);
    }

    #[test]
    fn a_carried_item_with_no_trigger_is_refused() {
        // Arrange: a pack carrying only a passive item, with a battle whose
        // state a fired trigger would move.
        let mut battle = Battle::new(
            carrying_pack(vec![], vec![item_with(EffectKind::Potency(10))]),
            vec![dummy()],
        );
        battle.player.combatant.physical_shield.current = 2;

        // Act + Assert: a missing index and a passive item are both refused,
        // and the battle state is unchanged.
        assert!(!battle.use_pack_item(0));
        assert!(!battle.use_pack_item(5));
        assert_eq!(battle.player.combatant.physical_shield.current, 2);
        assert_eq!(battle.round, 0);
        assert_eq!(battle.trace.len(), 0);
        let foe = battle.enemies.first().expect("the Dummy stands");
        assert!(foe.combatant.poison.is_none());
    }

    #[test]
    fn resolution_fires_equipped_triggers_but_never_pack_triggers() {
        // Arrange: the same poison item, once equipped and once carried, with
        // a foe that survives the round cap.
        let mut carried = Battle::new(
            carrying_pack(vec![], vec![item_with(EffectKind::ApplyPoison(poison()))]),
            vec![dummy()],
        );
        let mut equipped = Battle::new(
            carrying(vec![item_with(EffectKind::ApplyPoison(poison()))]),
            vec![dummy()],
        );

        // Act: resolve both battles to their ending.
        assert_eq!(carried.resolve(), BattleResult::Stalemate);
        assert_eq!(equipped.resolve(), BattleResult::Stalemate);

        // Assert: the equipped trigger fires every round as always, while the
        // pack stays dormant — only the fire seam lands a carried trigger.
        assert!(
            carried
                .trace
                .iter()
                .all(|round| round.item_triggers.is_empty())
        );
        let carried_foe = carried.enemies.first().expect("the Dummy survived");
        assert!(carried_foe.combatant.poison.is_none());
        assert!(
            equipped
                .trace
                .iter()
                .any(|round| !round.item_triggers.is_empty())
        );
        let equipped_foe = equipped.enemies.first().expect("the Dummy survived");
        assert!(equipped_foe.combatant.poison.is_some());
    }

    #[test]
    fn an_item_with_no_combat_effects_is_inert() {
        let formation = || {
            vec![
                EnemyEntry::new("Rat", 12, 3),
                EnemyEntry::new("Snake", 20, 4),
            ]
        };
        let bare = {
            let mut battle = Battle::new(player(60, 10, 5, 45), formation());
            let result = battle.resolve();
            (result, battle.round, battle.trace.clone())
        };
        // An item that carries neither combat effects nor an energy modifier
        // changes nothing at all: the energy modifier is a separate,
        // pre-existing axis that scales essence rather than fighting.
        let loaded = {
            let mut battle = Battle::new(
                PlayerCombatant {
                    items: vec![Item {
                        archetype: ItemArchetype::Physical,
                        condition: 100,
                        effects: Vec::new(),
                        energy_modifier: 0,
                        set: SetId::Singularity,
                        slot: Some(Slot::Body),
                        two_handed: false,
                    }],
                    ..player(60, 10, 5, 45)
                },
                formation(),
            );
            let result = battle.resolve();
            (result, battle.round, battle.trace.clone())
        };
        assert_eq!(bare, loaded);
    }

    #[test]
    fn resolution_is_deterministic() {
        let formation = || {
            vec![
                EnemyEntry::new("Rat", 12, 3),
                EnemyEntry::new("Snake", 20, 4),
            ]
        };
        let first = {
            let mut battle = Battle::new(player(60, 10, 5, 45), formation());
            let result = battle.resolve();
            (result, battle.round, battle.trace.clone())
        };
        let second = {
            let mut battle = Battle::new(player(60, 10, 5, 45), formation());
            let result = battle.resolve();
            (result, battle.round, battle.trace.clone())
        };
        assert_eq!(first, second);
    }

    /// A near-death player on a 60 Health budget — below the auto-drink
    /// threshold — carrying the starting kit, against a heavy hitter whose
    /// first blow would kill an undrinking player.
    fn near_death_player() -> PlayerCombatant {
        let mut player = player(5, 0, 0, 80);
        player.combatant.health.max = 60;
        player.potions = potions::starting_kit();
        player
    }

    #[test]
    fn the_readied_potency_buff_raises_attack_power_for_the_battle() {
        // The +200 per-mille buff joins the additive path the item bonuses
        // use: the focused player's 10-potency strike lands at 15 instead of
        // the bare 13 — and it does not decay round over round.
        let buffed = PlayerCombatant {
            potency_buff: balance::POTENCY_POTION_PERMILLES,
            ..player(500, 0, 0, 80)
        };
        let mut battle = Battle::new(buffed, vec![dummy()]);
        assert_eq!(battle.resolve(), BattleResult::Stalemate);
        let powers = |index: usize| {
            player_strikes_of(battle.trace.get(index).expect("round logged"))
                .first()
                .map(|strike| strike.damage.power)
        };
        assert_eq!(powers(0), Some(15));
        assert_eq!(powers(1), Some(15));
    }

    #[test]
    fn the_autobattler_drinks_before_the_enemy_phase_when_near_death() {
        // A 5 Health player below the threshold drinks the kit's healing
        // potion before the enemy phase: +20 lands first, then the brute's
        // blow takes 7 past the broken shield — the drink is what keeps the
        // player alive past round one.
        let mut battle = Battle::new(near_death_player(), vec![EnemyEntry::new("Brute", 900, 15)]);
        battle.resolve();
        let round = battle.trace.first().expect("one round logged");
        assert_eq!(round.auto_drinks, vec![AutoDrink { restored: 20 }]);
        // 5 + 20 restored, then 15 power minus the 8-point shield: 18.
        assert_eq!(round.player_health, 18);
        assert!(potions::find_healing(&battle.player.potions).is_none());
        // An undrinking player would have fallen in round one.
        assert!(battle.round > 1);
    }

    #[test]
    fn no_auto_drink_at_or_above_the_threshold() {
        // Exactly at the threshold (18 of 60): round one does not drink,
        // and the brute's blow lands on the carried Health directly. (Later
        // rounds may drink once Health falls below the threshold — that is
        // the policy working, not an edge case.)
        let mut player = near_death_player();
        player.combatant.health.current = 18;
        let mut battle = Battle::new(player, vec![EnemyEntry::new("Brute", 900, 15)]);
        battle.resolve();
        let round = battle.trace.first().expect("one round logged");
        assert_eq!(round.auto_drinks, Vec::new());
        assert_eq!(round.player_health, 11);
    }

    #[test]
    fn no_auto_drink_without_a_healing_potion() {
        // Near death but carrying no healing potion: nothing drinks, and
        // the brute's blow ends the run in round one.
        let mut player = near_death_player();
        player.potions = vec![Potion::new(PotionId::Purifying)];
        let mut battle = Battle::new(player, vec![EnemyEntry::new("Brute", 900, 15)]);
        let result = battle.resolve();
        assert_eq!(result, BattleResult::Defeat);
        assert_eq!(battle.round, 1);
        assert!(
            battle
                .trace
                .first()
                .is_some_and(|round| round.auto_drinks.is_empty())
        );
    }

    #[test]
    fn no_auto_drink_with_autobattling_off() {
        // The setting suppresses the policy even below the threshold with a
        // potion carried (design decision 6).
        let mut player = near_death_player();
        player.autobattle = false;
        let mut battle = Battle::new(player, vec![EnemyEntry::new("Brute", 900, 15)]);
        let result = battle.resolve();
        assert_eq!(result, BattleResult::Defeat);
        assert!(
            battle
                .trace
                .first()
                .is_some_and(|round| round.auto_drinks.is_empty())
        );
        assert!(potions::find_healing(&battle.player.potions).is_some());
    }

    #[test]
    fn auto_drink_outcomes_are_deterministic() {
        // The same state and potions replay the same trace: the policy is a
        // pure function of the battle state.
        let first = {
            let mut battle =
                Battle::new(near_death_player(), vec![EnemyEntry::new("Brute", 900, 15)]);
            let result = battle.resolve();
            (result, battle.round, battle.trace.clone())
        };
        let second = {
            let mut battle =
                Battle::new(near_death_player(), vec![EnemyEntry::new("Brute", 900, 15)]);
            let result = battle.resolve();
            (result, battle.round, battle.trace.clone())
        };
        assert_eq!(first, second);
    }

    // The combat-agency layer (design decisions 1–4a): the designation, the
    // single-round seam, between-round drinking, and the pause-and-queue.

    #[test]
    fn a_designation_redirects_the_volley_and_persists_across_rounds() {
        // The Bat stands behind the frontmost Rat. The designation points at
        // the Bat, so the volley chews it instead of the Rat — and the
        // designation holds into the next round unchanged.
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Rat", 4, 1), EnemyEntry::new("Bat", 800, 1)],
        );
        battle.designate(1);
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        // The Rat survived a round it would otherwise have died in: the
        // undirected volley lands 13 power on its 4 Health past the shield.
        assert_eq!(battle.enemies.len(), 2);
        // The Bat took the hit instead: shield broken, 5 through to Health.
        let bat = battle
            .enemies
            .iter()
            .find(|foe| foe.id == 1)
            .expect("the Bat");
        assert_eq!(bat.combatant.magical_shield.current, 8);
        assert_eq!(bat.combatant.physical_shield.current, 0);
        assert_eq!(bat.combatant.health.current, 795);
        // The designation persists across the round boundary.
        assert_eq!(battle.designated_target, Some(1));
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        assert_eq!(battle.designated_target, Some(1));
        let bat = battle
            .enemies
            .iter()
            .find(|foe| foe.id == 1)
            .expect("the Bat");
        // The broken shield no longer absorbs: the full 13 lands.
        assert_eq!(bat.combatant.health.current, 782);
        // Clearing it returns the volley to the frontmost-first rule: the
        // Rat is what falls next.
        battle.clear_designation();
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        assert_eq!(battle.designated_target, None);
        assert_eq!(
            battle.enemies.first().map(|foe| foe.entry.name),
            Some("Bat")
        );
    }

    #[test]
    fn a_fallen_designation_clears_to_the_frontmost_rule() {
        // The designation points at the back Rat; when it falls the
        // designation is absent, and the next volley targets the frontmost
        // survivor (the Bat) with no special-casing.
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Bat", 800, 1), EnemyEntry::new("Rat", 4, 1)],
        );
        battle.designate(1);
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        assert_eq!(battle.designated_target, None);
        assert_eq!(battle.enemies.len(), 1);
        assert_eq!(
            battle.enemies.first().map(|foe| foe.entry.name),
            Some("Bat")
        );
    }

    #[test]
    fn a_killed_designation_carries_the_volley_onto_the_frontmost() {
        // Two attacks, the designation on the back Rat: the first kills it,
        // and the kill carries the second onto the frontmost survivor exactly
        // as the frontmost rule's carry does.
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![
                EnemyEntry::new("Bat", 2000, 1),
                EnemyEntry::new("Rat", 4, 1),
            ],
        );
        battle.player.combatant.attacks = vec![
            attack(DamageType::Physical, 10),
            attack(DamageType::Physical, 10),
        ];
        battle.designate(1);
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        // Both strikes landed on living targets: the Bat's shield broke on
        // the first and the second carried 5 through to Health.
        let bat = battle.enemies.first().expect("the Bat");
        assert_eq!(bat.combatant.physical_shield.current, 0);
        assert_eq!(bat.combatant.health.current, 1995);
    }

    #[test]
    fn designation_outcomes_are_deterministic() {
        // The same designation replays the same trace.
        let formation = || {
            vec![
                EnemyEntry::new("Rat", 12, 3),
                EnemyEntry::new("Snake", 20, 4),
            ]
        };
        let first = {
            let mut battle = Battle::new(player(60, 10, 5, 45), formation());
            battle.designate(1);
            let result = battle.resolve();
            (result, battle.round, battle.trace.clone())
        };
        let second = {
            let mut battle = Battle::new(player(60, 10, 5, 45), formation());
            battle.designate(1);
            let result = battle.resolve();
            (result, battle.round, battle.trace.clone())
        };
        assert_eq!(first, second);
    }

    #[test]
    fn stepping_a_battle_round_by_round_matches_resolving_it_whole() {
        // The determinism guarantee the seam exists for: the same battle
        // stepped one round at a time produces the same trace and result as
        // `Battle::resolve` from the same state.
        let formation = || {
            vec![
                EnemyEntry::new("Rat", 12, 3),
                EnemyEntry::new("Snake", 20, 4),
            ]
        };
        let whole = {
            let mut battle = Battle::new(player(60, 10, 5, 45), formation());
            let result = battle.resolve();
            (result, battle.round, battle.trace.clone())
        };
        let stepped = {
            let mut battle = Battle::new(player(60, 10, 5, 45), formation());
            let mut outcome = RoundOutcome::Ongoing;
            while outcome == RoundOutcome::Ongoing {
                outcome = battle.resolve_round();
            }
            (
                BattleResult::from(outcome),
                battle.round,
                battle.trace.clone(),
            )
        };
        assert_eq!(whole, stepped);
    }

    #[test]
    fn the_three_resolution_modes_agree_on_trace_and_result() {
        // The determinism guarantee in its strongest form (design decision
        // 1, `incremental-battle-stepping`): from one starting state, driving
        // the battle exchange by exchange, round by round, or whole leaves
        // the same per-round log, the same round count, and the same result.
        let formation = || {
            vec![
                EnemyEntry::new("Rat", 12, 3),
                EnemyEntry::new("Snake", 20, 4),
            ]
        };
        let make = || Battle::new(player(60, 10, 5, 45), formation());

        let whole = {
            let mut battle = make();
            let result = battle.resolve();
            (result, battle.round, battle.trace.clone())
        };
        let per_round = {
            let mut battle = make();
            let mut outcome = RoundOutcome::Ongoing;
            while outcome == RoundOutcome::Ongoing {
                outcome = battle.resolve_round();
            }
            (
                BattleResult::from(outcome),
                battle.round,
                battle.trace.clone(),
            )
        };
        let per_exchange = {
            let mut battle = make();
            let mut outcome = RoundOutcome::Ongoing;
            while outcome == RoundOutcome::Ongoing {
                outcome = match battle.step() {
                    StepOutcome::Exchange(_) => RoundOutcome::Ongoing,
                    StepOutcome::RoundComplete(round) => round,
                };
            }
            (
                BattleResult::from(outcome),
                battle.round,
                battle.trace.clone(),
            )
        };

        // Guard against a vacuous pass: the fight must span several rounds so
        // the between-round seam is exercised, not just one round's interior.
        assert!(
            whole.1 > 1,
            "the battle should span multiple rounds, got {}",
            whole.1
        );
        assert_eq!(whole, per_round);
        assert_eq!(whole, per_exchange);
    }

    #[test]
    fn a_between_round_heal_restores_health_capped_at_the_maximum() {
        // The agency drink heals through the same cap: the gap closes up to
        // the maximum and the potion leaves the belt.
        let mut carrier = player(60, 0, 0, 80);
        carrier.combatant.health.current = 30;
        let mut battle = Battle::new(carrier, vec![dummy()]);
        battle.player.potions = vec![Potion::new(PotionId::Healing)];
        assert!(battle.drink(0));
        assert_eq!(battle.player.combatant.health.current, 50);
        assert_eq!(battle.player.potions, Vec::new());
        // A full Health bar restores nothing, and a past-the-end index is
        // refused without spending.
        battle.player.potions = vec![Potion::new(PotionId::Healing)];
        battle.player.combatant.health.current = battle.player.combatant.health.max;
        assert!(battle.drink(0));
        assert_eq!(battle.player.combatant.health.current, 60);
        assert!(!battle.drink(9));
    }

    #[test]
    fn a_between_round_purify_cleanses_the_corrupted_state() {
        let mut carrier = player(100, 0, 0, 60);
        carrier.state = UniquenessState::Corrupted;
        carrier.potions = vec![Potion::new(PotionId::Purifying)];
        let mut battle = Battle::new(carrier, vec![dummy()]);
        assert!(battle.drink(0));
        assert_eq!(battle.player.state, UniquenessState::Blank);
        assert_eq!(battle.player.potions, Vec::new());
    }

    #[test]
    fn a_between_round_potency_buff_colors_the_remaining_rounds() {
        // The drink readies the buff through the same additive path the
        // between-wave use feeds: the volley lands buffed from that round on
        // — and a fresh battle's player carries no buff (it dies with the
        // battle, design decision 3).
        let mut battle = Battle::new(player(500, 0, 0, 80), vec![dummy()]);
        battle.player.potions = vec![Potion::new(PotionId::Potency)];
        assert!(battle.drink(0));
        assert_eq!(
            battle.player.potency_buff,
            balance::POTENCY_POTION_PERMILLES
        );
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let powers = |index: usize| {
            player_strikes_of(battle.trace.get(index).expect("round logged"))
                .first()
                .map(|strike| strike.damage.power)
        };
        assert_eq!(powers(0), Some(15));
        assert_eq!(powers(1), Some(15));

        let mut fresh = Battle::new(player(500, 0, 0, 80), vec![dummy()]);
        assert_eq!(fresh.resolve_round(), RoundOutcome::Ongoing);
        assert_eq!(
            player_strikes_of(fresh.trace.first().expect("one round logged"))
                .first()
                .map(|strike| strike.damage.power),
            Some(13)
        );
    }

    #[test]
    fn a_queued_potency_buff_colors_the_next_turns_volley() {
        // Queued before the round, the potion is consumed from the belt now
        // and applies at the start of the character's turn — before the
        // strikes — so the round's volley lands buffed and the round log
        // records the application.
        let mut battle = Battle::new(player(500, 0, 0, 80), vec![dummy()]);
        battle.player.potions = vec![Potion::new(PotionId::Potency)];
        assert!(battle.queue_potion(0));
        assert_eq!(battle.player.potions, Vec::new());
        assert!(battle.queued_potion.is_some());
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        // The slot is spent: the next round's volley is unbuffed again.
        assert!(battle.queued_potion.is_none());
        let first = battle.trace.first().expect("one round logged");
        assert_eq!(
            first.queued_drinks,
            vec![QueuedDrink {
                potion: PotionId::Potency,
                restored: 0,
            }]
        );
        assert_eq!(
            player_strikes_of(first)
                .first()
                .map(|strike| strike.damage.power),
            Some(15)
        );
    }

    #[test]
    fn queuing_while_a_potion_is_queued_is_refused() {
        // The single slot: the second queue leaves the belt and the existing
        // queue unchanged.
        let mut battle = Battle::new(player(500, 0, 0, 80), vec![dummy()]);
        battle.player.potions = vec![
            Potion::new(PotionId::Potency),
            Potion::new(PotionId::Healing),
        ];
        assert!(battle.queue_potion(0));
        let queued = battle.queued_potion;
        assert!(!battle.queue_potion(1));
        assert_eq!(battle.queued_potion, queued);
        // The refused queue did not touch the belt: only the first potion
        // left it.
        assert_eq!(battle.player.potions.len(), 1);
    }

    #[test]
    fn a_queued_heal_above_the_threshold_suppresses_the_auto_drink() {
        // The near-death player queues a heal: it lands before the strikes
        // and lifts Health above the threshold, so the policy's backstop sip
        // does not fire for that round — no special-casing, the policy simply
        // reads the healed Health.
        let mut battle = Battle::new(near_death_player(), vec![EnemyEntry::new("Brute", 900, 15)]);
        assert!(battle.queue_potion(0));
        battle.resolve_round();
        let round = battle.trace.first().expect("one round logged");
        assert_eq!(
            round.queued_drinks,
            vec![QueuedDrink {
                potion: PotionId::Healing,
                restored: 20,
            }]
        );
        assert_eq!(round.auto_drinks, Vec::new());
        // 5 + 20 healed, then the brute's 15 power past the 8-point shield.
        assert_eq!(round.player_health, 18);
    }

    #[test]
    fn a_queued_heal_still_below_the_threshold_lets_the_policy_fire() {
        // A bigger Health budget lifts the threshold with it: the queued heal
        // lands below it and the policy drinks later in the same round.
        let mut player = player(5, 0, 0, 80);
        player.combatant.health.max = 100;
        player.potions = vec![
            Potion::new(PotionId::Healing),
            Potion::new(PotionId::Healing),
        ];
        let mut battle = Battle::new(player, vec![EnemyEntry::new("Brute", 900, 15)]);
        assert!(battle.queue_potion(0));
        battle.resolve_round();
        let round = battle.trace.first().expect("one round logged");
        assert_eq!(round.queued_drinks.len(), 1);
        assert_eq!(round.auto_drinks, vec![AutoDrink { restored: 20 }]);
        // 5 + 20 queued + 20 policy, then the brute's 15 past the shield.
        assert_eq!(round.player_health, 38);
    }

    #[test]
    fn queued_potion_outcomes_are_deterministic() {
        // The same queue replays the same trace.
        let first = {
            let mut battle =
                Battle::new(near_death_player(), vec![EnemyEntry::new("Brute", 900, 15)]);
            battle.queue_potion(0);
            let result = battle.resolve();
            (result, battle.round, battle.trace.clone())
        };
        let second = {
            let mut battle =
                Battle::new(near_death_player(), vec![EnemyEntry::new("Brute", 900, 15)]);
            battle.queue_potion(0);
            let result = battle.resolve();
            (result, battle.round, battle.trace.clone())
        };
        assert_eq!(first, second);
    }

    // The retreat layer (design decisions 1/2/4, `retreat`): the seam's
    // ending, the dropped between-round state, and the never-resolved rule.

    #[test]
    fn a_retreat_ends_the_battle_mid_fight_and_drops_the_designation_and_queue() {
        // Between rounds — one round resolved, the Bat still standing — the
        // player designates and queues, then retreats.
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Rat", 4, 1), EnemyEntry::new("Bat", 800, 1)],
        );
        battle.player.potions = vec![Potion::new(PotionId::Potency)];
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        battle.designate(1);
        assert!(battle.queue_potion(0));
        let trace_len = battle.trace.len();

        battle.retreat();

        // The battle is ended: no further rounds resolve, and the trace ends
        // mid-fight exactly as the rounds left it.
        assert!(battle.ended);
        assert_eq!(battle.trace.len(), trace_len);
        assert_eq!(battle.round, 1);
        // Neither side was eliminated.
        assert!(!battle.enemies.is_empty());
        assert!(battle.player.combatant.health.current > 0);
        // The between-round state is dropped with the fight.
        assert_eq!(battle.designated_target, None);
        assert!(battle.queued_potion.is_none());
    }

    #[test]
    fn resolution_alone_never_yields_a_retreat() {
        // Design decision 4: the retreat ending is reachable only through the
        // explicit seam. Every round outcome maps to a resolved ending, and
        // no resolution path produces `Retreated`.
        for outcome in [
            RoundOutcome::Defeat,
            RoundOutcome::Ongoing,
            RoundOutcome::Stalemate,
            RoundOutcome::Victory,
        ] {
            assert_ne!(BattleResult::from(outcome), BattleResult::Retreated);
        }
        // The resolved endings of a real fight stay resolved: the same
        // formation resolves the same way with no retreat involved.
        let mut battle = Battle::new(
            player(100, 0, 0, 80),
            vec![EnemyEntry::new("Rat", 4, 1), EnemyEntry::new("Bat", 4, 1)],
        );
        assert_eq!(battle.resolve(), BattleResult::Victory);
        assert!(!battle.ended);
    }

    // The chance layer (`combat-rng`, design D2–D7): the seeded stream, the
    // loadout fold, the fixed roll order, and the crit, dodge, stun, and
    // counter mechanics on both sides.

    /// A seeded battle with the given chance profile on both sides: the
    /// player folds the profile from carried items, the formation copies it.
    fn chance_battle(seed: u64, player_chances: Chances, foe_chances: Chances) -> Battle {
        let mut battle = Battle::new_with_seed(
            PlayerCombatant {
                items: vec![
                    item_with(EffectKind::CritChance(player_chances.crit_chance)),
                    item_with(EffectKind::CritDamage(player_chances.crit_damage)),
                    item_with(EffectKind::Dodge(player_chances.dodge)),
                    item_with(EffectKind::StunChance(player_chances.stun_chance)),
                    item_with(EffectKind::CounterChance(player_chances.counter_chance)),
                ],
                ..player(500, 0, 0, 80)
            },
            vec![EnemyEntry::new("Brute", 900, 9)],
            seed,
        );
        let foe = battle.enemies.first_mut().expect("one enemy");
        foe.combatant.chances = foe_chances;
        battle
    }

    #[test]
    fn the_loadout_folds_its_chances_into_the_profile() {
        // A chance-granting item, once equipped and once packed, folds into
        // the player's profile the way resistances do (design D3): the pack
        // is a safe carry.
        let equipped = Battle::new(
            carrying(vec![item_with(EffectKind::CritChance(150))]),
            vec![dummy()],
        );
        assert_eq!(equipped.player.combatant.chances.crit_chance, 150);
        let packed = Battle::new(
            carrying_pack(vec![], vec![item_with(EffectKind::CritChance(150))]),
            vec![dummy()],
        );
        assert_eq!(packed.player.combatant.chances.crit_chance, 150);
        // An item carrying no chance effects folds nothing.
        let bare = Battle::new(carrying(Vec::new()), vec![dummy()]);
        assert_eq!(bare.player.combatant.chances, Chances::default());
    }

    #[test]
    fn every_enemy_carries_the_base_profile_at_any_wave() {
        // Wave generation stays a pure function of the wave index, so the
        // formation's base profile is the same constant at every wave
        // (design D3).
        for wave in [1, 10] {
            let battle = Battle::new(player(100, 0, 0, 80), wave::generate_wave(wave).enemies);
            assert!(!battle.enemies.is_empty(), "wave {wave} formed nobody");
            for enemy in &battle.enemies {
                assert_eq!(
                    enemy.combatant.chances,
                    balance::ENEMY_CHANCES,
                    "wave {wave} foe {} drifted from the base profile",
                    enemy.entry.name
                );
            }
        }
    }

    #[test]
    fn the_same_seed_and_inputs_replay_the_same_trace() {
        // The seeded stream's contract: the same seed and inputs produce an
        // identical trace (design D2, `combat-rng`).
        let make = || {
            Battle::new_with_seed(
                carrying(vec![item_with(EffectKind::CritChance(500))]),
                vec![EnemyEntry::new("Brute", 900, 9)],
                0x55,
            )
        };
        let first = {
            let mut battle = make();
            battle.resolve();
            (battle.round, battle.trace)
        };
        let second = {
            let mut battle = make();
            battle.resolve();
            (battle.round, battle.trace)
        };
        assert_eq!(first, second);
    }

    /// The half-strength chance profile the seeded battles fold onto both
    /// sides: every slot can fire, none is guaranteed.
    const HALF_CHANCES: Chances = Chances {
        counter_chance: 500,
        crit_chance: 500,
        crit_damage: 300,
        dodge: 500,
        luck: 0,
        stun_chance: 500,
    };

    #[test]
    fn seeded_chances_agree_across_every_granularity() {
        // The determinism guarantee with chances live: from one starting
        // state and seed, driving the battle exchange by exchange, round by
        // round, or whole leaves the same per-round log and result.
        let make = || {
            let mut battle = Battle::new_with_seed(
                carrying(vec![
                    item_with(EffectKind::CritChance(500)),
                    item_with(EffectKind::Dodge(500)),
                    item_with(EffectKind::StunChance(500)),
                    item_with(EffectKind::CounterChance(500)),
                ]),
                vec![
                    EnemyEntry::new("Rat", 800, 3),
                    EnemyEntry::new("Bat", 800, 3),
                ],
                0x55,
            );
            for enemy in &mut battle.enemies {
                enemy.combatant.chances = HALF_CHANCES;
            }
            battle
        };
        let whole = {
            let mut battle = make();
            let result = battle.resolve();
            (result, battle.round, battle.trace.clone())
        };
        let per_round = {
            let mut battle = make();
            let mut outcome = RoundOutcome::Ongoing;
            while outcome == RoundOutcome::Ongoing {
                outcome = battle.resolve_round();
            }
            (
                BattleResult::from(outcome),
                battle.round,
                battle.trace.clone(),
            )
        };
        let per_exchange = {
            let mut battle = make();
            let mut outcome = RoundOutcome::Ongoing;
            while outcome == RoundOutcome::Ongoing {
                outcome = match battle.step() {
                    StepOutcome::Exchange(_) => RoundOutcome::Ongoing,
                    StepOutcome::RoundComplete(round) => round,
                };
            }
            (
                BattleResult::from(outcome),
                battle.round,
                battle.trace.clone(),
            )
        };
        // Guard against a vacuous pass: the fight must span several rounds
        // so the between-round seam is exercised.
        assert!(whole.1 > 1, "the battle should span multiple rounds");
        assert_eq!(whole, per_round);
        assert_eq!(whole, per_exchange);
    }

    #[test]
    fn a_full_crit_chance_scales_the_physical_strike() {
        // The focused 10-potency strike folds to 13; a +300‰ crit scales it
        // with the house rounding: (13 * 1300 + 500) / 1000 = 17 (design
        // D5).
        let mut battle = Battle::new(
            carrying(vec![
                item_with(EffectKind::CritChance(1000)),
                item_with(EffectKind::CritDamage(300)),
            ]),
            vec![dummy()],
        );
        inert_enemies(&mut battle);
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let strike = player_strikes_of(battle.trace.first().expect("one round logged"))
            .first()
            .copied();
        assert_eq!(strike.map(|strike| strike.crit), Some(true));
        assert_eq!(strike.map(|strike| strike.damage.power), Some(17));
        // The Dummy has no shields: the scaled power lands on Health.
        assert_eq!(strike.map(|strike| strike.damage.health), Some(17));
    }

    #[test]
    fn magic_never_crits() {
        // A solar strike at a full crit chance never crits — magic is
        // magic, it hits and is blunted by resistance (design D5).
        let mut battle = Battle::new(
            carrying(vec![item_with(EffectKind::CritChance(1000))]),
            vec![dummy()],
        );
        inert_enemies(&mut battle);
        battle.player.combatant.attacks = vec![attack(DamageType::Solar, 10)];
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let strike = player_strikes_of(battle.trace.first().expect("one round logged"))
            .first()
            .copied();
        assert_eq!(strike.map(|strike| strike.crit), Some(false));
        // The unscaled 13 lands.
        assert_eq!(strike.map(|strike| strike.damage.power), Some(13));
    }

    #[test]
    fn a_zero_crit_battle_never_marks_a_strike() {
        // A zero-chance loadout is the pre-change battle: the rolls happen
        // uniformly but nothing ever fires, and no strike is marked.
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Brute", 900, 9)],
        );
        // The shipped enemy profile is now non-zero placeholders (Craig
        // 2026-12-15), so the test sets the inert formation the
        // zero-chance invariant pins: player and foes both all-zero.
        for enemy in &mut battle.enemies {
            enemy.combatant.chances = Chances::default();
        }
        battle.resolve();
        assert!(
            battle
                .trace
                .iter()
                .flat_map(|round| &round.strikes)
                .all(|strike| !strike.crit)
        );
    }

    #[test]
    fn an_enemy_crit_lands_scaled_damage() {
        // The enemy's 9-power strike crits: (9 * 1300 + 500) / 1000 = 12,
        // and the 8-point shield takes 8 of it, 4 through to Health.
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Brute", 900, 9)],
        );
        inert_enemies(&mut battle);
        let foe = battle.enemies.first_mut().expect("one enemy");
        foe.combatant.chances.crit_chance = 1000;
        foe.combatant.chances.crit_damage = 300;
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let round = battle.trace.first().expect("one round logged");
        let landed: Vec<&Strike> = round
            .strikes
            .iter()
            .filter(|strike| strike.source == "Brute")
            .collect();
        assert_eq!(landed.first().map(|strike| strike.crit), Some(true));
        assert_eq!(landed.first().map(|strike| strike.damage.power), Some(12));
        assert_eq!(landed.first().map(|strike| strike.damage.health), Some(4));
    }

    #[test]
    fn the_crit_damage_cap_holds_under_extreme_folds() {
        // Two items past the cap stack to the cap, not past it: the
        // focused 13-power strike scales by +500‰ to 20.
        let mut battle = Battle::new(
            carrying(vec![
                item_with(EffectKind::CritDamage(1000)),
                item_with(EffectKind::CritDamage(1000)),
            ]),
            vec![dummy()],
        );
        inert_enemies(&mut battle);
        assert_eq!(
            battle.player.combatant.chances.crit_damage,
            balance::MAX_CRIT_DAMAGE_PERMILLES
        );
        battle.player.combatant.chances.crit_chance = 1000;
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        assert_eq!(
            player_strikes_of(battle.trace.first().expect("one round logged"))
                .first()
                .map(|strike| strike.damage.power),
            Some(20)
        );
    }

    #[test]
    fn a_full_dodge_player_nullifies_every_enemy_strike() {
        // The brute's 9-power strike is nullified whole: no Health and no
        // shield point moves, and the dodge names both combatants (design
        // D4).
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Brute", 900, 9)],
        );
        inert_enemies(&mut battle);
        battle.player.combatant.chances.dodge = 1000;
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let round = battle.trace.first().expect("one round logged");
        assert_eq!(
            round.dodges,
            vec![Dodge {
                attacker: "Brute".to_owned(),
                victim: PLAYER_NAME.to_owned(),
            }]
        );
        assert_eq!(round.player_health, 500);
        assert_eq!(
            round.player_physical_shield,
            balance::BATTLE_START_PHYSICAL_SHIELD
        );
    }

    #[test]
    fn a_full_dodge_enemy_nullifies_the_volley() {
        // The volley is nullified the same way, from the enemy's side.
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Brute", 900, 9)],
        );
        battle
            .enemies
            .first_mut()
            .expect("one enemy")
            .combatant
            .chances
            .dodge = 1000;
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let round = battle.trace.first().expect("one round logged");
        assert_eq!(
            round.dodges,
            vec![Dodge {
                attacker: PLAYER_NAME.to_owned(),
                victim: "Brute".to_owned(),
            }]
        );
        let foe = battle.enemies.first().expect("the Brute survived");
        assert_eq!(foe.combatant.health.current, 900);
        assert_eq!(
            foe.combatant.physical_shield.current,
            balance::BATTLE_START_PHYSICAL_SHIELD
        );
    }

    #[test]
    fn a_full_counter_answers_a_landed_strike() {
        // The brute's strike lands, and the player answers with the
        // volley's first attack through the same fold: 13 power, recorded
        // as an ordinary strike from the player (design D7).
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Brute", 900, 9)],
        );
        inert_enemies(&mut battle);
        battle.player.combatant.chances.counter_chance = 1000;
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let round = battle.trace.first().expect("one round logged");
        let answers: Vec<&Strike> = round
            .strikes
            .iter()
            .filter(|strike| strike.source == PLAYER_NAME && strike.target == "Brute")
            .collect();
        // The volley and the counter: two player-sourced strikes, the
        // second the counter.
        assert_eq!(answers.len(), 2);
        assert_eq!(answers.get(1).map(|strike| strike.damage.power), Some(13));
        assert_eq!(answers.get(1).map(|strike| strike.crit), Some(false));
    }

    #[test]
    fn an_enemy_counters_a_landed_volley_attack() {
        // The enemy's counter is its own attacking strike: the same damage
        // type and raw potency the enemy phase lands (design D7). The
        // counter lands on the PLAYER: the 8-point physical shield takes
        // 8 of the 9-power counter, 1 through to Health — and the enemy
        // phase's follow-up strike, now unshielded, takes 9 more.
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Brute", 900, 9)],
        );
        inert_enemies(&mut battle);
        battle
            .enemies
            .first_mut()
            .expect("one enemy")
            .combatant
            .chances
            .counter_chance = 1000;
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let round = battle.trace.first().expect("one round logged");
        let brute: Vec<&Strike> = round
            .strikes
            .iter()
            .filter(|strike| strike.source == "Brute")
            .collect();
        // The counter and the enemy phase's strike: two brute-sourced
        // strikes, the counter first, at the raw 9 power.
        assert_eq!(brute.len(), 2);
        assert_eq!(brute.first().map(|strike| strike.damage.power), Some(9));
        assert_eq!(brute.first().map(|strike| strike.damage.shield), Some(8));
        assert_eq!(brute.first().map(|strike| strike.damage.health), Some(1));
        assert_eq!(
            brute.first().map(|strike| strike.target.as_str()),
            Some(PLAYER_NAME)
        );
        // The player's Health and shield actually moved: 8 shield points
        // absorbed, 1 Health through the counter and 9 more through the
        // unshielded enemy-phase strike.
        assert_eq!(battle.player.combatant.health.current, 490);
        assert_eq!(battle.player.combatant.physical_shield.current, 0);
        assert_eq!(round.player_health, 490);
    }

    #[test]
    fn a_counter_that_fells_the_player_ends_the_volley() {
        // A 1-health player is countered for its fall: the counter lands
        // on the player (design D7), the rest of the volley does not fire,
        // and the round closes in Defeat — the same tail-skip a felled
        // player gets in the enemy phase.
        let mut battle = Battle::new(player(1, 0, 0, 80), vec![EnemyEntry::new("Brute", 900, 9)]);
        inert_enemies(&mut battle);
        // A second attack in the plan, so "the volley ended" is
        // observable: the kill must cut the plan short, not merely
        // finish it.
        battle.player.combatant.attacks.push(Attack {
            damage_type: DamageType::Solar,
            potency: 5,
        });
        battle
            .enemies
            .first_mut()
            .expect("one enemy")
            .combatant
            .chances
            .counter_chance = 1000;
        assert_eq!(battle.resolve_round(), RoundOutcome::Defeat);
        let round = battle.trace.first().expect("one round logged");
        // The volley's first strike is the only player-sourced one: the
        // plan's second attack never fired.
        assert_eq!(
            round
                .strikes
                .iter()
                .filter(|strike| strike.source == PLAYER_NAME)
                .count(),
            1
        );
        // The counter is the only brute-sourced strike: the round closed
        // on the player's fall, before the enemy phase.
        assert_eq!(
            round
                .strikes
                .iter()
                .filter(|strike| strike.source == "Brute")
                .count(),
            1
        );
        // Health floors at zero.
        assert_eq!(battle.player.combatant.health.current, 0);
        assert_eq!(round.player_health, 0);
    }

    #[test]
    fn a_dodged_strike_never_counters() {
        // The dodge nullifies the strike before the counter slot rolls:
        // the volley is the only player-sourced strike of the round.
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Brute", 900, 9)],
        );
        inert_enemies(&mut battle);
        battle.player.combatant.chances.dodge = 1000;
        battle.player.combatant.chances.counter_chance = 1000;
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let round = battle.trace.first().expect("one round logged");
        assert_eq!(round.dodges.len(), 1);
        assert_eq!(
            round
                .strikes
                .iter()
                .filter(|strike| strike.source == PLAYER_NAME)
                .count(),
            1
        );
    }

    #[test]
    fn a_counter_never_rolls_further_slots() {
        // The player counters at a full crit chance: the counter strike is
        // still unscaled and unmarked — counters never chain (design D7).
        // The volley itself, by contrast, crits and scales to 20.
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Brute", 900, 9)],
        );
        inert_enemies(&mut battle);
        battle.player.combatant.chances.counter_chance = 1000;
        battle.player.combatant.chances.crit_chance = 1000;
        battle.player.combatant.chances.crit_damage = 500;
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let round = battle.trace.first().expect("one round logged");
        let player_strikes: Vec<&Strike> = round
            .strikes
            .iter()
            .filter(|strike| strike.source == PLAYER_NAME)
            .collect();
        assert_eq!(player_strikes.len(), 2);
        assert_eq!(
            player_strikes.first().map(|strike| strike.crit),
            Some(true),
            "the volley crits"
        );
        assert_eq!(
            player_strikes.get(1).map(|strike| strike.crit),
            Some(false),
            "the counter never crits"
        );
        assert_eq!(
            player_strikes.get(1).map(|strike| strike.damage.power),
            Some(13),
            "the counter is unscaled"
        );
    }

    #[test]
    fn a_counter_kill_removes_the_enemy_from_the_phases_remaining_strikes() {
        // The Runt survives the volley on 5 Health; its first strike draws
        // the counter, which finishes it — its second strike never fires,
        // and the Bat slides into the phase's remaining positions.
        let mut runt = EnemyEntry::new("Runt", 10, 1);
        runt.attacks = vec![
            attack(DamageType::Physical, 1),
            attack(DamageType::Physical, 1),
        ];
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![runt, EnemyEntry::new("Bat", 800, 1)],
        );
        inert_enemies(&mut battle);
        battle.player.combatant.chances.counter_chance = 1000;
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let round = battle.trace.first().expect("one round logged");
        assert_eq!(
            round
                .strikes
                .iter()
                .filter(|strike| strike.source == "Runt")
                .count(),
            1,
            "the Runt's second strike never fired"
        );
        assert_eq!(
            round
                .strikes
                .iter()
                .filter(|strike| strike.source == "Bat")
                .count(),
            1,
            "the Bat slid into the phase"
        );
        assert_eq!(round.enemies_remaining, 1);
    }

    #[test]
    fn a_stunned_enemy_holds_its_strike() {
        // The volley stuns the brute: it fires nothing in the round's enemy
        // phase, and the exchange records the stun (design D6). At a full
        // stun chance the skip simply renews every round — the mechanics,
        // not a duration stack.
        let mut battle = Battle::new(
            carrying(vec![item_with(EffectKind::StunChance(1000))]),
            vec![EnemyEntry::new("Brute", 900, 9)],
        );
        inert_enemies(&mut battle);
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let round = battle.trace.first().expect("one round logged");
        assert_eq!(
            round.stuns,
            vec![Stun {
                target: "Brute".to_owned()
            }]
        );
        assert!(round.strikes.iter().all(|strike| strike.source != "Brute"));
    }

    #[test]
    fn the_stun_is_consumed_by_the_phase_that_skips() {
        // Stunned before the round: the enemy phase skips the brute and
        // consumes the stun — the next round it strikes normally (design
        // D6).
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Brute", 900, 9)],
        );
        inert_enemies(&mut battle);
        battle
            .enemies
            .first_mut()
            .expect("one enemy")
            .combatant
            .stunned = true;
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let round = battle.trace.first().expect("one round logged");
        assert!(round.strikes.iter().all(|strike| strike.source != "Brute"));
        assert!(!battle.enemies.first().expect("the Brute").combatant.stunned);
        battle.resolve_round();
        let second = battle.trace.get(1).expect("two rounds logged");
        assert!(second.strikes.iter().any(|strike| strike.source == "Brute"));
    }

    #[test]
    fn a_stunned_player_holds_its_volley_and_the_stun_is_consumed() {
        // Stunned before the first round: the volley position skips and
        // consumes the stun, logging nothing, and the next round fires
        // normally.
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Brute", 900, 9)],
        );
        inert_enemies(&mut battle);
        battle.player.combatant.stunned = true;
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let round = battle.trace.first().expect("one round logged");
        assert!(
            round
                .strikes
                .iter()
                .all(|strike| strike.source != PLAYER_NAME)
        );
        assert!(!battle.player.combatant.stunned);
        battle.resolve_round();
        let second = battle.trace.get(1).expect("two rounds logged");
        assert!(
            second
                .strikes
                .iter()
                .any(|strike| strike.source == PLAYER_NAME)
        );
    }

    #[test]
    fn a_stun_does_not_stop_poison() {
        // A stunned enemy's poison still ticks on schedule: the stun
        // blocks only the attack phase (design D6).
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Brute", 900, 9)],
        );
        inert_enemies(&mut battle);
        let foe = battle.enemies.first_mut().expect("one enemy");
        foe.combatant.stunned = true;
        foe.combatant.apply_poison(poison());
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let round = battle.trace.first().expect("one round logged");
        assert!(
            round
                .strikes
                .iter()
                .any(|strike| strike.damage_type == DamageType::Poison)
        );
        assert!(
            round.strikes.iter().all(
                |strike| strike.damage_type != DamageType::Physical || strike.source != "Brute"
            )
        );
    }

    #[test]
    fn a_re_stun_refreshes_the_skip() {
        // The brute stuns the player every round: each volley holds, the
        // skip consumes, and the next strike refreshes — no duration stack,
        // the skip simply keeps renewing (design D6).
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Brute", 900, 9)],
        );
        battle
            .enemies
            .first_mut()
            .expect("one enemy")
            .combatant
            .chances
            .stun_chance = 1000;
        battle.resolve_round();
        let first = battle.trace.first().expect("one round logged");
        assert!(first.stuns.iter().any(|stun| stun.target == PLAYER_NAME));
        battle.resolve_round();
        let second = battle.trace.get(1).expect("two rounds logged");
        assert!(
            second
                .strikes
                .iter()
                .all(|strike| strike.source != PLAYER_NAME)
        );
        battle.resolve_round();
        let third = battle.trace.get(2).expect("three rounds logged");
        assert!(
            third
                .strikes
                .iter()
                .all(|strike| strike.source != PLAYER_NAME)
        );
    }

    #[test]
    fn the_exchange_rolls_in_the_fixed_order() {
        // The stream-consumption pin (design D4): on one landed enemy
        // strike with crit, stun, and counter all at full chance, the
        // exchange order is the crit strike, then the stun, then the
        // counter — and the dodge slot precedes all of them.
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Brute", 900, 9)],
        );
        inert_enemies(&mut battle);
        let foe = battle.enemies.first_mut().expect("one enemy");
        foe.combatant.chances.crit_chance = 1000;
        foe.combatant.chances.crit_damage = 300;
        foe.combatant.chances.stun_chance = 1000;
        battle.player.combatant.chances.counter_chance = 1000;
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let round = battle.trace.first().expect("one round logged");
        let strikes: Vec<&Strike> = round.strikes.iter().collect();
        // The volley, the crit strike, the counter: three strikes...
        assert_eq!(strikes.len(), 3);
        assert_eq!(
            strikes.first().map(|strike| strike.source.as_str()),
            Some(PLAYER_NAME),
            "the volley leads"
        );
        assert_eq!(
            strikes
                .get(1)
                .map(|strike| (strike.source.as_str(), strike.crit)),
            Some(("Brute", true)),
            "the crit strike lands second, scaled to 12"
        );
        assert_eq!(strikes.get(1).map(|strike| strike.damage.power), Some(12));
        // ...with the stun recorded between them, and the counter last,
        // unscaled and unmarked.
        assert_eq!(
            round.stuns,
            vec![Stun {
                target: PLAYER_NAME.to_owned()
            }]
        );
        assert_eq!(
            strikes
                .get(2)
                .map(|strike| (strike.source.as_str(), strike.crit)),
            Some((PLAYER_NAME, false))
        );
    }

    #[test]
    fn a_dodged_strike_rolls_nothing_further() {
        // The dodge slot precedes the crit, stun, and counter slots: a
        // nullified strike at full chances on every other slot rolls
        // nothing and marks nothing.
        let mut battle = Battle::new(
            player(500, 0, 0, 80),
            vec![EnemyEntry::new("Brute", 900, 9)],
        );
        inert_enemies(&mut battle);
        let foe = battle.enemies.first_mut().expect("one enemy");
        foe.combatant.chances.crit_chance = 1000;
        foe.combatant.chances.stun_chance = 1000;
        battle.player.combatant.chances.dodge = 1000;
        battle.player.combatant.chances.counter_chance = 1000;
        assert_eq!(battle.resolve_round(), RoundOutcome::Ongoing);
        let round = battle.trace.first().expect("one round logged");
        assert_eq!(round.dodges.len(), 1);
        assert_eq!(round.stuns, Vec::new());
        assert!(round.strikes.iter().all(|strike| !strike.crit));
        assert_eq!(
            round
                .strikes
                .iter()
                .filter(|strike| strike.source == PLAYER_NAME)
                .count(),
            1,
            "only the volley: the dodged strike drew no counter"
        );
    }

    #[test]
    fn the_trace_carries_the_new_exchanges_with_their_actors() {
        // The self-contained-log property extended to the new exchanges
        // (design D13): a seeded battle with chances live on both sides,
        // every recorded exchange names its actors, and a crit is ever
        // marked only on a physical strike.
        let mut battle = chance_battle(0x55, HALF_CHANCES, HALF_CHANCES);
        battle.resolve();
        let known = [PLAYER_NAME, "Brute"];
        let mut crits = 0;
        let mut dodges = 0;
        let mut stuns = 0;
        for round in &battle.trace {
            for strike in &round.strikes {
                assert!(
                    known.contains(&strike.source.as_str())
                        && known.contains(&strike.target.as_str()),
                    "strike {strike:?} names an unknown combatant"
                );
                if strike.crit {
                    assert_eq!(strike.damage_type, DamageType::Physical);
                    crits += 1;
                }
            }
            for dodge in &round.dodges {
                assert!(
                    known.contains(&dodge.attacker.as_str())
                        && known.contains(&dodge.victim.as_str()),
                    "dodge {dodge:?} names an unknown combatant"
                );
                dodges += 1;
            }
            for stun in &round.stuns {
                assert!(
                    known.contains(&stun.target.as_str()),
                    "stun {stun:?} names an unknown combatant"
                );
                stuns += 1;
            }
        }
        // Guard against a vacuous pass: the seeded fight must exercise the
        // mechanics it exists to pin.
        assert!(
            crits > 0 && dodges > 0 && stuns > 0,
            "the fight exercised nothing"
        );
    }
}
