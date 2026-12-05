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

## 5. Finalized Core Mechanics & Balance Constants

These match `crates/game/src/balance.rs` exactly; tuning is a one-file change.
All percentage-style combat modifiers are expressed in per-mille (1000 = 100%)
so resolution stays in exact integer math.

| Constant | Value | Meaning |
| --- | --- | --- |
| `UNIQUENESS_THRESHOLD` | 100 | Signature at/above which a Blank character triggers a Uniqueness event. |
| `CORRUPTION_MARGIN` | 20 | Signature above `stability + 20` triggers corruption. |
| `UNIQUE_STABILITY_REQUIREMENT` | 60 | Minimum stability at threshold crossing for the permanent Unique outcome (otherwise: temporary Transformation). |
| `TRANSFORMED_TICKS` | 3 | Run ticks a Transformation lasts before reverting (energy unchanged). |
| `TRANSFORMED_POTENCY_BONUS` | +500‰ | Potency bonus while Transformed. |
| `CORRUPTION_POTENCY_PER_UNSTABLE` | +10‰ per point | Corruption potency bonus per point of instability (`signature - stability`). |
| `CORRUPTION_DEGRADATION_BASE` | 1 condition/tick | Base item condition lost per corrupted tick. |
| `CORRUPTION_DEGRADATION_PER_UNSTABLE` | 10 points | Instability per extra point of degradation per tick (30 unstable = 4/tick). |
| `COMBAT_FACTOR_DIVISOR` | 50 | Converts stability surplus (per-mille) into the combat energy factor. |
| `COMBAT_FACTOR_CAP` | ±250‰ | Energy factor capped at ±25% of raw potency/defense. |

Combat resolution: `effective_potency = potency * (1 + energy_factor + state_bonus)`,
where the energy factor is positive when the signature is below stability
(focused) and negative when above (unstable). The attacker wins when effective
potency strictly exceeds the defender's effective defense; ties go to the
defender. Corruption is the lever: run hot for power and accept permanent item
rot, or invest in stability for control.
