# Design

## Context

The core already has: a deterministic 1v1 `resolve_combat` (instant potency-vs-defense comparison), the `Energy`/`Stability`/`UniquenessState` model with solar/lunar components, corruption as a risk/reward lever, a `Health` component (currently a regen-only placeholder), and a pure-rules + thin-ECS-systems architecture. This change reworks combat into a sustained round-based system with two depletable shields and typed damage, headlessly. See the archived `core-energy-and-combat` change for the underlying mechanics.

## Goals / Non-Goals

**Goals:**

- A round-based 1-vs-N battle loop (player vs formation) with player-first, frontmost targeting, firing whole attack loadouts.
- Two shields (physical, magical) that absorb damage before Health, with overflow into Health.
- Four damage types (physical, solar, lunar, poison), with per-type resistance/immunity/vulnerability.
- Poison as a damage-over-time status that bypasses shields and is cleansable.
- Per-enemy essence rewards granted on defeat, so the player's signature can shift mid-battle.
- All pure, unit-tested, with balance constants in `balance.rs`.
- Round-by-round data a future presentation layer can render.

**Non-Goals:**

- Rendering/visuals (presentation layer, later).
- Shield-rebuild mechanics beyond the hook (items phase).
- AoE attacks, enemy AI variety, meta-progression (content, later phases).
- Specific enemy content beyond the per-enemy stat table data model.

## Decisions

### Two shields, two attack families

Each combatant carries a **physical shield** and a **magical shield**. Attack mapping:

| Type | Targets | After the shield breaks |
|---|---|---|
| physical | physical shield | overflow → Health |
| solar / lunar | magical shield | overflow → Health |
| poison | bypasses both | DoT ticks Health each round |

This makes loadouts two-sided: an enemy (or player) weak on one shield family is exploitable, immunities force counter-builds, and a mixed loadout meets a different defence on each swing. That is the preparation loop the design exists for.

### Damage = effective power, overflow carries

An attack computes `effective_power` from potency via the existing energy factor and corruption bonus, then applies the type mapping above. Overflow past a broken shield carries into Health (confirmed by the user) — big hits feel powerful and reward breaking through.

### Per-type resistance, immunity, and vulnerability

Each combatant carries a resistance value per damage type. Immunity → 0 damage; positive resistance → fixed reduction; negative resistance (vulnerability) → amplification. It applies to whatever the damage would hit (the matching shield, or Health once that shield is down, or poison ticks). Exact numbers are balance, tuned via the sim harness.

### Poison is a DoT status

Poison applies a status that ticks Health each round, bypassing shields, until it expires or is cleansed. Ties into purification mechanics. Stacking and tuning are balance concerns; the spec fixes only "ticks, bypasses, cleansable."

### Rewards are per enemy, granted on defeat

Each enemy in the formation carries an essence reward (from its stat table entry). Defeating an enemy grants that essence to the player's signature immediately, mid-battle — not lumped at victory. A kill can therefore shift the energy factor or trigger corruption at a dramatic moment (user: "It could turn the battle.").

### Enemies are per-enemy stat tables

Each enemy is defined by a stat table entry: potency, physical/magical shield, Health, per-type resistance/immunity/vulnerability, attack loadout, innate abilities (e.g., poison), and essence reward. Formations are built from these entries. This is the data model the battle loop consumes; specific enemy content is a later phase.

### Poison sources differ by side

The player acquires poison only from items/abilities. Enemies can innately apply poison (or other typed damage) as part of their stat table — e.g., a snake-like enemy. The poison DoT mechanic is shared; only the application sources differ.

### Energy and corruption still layer on top

The energy factor and corruption potency bonus modify effective power for all damage output, so a corrupted character strips shields and lands elemental hits harder while their items rot each round. The player's signature can grow mid-battle: each defeated enemy grants essence immediately, so a kill can shift the energy factor or push the player across the corruption margin. The per-round tick re-evaluates corruption against the current signature.

### Shields can be rebuilt — hook only

The model reserves a rebuild mechanism (items/abilities restore a depleted shield up to max). Specific mechanics (cooldowns, charges, attrition bounds) are deferred to the items phase per the user; the spec only requires the hook and the "no exceeding max" rule. Attrition concern (rebuild outpacing stripping → infinite fights) is noted as a balance risk for that phase.

### Round structure

Within a round: (1) poison ticks on all combatants, (2) the player fires its whole loadout at the frontmost survivors (carry-over retargeting), (3) every surviving enemy fires its loadout at the player, (4) the energy/stability/corruption state machine ticks once. Defeated enemies (Health ≤ 0) leave the formation immediately after the strike that killed them and grant their essence to the player's signature.

### Relationship to combat-resolution

The instant `resolve_combat` remains available as a single-clash primitive. The round-based loop is the primary combat model going forward; a 1v1 with no shields is the degenerate case. Reconciling the two is a follow-up, not a blocker.

## Risks / Trade-offs

- [Risk] Two combat models coexist (instant + round-based) → Mitigation: document that round-based is primary; reconcile later.
- [Risk] Shield rebuild could outpace stripping and stall fights → Mitigation: rebuild mechanics deferred to items phase with attrition bounds as a stated requirement there.
- [Risk] Damage scaling could one-shot → Mitigation: balance Health/shield values vs potency in `balance.rs`, tune via sim harness.
- [Risk] Four types × two shields × resistances/vulnerabilities is a large test matrix → Mitigation: unit-test each mapping and one immunity/resistance/vulnerability case per type.
- [Risk] Mid-battle essence gain can backfire — signature growth lowers the energy factor or triggers corruption at a bad moment → Mitigation: that is the intended tension ("it could turn the battle"); tune essence values in `balance.rs`.

## Resolved (was Open Questions)

- **Reward timing:** per enemy defeated, granted immediately mid-battle — a kill can shift the energy factor or trigger corruption.
- **Enemy variety:** per-enemy stat tables.
- **Poison application:** item-driven for the player; enemies can apply innately via their stat table.