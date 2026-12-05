# Design

## Context

The core already has: a deterministic 1v1 `resolve_combat` (instant potency-vs-defense comparison), the `Energy`/`Stability`/`UniquenessState` model with solar/lunar components, corruption as a risk/reward lever, a `Health` component (currently a regen-only placeholder), and a pure-rules + thin-ECS-systems architecture. This change reworks combat into a sustained round-based system with two depletable shields and typed damage, headlessly. See the archived `core-energy-and-combat` change for the underlying mechanics.

## Goals / Non-Goals

**Goals:**

- A round-based 1-vs-N battle loop (player vs formation) with player-first, frontmost targeting.
- Two shields (physical, magical) that absorb damage before Health, with overflow into Health.
- Four damage types (physical, solar, lunar, poison) mapped to shield families, with per-type resistance/immunity.
- Poison as a damage-over-time status that bypasses shields and is cleansable.
- All pure, unit-tested, with balance constants in `balance.rs`.
- Round-by-round data a future presentation layer can render.

**Non-Goals:**

- Rendering/visuals (presentation layer, later).
- Shield-rebuild mechanics beyond the hook (items phase).
- AoE attacks, enemy AI variety, meta-progression (content, later phases).
- Elemental resistances beyond the per-type model above.

## Decisions

### Two shields, two attack families

Each combatant carries a **physical shield** and a **magical shield**. Attack mapping:

| Type | Targets | After the shield breaks |
|---|---|---|
| physical | physical shield | overflow → Health |
| solar / lunar | magical shield | overflow → Health |
| poison | bypasses both | DoT ticks Health each round |

This makes loadouts two-sided: an enemy (or player) weak on one shield family is exploitable, and immunities force counter-builds. That is the preparation loop the design exists for.

### Damage = effective power, overflow carries

An attack computes `effective_power` from potency via the existing energy factor and corruption bonus, then applies the type mapping above. Overflow past a broken shield carries into Health (confirmed by the user) — big hits feel powerful and reward breaking through.

### Per-type resistance and immunity

Each combatant carries a resistance/immunity value per damage type. Immunity → 0 damage; resistance → fixed reduction. It applies to whatever the damage would hit (the matching shield, or Health once that shield is down, or poison ticks). Exact numbers are balance, tuned via the sim harness.

### Poison is a DoT status

Poison applies a status that ticks Health each round, bypassing shields, until it expires or is cleansed. Ties into purification mechanics. Stacking and tuning are balance concerns; the spec fixes only "ticks, bypasses, cleansable."

### Energy and corruption still layer on top

The energy factor and corruption potency bonus modify effective power for all damage output, so a corrupted character strips shields and lands elemental hits harder while their items rot each round. Signature does not grow mid-battle.

### Shields can be rebuilt — hook only

The model reserves a rebuild mechanism (items/abilities restore shield up to max). Specific mechanics (cooldowns, charges, attrition bounds) are deferred to the items phase per the user; the spec only requires the hook and the "no exceeding max" rule. Attrition concern (rebuild outpacing stripping → infinite fights) is noted as a balance risk for that phase.

### Round structure

Within a round: (1) poison ticks on all combatants, (2) the player strikes the frontmost surviving enemy, (3) every surviving enemy strikes the player, (4) the energy/stability/corruption state machine ticks once. Defeated enemies (Health ≤ 0) leave the formation immediately after the strike that killed them.

### Relationship to combat-resolution

The instant `resolve_combat` remains available as a single-clash primitive. The round-based loop is the primary combat model going forward; a 1v1 with no shields is the degenerate case. Reconciling the two is a follow-up, not a blocker.

## Risks / Trade-offs

- [Risk] Two combat models coexist (instant + round-based) → Mitigation: document that round-based is primary; reconcile later.
- [Risk] Shield rebuild could outpace stripping and stall fights → Mitigation: rebuild mechanics deferred to items phase with attrition bounds as a stated requirement there.
- [Risk] Damage scaling could one-shot → Mitigation: balance Health/shield values vs potency in `balance.rs`, tune via sim harness.
- [Risk] Four types × two shields × resistances is a large test matrix → Mitigation: unit-test each mapping and one immunity/resistance case per type.

## Open Questions

- **Reward timing:** essence granted once on victory (default), or per enemy defeated (mid-battle signature growth)?
- **Enemy variety:** identical-stat enemies (simplest) or per-enemy stat tables (content)?
- **Poison application:** which attacks/statuses apply poison — item-driven only for now, or a baseline enemy ability?