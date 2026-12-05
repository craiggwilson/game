# Design

## Context

The core already has: a deterministic 1v1 `resolve_combat` (instant potency-vs-defense comparison), the `Energy`/`Stability`/`UniquenessState` model, corruption as a risk/reward lever, a `Health` component (currently a regen-only placeholder), and a pure-rules + thin-ECS-systems architecture. This change layers a sustained battle loop on top, headlessly. See the archived `core-energy-and-combat` change for the underlying mechanics.

## Goals / Non-Goals

**Goals:**

- A round-based 1-vs-N battle loop that reuses the existing potency/defense/energy mechanics.
- Damage derived from the existing breakthrough comparison, so there is no competing combat math.
- Health, elimination, and per-round state ticking, all pure and unit-tested.
- Round-by-round data a future presentation layer can render.

**Non-Goals:**

- Rendering/visuals (presentation layer, later).
- AoE attacks, statuses/buffs beyond corruption, enemy AI variety (content, Phase 3+).
- Meta-progression or reward-choice UI.

## Decisions

### Damage = breakthrough margin (with a chip floor)

Each clash computes `margin = effective_potency − effective_defense`. The target loses Health equal to the margin, floored at a chip value (default 1) so battles always progress. This reuses the exact comparison already tested in `combat-resolution` and adds only a floor.

**OPEN — chip vs pure breakthrough:** the chip floor guarantees progress, but a purist reading of "break through the defense" would deal 0 on a blocked hit. Default is chip = 1; flipping to 0 is a one-constant change. (See Open Questions.)

### Player acts first, then the swarm

Within a round the player strikes the frontmost enemy, then every survivor strikes the player. Player-first gives a slight initiative edge and keeps the resolution order trivially deterministic.

### Frontmost targeting, single-target

The player always hits the frontmost surviving enemy; there is no player targeting input (it is an auto-battler — the player prepares via build, not mid-fight). AoE is future work.

### Corruption is carried in, applied per round

Corruption/uniqueness states are whatever the character holds entering the battle; each round applies the corruption potency bonus and degrades items while corrupted. Signature does not grow mid-battle (essence is granted on victory), so instability is stable during a fight. (Enemies draining stability is a richer future mechanic, not this change.)

### Health is the whittle-down resource

The existing `Health` component becomes meaningful: enemies start at a balance-defined Health and are removed at 0; the player loses at 0. Health and chip values live in `balance.rs`.

### Relationship to combat-resolution

The instant `resolve_combat` (winner + reward from one clash) remains available as a single-clash primitive. The round-based loop is the primary combat model going forward; a 1v1 is the N=1 case. Reconciling the two is a follow-up, not a blocker.

## Risks / Trade-offs

- [Risk] Two combat models coexist (instant + round-based) → Mitigation: document that round-based is primary; reconcile later.
- [Risk] Chip floor vs pure breakthrough is a feel decision → Mitigation: one constant, easy to flip after playtesting.
- [Risk] Damage scaling could one-shot → Mitigation: balance Health vs potency in `balance.rs` and tune via the sim harness.

## Open Questions

- **Damage floor:** chip (min 1, default) or pure breakthrough (0 on a blocked hit)?
- **Reward timing:** essence granted once on victory (default), or per enemy defeated (mid-battle signature growth)?
- **Enemy variety:** identical-stat enemies (simplest) or per-enemy stat tables (content)?