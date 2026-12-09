# Game Mechanics Brainstorming: The Bloobiverse Roguelite

This document captures the creative synthesis of the "Bloobiverse" lore and the core roguelite/auto-battler mechanics.

## 1. The Core Concept: "The Uniqueness Path"

Instead of a standard "level up" system, progression is defined by the **Energy Signature** and the transition from a **Blank Bloob** to a **Unique Bloob**.

- **The Goal**: Accumulate enough energy to trigger the "Beam of Light" and achieve Uniqueness.
- **The Risk**: If your energy signature becomes too high or unstable without proper containment, you risk **Corruption** (becoming a beast) or **Transformation** (losing yourself to solar/lunar forces).

## { Core Combat Loop }

1.  **Encounter**: Meet an enemy or environmental hazard.
2.  **Action**: Auto-battle based on your equipment, synergies, and "Energy Management."
3.  **Reward**: Win a battle $\to$ Choose a reward.
    - *Loot*: Items to increase energy or stability.
    - *Essence*: Raw energy to push closer to Uniqueness.
    - *Artifact Shards*: Rare, dangerous fragments that change your "Main Concept."
4.  **Advance**: Move to the next node (Forest, Cave, Rift, Ocean Layer, etc.).

## 2. Inventory & Itemization: The "Energy & Matter" System

Items are not just stat sticks; they are tools for managing your **Energy Signature**.

### Item Categories
- **Physical Items**: High stability, low energy gain. (e.g., "Heavy Stone Shield", "Rusty Needle"). Good for preventing Corruption.
- **Magic/Energy Items**: High energy gain, low stability. (e.g., "Solar Ember", "Lunar Shard"). Good for pushing toward Uniqueness.
- **Artifact Shards**: Extremely high impact, massive instability. (e.g., "Shard of the Dragon's Universe").

### The Three Pillars of Stats
1.  **Stability**: Your resistance to Corruption and Transformation. High stability allows you to carry more high-energy items.
2.  **Potency (Damage/Defense)**: The raw combat power.
3.  **Signature (Energy)**: How fast you approach the "Uniqueness Threshold."

### Synergies & Set Bonuses
Instead of just "Fire Set," we use **Elemental & Cosmic Affinities**:
- **The Solar/Lunar Alignment**: Using both solar and lunar items simultaneously creates a "Massive Rift," granting massive power but making you extremely susceptible to corruption.
- **The Deep Sea Connection**: Items from the "Ocean Layers" (Era 8) might grant stability or unique "Weightless" properties.
- **The Petrificant Guard**: Stone-based items that provide massive defense but slow down energy gain.

## 3. Mechanics Inspired by Lore

### The "Uniqueness" Threshold
As your `Energy Signature` increases, your UI and character sprite change (from featureless to glowing/colorful).
- **At Threshold**: When the signature crosses the uniqueness threshold, the outcome depends on stability at that moment. With enough stability, the character becomes **Unique** permanently — no transition ever takes a Unique character back out, not even corruption.
- **At Threshold (Unstable)**: With too little stability, the character enters a temporary **Transformation** instead: a time-limited potency surge that reverts when its duration expires (energy unchanged). While energy remains above threshold and stability stays low, the character may be re-transformed after reverting.

### Corruption & Purification
- **Corruption**: Risk/reward, not a pure penalty. A character whose energy signature runs more than the corruption margin above its stability loses player control and enters the corrupted state. While corrupted it strikes harder (a potency bonus scaling with instability) but equipped items degrade **permanently**.
- **Recovery**: Corruption ends when stability rises back within the corruption margin of the signature. The potency bonus ends, but item degradation is never reversed.
- **Purification**: Using specific items (like the "Era 6 Elixir") or "Lightning/Healing" synergies to cleanse corruption. Purification removes the corrupted state without resetting the energy signature.

### The Weight/Energy Trade-off
- **Weight**: Physical items (Armor/Weapons) take up slots and weight.
- **Energy Pressure**: High-energy items don't weigh much but put "pressure" on your character, making you harder to control (slower movement, harder to dodge).

## 4. Initial Implementation Roadmap (Mechanics Focus)

- [x] **Core Engine**: Implement the `Energy Signature` and `Stability` tracking. (Solar and lunar energy are tracked as separate components; the signature is their sum. See `crates/game/src/components.rs` and `rules.rs`.)
- [x] **Basic Item Model**: Implement `Physical` vs `Energy` item types and their effects on stats. (Minimal for now: items carry an energy modifier that scales essence gains and a condition that corruption degrades permanently. Full itemization is Phase 3.)
- [x] **Combat Logic**: Implement the auto-battle math (Potency vs Defense, adjusted by Energy). (Deterministic resolution in `crates/game/src/combat.rs`; victories grant essence rewards that feed the signature.)
- [x] **The Threshold**: Implement the "Uniqueness" trigger and the "Corruption" debuff. (Pure state machines in `crates/game/src/rules.rs`, wired by ECS systems in `systems.rs`.)
- [x] **Round-Based Combat**: Implement Health, the two shields, damage types, poison, and the round loop. (Pure model and resolution in `crates/game/src/battle.rs`, driven over components by `systems::battle_round_system`.)

## 5. Round-Based Combat

Battles play out in rounds rather than as a single exchange, so shields,
statuses, and mid-fight energy growth all have somewhere to happen.
Implemented as pure functions over plain data in `crates/game/src/battle.rs`;
the ECS layer is a thin wrapper that drives the same functions over components.

### Two Shields

Every combatant carries a **physical shield** and a **magical shield** in front
of its Health. Physical damage is absorbed by the physical shield, solar and
lunar damage by the magical shield, and any overflow past a broken shield
carries straight into Health. Poison bypasses both and lands on Health
directly. Shields never regenerate on their own — putting one back is an item
or ability effect, which is the hook `Shield::rebuild` exists for.

### Damage Types

Four types exist: **physical**, **solar**, **lunar**, and **poison**.

Every combatant carries a **loadout**: an ordered list of typed attacks, each
with its own raw potency. All of them fire every round, in order. A loadout of
one attack is simply the smallest case.

Each combatant also carries a per-type resistance/immunity profile, and
resistance is judged **per attack**: a flat amount applied up front — a
positive value reduces the hit, a negative value (a vulnerability) amplifies
it — with immunity reducing it to nothing. So a mixed loadout meets a
different defence on each swing — one attack can be shrugged off entirely
while the next lands full strength.

That is the reason immunities exist. A combatant that attacks with a single
type is completely answerable by one immunity; a loadout covering more than
one type is not. Immunities force breadth.

**Poison** is the odd one out: it is a damage-over-time status rather than a
single hit, and it bypasses both shields to tick Health every round until its
duration runs out or a cleansing effect removes it. That is what makes it the
answer to a shielded or immune target — and the reason an innately poisonous
enemy is dangerous even against a heavily shielded player.

### Rounds, Rewards, and Corruption

One round resolves in a fixed order:

1. Poison ticks on everyone still standing.
2. The equipped items' triggered effects fire (a gated rebuild, a poison the
   item applies to the frontmost survivor); passive effects need no step,
   because they are folded into the loadout, the potency modifier, and the
   resistance profile where those are read.
3. The player fires its whole loadout — its own attacks plus whatever the
   items grant — at the formation.
4. The autobattler's auto-drink: while the formation still stands, a near-death
   player (below `AUTO_DRINK_HEALTH_PERMILLES` of maximum Health) carrying a
   healing potion drinks one, before any enemy can answer — a sip that arrives
   after the killing blow is no save at all (`active-potion-use`).
5. Every surviving enemy fires its own loadout back (an innate poison ability
   lands once per enemy, however wide that enemy's loadout is).
6. One energy and lifecycle tick for the player.

Each of the player's attacks targets the frontmost survivor *at that moment*,
so a kill carries the rest of the volley onto the next enemy instead of
wasting it. An attack with nothing left to hit simply ends the volley.

An enemy is removed the instant its Health reaches zero and grants its essence
**immediately**, not at victory. That is the point: a kill mid-fight can push
the signature past the corruption margin, so the corruption check in step 6
can hand the player a potency bonus — and permanent item rot — while the
battle is still running.

The loop is bounded by a round cap so that a fight neither side can win (both
immune to the other's damage type, say) terminates as a stalemate instead of
running forever.

## 6. Finalized Core Mechanics & Balance Constants

These match `crates/game/src/balance.rs` exactly; tuning is a one-file change.
All percentage-style combat modifiers are expressed in per-mille (1000 = 100%)
so resolution stays in exact integer math.

| Constant | Value | Meaning |
| --- | --- | --- |
| `BATTLE_START_HEALTH` | 30 | Health a combatant starts with when its stat block sets none. |
| `BATTLE_START_MAGICAL_SHIELD` | 8 | Magical shield a combatant starts with when its stat block sets none. |
| `BATTLE_START_PHYSICAL_SHIELD` | 8 | Physical shield a combatant starts with when its stat block sets none. |
| `DEFAULT_RESISTANCE` | 0 | Flat reduction assumed for a damage type a stat table does not resist. |
| `DEFAULT_ENEMY_ESSENCE` | 6 solar, 3 lunar | Essence an enemy with no stat-table reward of its own drops on defeat. |
| `MAX_BATTLE_ROUNDS` | 40 | Rounds a battle can run before it is called a stalemate (a safety bound, not a pacing knob). |
| `POISON_DAMAGE_PER_TICK` | 2 Health/round | Health an active poison status removes per round, past both shields. |
| `POISON_ROUNDS` | 3 | Rounds an applied poison status lasts, counting the round it landed in. |
| `UNIQUENESS_THRESHOLD` | 100 | Signature at/above which a Blank character triggers a Uniqueness event. |
| `CORRUPTION_MARGIN` | 20 | Signature above `stability + 20` triggers corruption. |
| `UNIQUE_STABILITY_REQUIREMENT` | 60 | Minimum stability at threshold crossing for the permanent Unique outcome (otherwise: temporary Transformation). |
| `TRANSFORMED_TICKS` | 3 | Run ticks a Transformation lasts before reverting (energy unchanged). |
| `TRANSFORMED_POTENCY_BONUS` | +500‰ | Potency bonus while Transformed. |
| `CORRUPTION_POTENCY_PER_UNSTABLE` | +10‰ per point | Corruption potency bonus per point of instability (`signature - stability`). |
| `CORRUPTION_DEGRADATION_BASE` | 1 condition/tick | Base item condition lost per corrupted tick. |
| `CORRUPTION_DEGRADATION_PER_UNSTABLE` | 10 points | Instability per extra point of degradation per tick (30 unstable = 4/tick). |
| `MAX_ITEM_POTENCY_PERMILLES` | +500‰ | Cap on the potency bonus stacked equipped items can contribute to the combat modifier. |
| `COMBAT_FACTOR_DIVISOR` | 50 | Converts stability surplus (per-mille) into the combat energy factor. |
| `COMBAT_FACTOR_CAP` | ±250‰ | Energy factor capped at ±25% of raw potency/defense. |
| `POTION_BELT_CAPACITY` | 3 | Potions the potion belt carries (`active-potion-use`). |
| `HEALING_POTION_RESTORE` | 20 Health | Health a healing potion restores, capped at the maximum. |
| `POTENCY_POTION_PERMILLES` | +200‰ | Attack potency a potency potion grants for the rest of the battle, no round decay. |
| `AUTO_DRINK_HEALTH_PERMILLES` | 300‰ | Health fraction below which the autobattler drinks a healing potion before the enemy phase. |

Combat resolution: `effective_potency = potency * (1 + energy_factor + state_bonus + item_bonus)`,
where the energy factor is positive when the signature is below stability
(focused) and negative when above (unstable), and `item_bonus` is the capped
potency bonus stacked equipped items contribute. Corruption is the lever: run
hot for power and accept permanent item rot, or invest in stability for
control.

The instant encounter model in `combat.rs` still decides a fight by comparing
effective potency against effective defense, with ties going to the defender;
the round loop in `battle.rs` shares the same `effective_power` scaling, so
corruption and transformation swing damage identically in both.
