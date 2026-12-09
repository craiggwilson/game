# persistent-health — Design

Decisions recorded for Craig's veto. Numbers marked *(balance)* are probes
targets, re-tuned during implementation, not fixed here.

## Decision 1 — Health persists between waves; shields reset per battle

Health carries from a fight's end into the next fight. Shields are rebuilt at
each battle's start (as today), so the attrition lives in Health while shields
stay a per-wave tactical buffer.

*Why:* Health is the persistent life resource the roguelite framing wants spent
across a run; shields are an absorption buffer that reads naturally as a
per-encounter resource. Persisting Health alone creates the attrition tension
and makes a future heal-potion meaningful, while leaving the shield mechanics
(and the existing `RebuildShield` in-combat effect) untouched.

*Alternative considered:* persist shields too (full-body attrition). Rejected —
it neuters the shield as a per-wave resource and compounds attrition faster
than the re-tune can comfortably hold. *(Vetoable.)*

## Decision 2 — The sanctum fully heals; no between-wave regeneration

A new run starts at full Health (existing `begin_run`). Within a run there is
**no** silent Health regen between waves — recovery is an explicit resource
(potions, re-tuned balance), not a hidden tick.

*Why:* the sanctum loop (run → defeat → spend → next run) already resets the
character; keeping the between-run reset preserves the roguelite loop. A silent
between-wave regen would undercut the attrition tension and the future potion
economy — recovery should be a decision the player makes, not a free trickle.

*Alternative considered:* partial regen between waves (softens attrition).
Rejected for now — it weakens the need for recovery items and blurs the
attrition model; can be revisited if the re-tune proves too brutal. *(Vetoable.)*

## Decision 3 — This change ships the foundation + the re-tune, not potions

`persistent-health` lands the attrition model and re-commits the arc. It does
**not** add potions; `active-potion-use` builds the recovery machinery on top.
The re-tune keeps a well-played run winnable without potions (weaker enemies /
tuned scaling), so the game is not strictly worse between the two changes.

*Why:* isolating the balance-model change lets the re-tune be validated on its
own (probe runs, arc trajectory) before potion machinery stacks on it. Mixing
the re-tune with new item machinery would make neither independently verifiable.

*Consequence to flag:* the arc committed by `balance-pass` (fresh-body, defeat
at wave 12 on seed 0x55) is retired; a new arc is probed and committed here.

## Decision 4 — Auto-battler determinism is preserved

The combat core stays a pure, deterministic round loop; persistence changes what
the frontends carry between fights, not how a fight resolves. Wave generation
stays RNG-free. The re-tune is probed with the same seed-determinism discipline
as `balance-pass`.

## Re-tune plan *(balance)*

- Target: a well-played run on the demo seed reaches a target depth (~10–12
  waves) under attrition, with defeat ending the run (the wave-progression
  guarantee that scaling outpaces bounded growth still holds).
- Levers: `WAVE_HEALTH_PER_WAVE`, enemy potency/HP, `BATTLE_START_HEALTH`,
  corruption reachability — moved only as far as the probe demands.
- Probe method: same sweep/probe harness as `balance-pass`; commit the new arc
  and record the trajectory in this change's archive.

## Re-tune result *(balance)*

Three constants moved. The budget lever alone proved too blunt — a flat budget
scales steeply against compounding enemy damage (probe: budget 40 falls wave 6,
budget 80 falls wave 8) — so the re-tune weakens enemy damage and lifts the
budget together instead.

- `START_HEALTH` (both frontends): 40 → 60 — the run's Health budget. The lever
  list above named `BATTLE_START_HEALTH`, but the player's budget is the
  frontends' `START_HEALTH` (the core default only fills stat blocks that set
  none), so that is the constant moved. *(Vetoable.)*
- `WAVE_POTENCY_EVERY`: 3 → 7 — enemy potency is the damage that grinds the
  carried budget, so a gentler slope keeps attrition gradual.
- `WAVE_HEALTH_PER_WAVE`: 4 → 2 — a flatter Health slope keeps late battles
  from dragging.

`BATTLE_START_HEALTH` and corruption reachability were left alone; the probe did
not demand them.

Probe trajectory (seed 0x55, `--fast`, fresh save), defeat wave by step:
budget 40 / potency 3 / health 4 → wave 6; budget 80 / potency 3 / health 4 →
wave 8; budget 60 / potency 5 / health 2 → wave 10; budget 60 / potency 7 /
health 2 → wave 12 (final).

The final arc clears 11 waves and falls at wave 12, matching the retired
fresh-body arc's depth, with every beat still landing: Massive Rift completes by
wave 4, corruption at wave 5, the Era 6 Elixir answered at wave 11's reward,
and Uniqueness ascension at wave 12 before attrition ends the run. This
supersedes the `balance-pass` committed trajectory — the body is no longer
rebuilt fresh each fight, so that arc no longer reproduces.

## Test adjustments *(tests)*

None needed. Carried Health rides the existing `&run` / `&mut run` arguments, so
no `player_combatant` / `carry_back` signature changed and no caller moved. The
wave-scaling tests still hold under the new slopes (monotonicity intact; w10000
Health 20,012 > 14,000, potency 4,293 > 1,200). Two new example tests cover the
attrition model (health persists across a fight; `carry_back` writes the ending
Health home). Full gate: 170 core + 6 example tests green, clippy strict and
fmt clean.
