# Design

## Context

The mechanics originate in the Bloobiverse lore (`openspec/brainstorming/mechanics_and_lore.md`, source material in the `kb` vault under `projects/bloobiverse/`). The core library (`crates/game`) already uses Bevy ECS without rendering, so all of this is implemented headlessly. See the archived `brainstorming-and-engine-selection` change for the architectural decision.

## Goals / Non-Goals

**Goals:**

- Formalize energy signature, stability, uniqueness, corruption, and combat resolution as pure, testable functions.
- Keep everything in `crates/game` — no rendering, no presentation changes.
- Produce numbers that feel right in a headless simulation before any UI exists.

**Non-Goals:**

- Item database, loot tables, or content (Phase 3).
- Rendering, input, or audio (Phase 2 visuals).
- Run meta-progression between battles (reward *choice* is specced, but the reward pool is minimal for now).

## Decisions

### Energy and stability as plain integer stats

Both are tracked as `i32` components on the character entity. Integers keep the math testable and the UI simple; floats are not needed for a turn-based auto-battler.

**Initial balance proposal (to be tuned in playtesting):**

- Energy signature = solar + lunar (tracked separately, summed for threshold checks).
- Uniqueness threshold: energy >= 100.
- Corruption: triggers when `energy > stability + 20` (the corruption margin).
- Corruption potency bonus: scaled by instability (`energy - stability`), exact factor TBD in task 1.2; item degradation rate per corrupted tick TBD in task 1.2.
- Combat: `effective_potency = potency * (1.0 + energy_factor)`, where energy_factor is positive when energy is below stability (focused) and negative when above (unstable). Exact factor TBD in task 1.2.

### Uniqueness as a state, not a stat

`UniquenessState` is an enum component: `Blank`, `Unique { ability }`, `Transformed { kind, ticks }`, `Corrupted`. Transitions are driven by systems comparing energy/stability against thresholds, never by direct mutation from presentation code.

**Resolved decisions:**

- **Uniqueness is permanent.** Once a character enters `Unique`, no state transition takes them out of it; energy decay or corruption cannot regress it.
- **Transformed is temporary.** `Transformed { kind, ticks }` is a time-limited state (a potency-boosting surge) that reverts to the character's prior state when its ticks expire. It is not loss of control — that is exclusively `Corrupted`. While energy remains above threshold and stability stays low, the character may be re-transformed after reverting.
- **Corruption degrades items permanently.** While corrupted, equipped items take permanent degradation; recovery from corruption does not restore them.
- **Corruption is risk/reward, not a pure penalty.** Corruption pushes power up while degrading items: a corrupted character gains a potency bonus (scaling with how far energy exceeds stability), and equipped items degrade permanently while it lasts. The player's lever is the energy-vs-stability balance — run hot for power and accept permanent item rot, or invest in stability for control. The cost of more power is corruption.
- **Energy has two types: solar and lunar.** Both are tracked as separate `i32` components; the energy signature is their sum. Sources (encounters, items) grant one type or the other. The lore interaction (solar and lunar touching creates a massive rift) is noted for future work but not modeled in this change.

### Pure resolution functions

Combat resolution and threshold checks are free functions over plain structs (no ECS queries inside), wrapped by thin systems that read/write components. This makes every rule unit-testable without an `App`.

### Reward choice is data

Encounters define a small reward list (essence amounts, item candidates); the run layer picks among them. For this change, two deterministic options suffice — the selection UI comes with the presentation layers.

## Risks / Trade-offs

- [Risk] Balance numbers are guesses until simulated → Mitigation: keep all constants in one module so tuning is a one-file change; add a headless simulation harness in tasks.
- [Risk] Transformation and corruption overlap conceptually → Mitigation: they are distinct states with distinct triggers (threshold crossing vs. stability deficit); specs keep them separate.
- [Risk] Over-modeling before content exists → Mitigation: minimal reward pool, two item modifiers max in this change.

## Open Questions

- (All resolved 2026-12-05 — see Decisions above.)

