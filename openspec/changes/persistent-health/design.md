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
