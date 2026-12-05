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
- **Near Threshold**: You gain "Unique Abilities" (e.g., the "Extra Hands" of the Era 5 hero).
- **Over Threshold (Unstable)**: If you don't have enough `Stability` (via items or skills), you trigger a **Transformation Event** (becoming a Titan or a Corrupted Beast).

### Corruption & Purification
- **Corruption**: A debuff that eats your items and reduces your control.
- **Purification**: Using specific items (like the "Era 6 Elixir") or "Lightning/Healing" synergies to cleanse corruption.

### The Weight/Energy Trade-off
- **Weight**: Physical items (Armor/Weapons) take up slots and weight.
- **Energy Pressure**: High-energy items don't weigh much but put "pressure" on your character, making you harder to control (slower movement, harder to dodge).

## 4. Initial Implementation Roadmap (Mechanics Focus)

- [ ] **Core Engine**: Implement the `Energy Signature` and `Stability` tracking.
- [ ] **Basic Item Model**: Implement `Physical` vs `Energy` item types and their effects on stats.
- [ ] **Combat Logic**: Implement the auto-battle math (Potency vs Defense, adjusted by Energy).
- [ ] **The Threshold**: Implement the "Uniqueness" trigger and the "Corruption" debuff.
