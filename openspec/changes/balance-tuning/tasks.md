# Tasks

## 1. Diagnosis pass (evidence)

- [ ] 1.1 Capture the current 12/13 arc's per-wave evidence from the
  `--fast` probe: Health trajectory (enter/exit per wave), incoming and
  outgoing damage per wave, and chance-exchange counts per side. Record the
  evidence table in this change's verification note. Verify: the table is
  recorded and the fall wave matches the `RUN_SEED` doc (13).

## 2. Knob iterations (the loop)

- [ ] 2.1 First pass — threat multiplier: move `ENEMY_CHANCES` per design
  D2 knob 1 (or the iteration's adjusted numbers); probe; record the
  constants from → to and the trajectory in the verification note. Verify:
  the probe runs to completion and the move is reported.
- [ ] 2.2 First pass — chance-item values: per design D2 knob 2; probe;
  record. Verify: the probe runs to completion and the move is reported.
- [ ] 2.3 First pass — reachability: move Wispwind Cloak to Uncommon per
  design D2 knob 3 (or the iteration's choice); probe; record. Verify: the
  probe runs to completion, the move is reported, and the arc's trace shows
  whether the picker now carries a chance item.
- [ ] 2.4 Iterate the loop — any knob family in design D2's order, any
  number of iterations, probe after each — until D1's band holds with D4's
  evidence, or the knob order is exhausted and Craig is asked. Verify: the
  final trajectory meets the band; every constant moved across all
  iterations is reported from → to.

## 3. Arc re-baseline

- [ ] 3.1 Record the final baseline in the `RUN_SEED` doc comment
  (`gameplay.rs`) and the verification note: cleared/fall waves, the beat
  summary, D4's evidence (the chance exchanges present in the final trace),
  and the full constants ledger. Verify: the doc matches the probe, and a
  second `--fast` run replays the arc identically.

## 4. Hard gates

- [ ] 4.1 `cargo fmt --all -- --check`; `cargo clippy --all-targets -- -D
  warnings`; `cargo test --all --all-targets`; `openspec validate
  balance-tuning --strict`; the probe replays identically on consecutive
  runs; the text frontend's per-round flow is unchanged
  (`fight_interactive` spot-check).

## Workflow follow-up

- Archive per the project convention after Craig approves the apply (the
  change declares `skip_specs: true` — no spec sync).
- The dead-player-revives-via-auto-drink hole remains open (`combat-rng`'s
  workflow follow-up).