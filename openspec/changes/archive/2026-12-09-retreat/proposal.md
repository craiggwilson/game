## Why

Retreating is the last named item of the combat-agency layer Craig sketched
("choosing which enemy to attack and retreating as later expansions of the
same agency layer", 2026-12-08). `combat-agency` shipped the seam it hangs
from — steppable rounds with between-round player actions — and deferred the
flee semantics itself ("semantics can follow later", Craig). The semantics are
decided here, recorded vetoable in design.md.

The reconstraining facts: shards bank at run end as a pure function of depth
reached, and defeat is the only run-ending action today. A run-ending retreat
is mechanically identical to losing the fight (death is always available, so
it adds no decision) and was rejected. The first grounding advanced the wave
counter on retreat; Craig revised that (2026-12-09): retreat "shouldn't mean
'skip the wave.' The wave that was retreated from has to be repeated." Under
the repeated-wave semantics a retreat never advances depth — the shard farm
closes structurally — and Craig chose to keep the once-per-run bound for now.

## What Changes

- **Retreating ends the fight; the wave repeats**: between rounds the player
  may withdraw from the fight. Attrition carries as-is (Health after the last
  resolved round), essence earned so far is kept (it is granted on kill
  anyway), the wave's reward choice is forfeit — reward offers are
  victory-gated, so nothing changes there — the wave counter does not advance,
  and the run re-fights the same encounter: generation is deterministic from
  the index, so the repeat is the same fight, entered with the attrition it
  carried out.
- **Once per run** (Craig, 2026-12-09): a second attempt is refused. Repeat
  semantics already close the depth farm — a retreated wave does not advance
  depth — and the bound keeps the acknowledged scouting loop (enter, read the
  opposition, retreat, re-equip, return) to a single use per run.
- **A new battle ending**: `BattleResult::Retreated` — the run loop treats it
  as "continue without a reward", not as a run end. The core exposes a pure
  retreat seam; the stepper stops and no further rounds resolve.
- **A human decision, never automatic**: no auto-retreat policy in either
  autobattle setting — the same principle as the deferred auto-throwing. Both
  frontends reach it through the between-round agency seam (text example
  prompt, prototype `StepWait`).
- **`--fast` never retreats**: scripted runs and the committed arc stay
  unchanged.
- **Spec deltas**: a new `retreat` capability, and `round-based-combat`
  MODIFIED — the battle-ending requirement gains the retreat ending.

## Out of Scope

- **Auto-retreat policy** — retreating is a human decision; an autobattle
  policy for it has no settled rationale (same standing as auto-throwing).
- **Cost-based retreat bounds** (essence cost, damage, escalating costs) —
  once-per-run is the smallest bound that closes the shard exploit; a cost
  model is a vetoable upgrade.
- **Retreat mid-strike** — the action pauses between whole rounds, like all
  agency in this layer; finer seams stay deferred.
- **Auto-throwing offensive consumables** and **carried trigger items becoming
  actively usable** — still deferred in the same layer.
- **Unbounded retreat / repeated scouting** — repeat semantics make retreat
  usable as scouting (retreat, re-equip for the encounter, return); Craig
  acknowledged this and chose to keep the once-per-run bound for now. Revisit
  if unbounded retreat is ever considered.