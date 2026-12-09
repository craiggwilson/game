# Tasks

## 1. Core: the attrition model (crates/game)

- [ ] 1.1 A run-state carrier for carried-over Health: the run carries the
  player's current Health between fights (a plain field on the run state the
  frontends already carry), with a pure constructor for a fresh run at full
  Health. Decide the exact home (a small `run` type in the core vs. the
  frontends' `Run` structs) and keep the combat core itself unchanged.
- [ ] 1.2 Battle construction reads carried Health: `player_combatant`-equivalent
  builds the combatant at the carried Health (not `START_HEALTH`), shields at
  maximum. Both frontends' `carry_back` writes the fight's ending Health back
  into the run.
- [ ] 1.3 The sanctum / `begin_run` resets Health to full for a new run (no
  between-wave regen anywhere in the loop).

## 2. Balance re-tune + new committed arc

- [ ] 2.1 Probe the attrition arc on the demo seed with the `balance-pass`
  harness: find the wave constants (and, only if the probe demands,
  `BATTLE_START_HEALTH` / enemy potency) that carry a well-played run to the
  target depth (~10–12 waves) under accumulating damage. Record the trajectory.
- [ ] 2.2 Commit the new arc (seed, wave trajectory, the corruption/Uniqueness
  beats if they still land) and retire the fresh-body arc from the balance-pass
  archive's committed trajectory. Update `balance.rs` constants as the probe
  moves them; note every constant moved in this change's archive.

## 3. Tests

- [ ] 3.1 Health persists: a fight's ending Health carries into the next
  battle's start; a fresh run starts full; no between-wave regen. Shields are
  full at each battle start regardless of carried Health.
- [ ] 3.2 Determinism holds: wave generation stays RNG-free; the same seed +
  carried-Health trajectory replays identically. The existing core + example
  tests stay green — list any legitimate adjustments (the `player_combatant`
  / `carry_back` signature changes touch callers).

## 4. Docs

- [ ] 4.1 Update `openspec/brainstorming/` (game_design roadmap + the recovery
  model note) to reflect the attrition model; note that between-wave healing
  now means something and that `active-potion-use` supplies the recovery items.
