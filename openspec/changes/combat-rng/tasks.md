# Tasks

## 1. Shared RNG module

- [ ] 1.1 Create `crates/game/src/rng.rs`: move `Rng`, `mix64`, and
  `SPLITMIX_GOLDEN` out of `reward.rs` (design D1), add the per-mille chance
  roll (`roll(&mut self, permille: i32) -> bool`), and the combat seed
  derivation `battle_seed(run_seed, wave_index)` mirroring `offer_seed`'s
  mix. Re-point `reward.rs` at the module with its draw order untouched.
  Verify: the moved `Rng` tests pass in the new home; a new test proves the
  offer stream is bit-identical — `offer_rewards(0x55, wave, &[])` for
  waves 1..10 returns the same names and order as before the move (capture
  the pre-move output first, e.g. via the sim harness or a scratch run).
- [ ] 1.2 Document the module boundary: `rng.rs` module doc states it is
  the single source of the core's randomness and that streams are derived
  per domain (offers, battles); `reward.rs`'s doc drops the "confined to
  reward offers" claim accordingly. Verify: `cargo doc -p game` builds with
  no broken intra-doc links.

## 2. Seeded battles and the Chances profile

- [ ] 2.1 Add the `Chances` struct (design D3) beside `Resistances` in
  `battle.rs`, a `chances` field on the shared `BattleCombatant` (Default
  zero), the `balance::ENEMY_CHANCES` base profile constant, and the fills
  in `Battle::new`: the player folds from `items.iter().chain(&pack)` via a
  new `items::apply_chances`; every enemy copies the base profile. Verify:
  a unit test builds a player with a chance-granting `EffectKind` (stubbed
  until task 3.1 lands the real variants) equipped and in the pack and
  asserts the profile totals, and a second asserts every enemy carries the
  base profile at any wave.
- [ ] 2.2 Add the battle seed (design D2): a private `rng: Rng` field on
  `Battle`, `Battle::new_with_seed(player, entries, seed)`, and
  `Battle::new` delegating with the documented canonical seed `0`. Verify:
  stepping tests confirm the same seed and inputs produce an identical
  trace, and per-exchange/whole granularity still agrees (the existing
  granularity tests keep passing unchanged).

## 3. Chance effects on items

- [ ] 3.1 Add the six passive `EffectKind` variants (design D9:
  `CritChance`, `CritDamage`, `Dodge`, `StunChance`, `CounterChance`,
  `Luck`) with doc comments stating the fold; update the `items.rs` /
  `itemization.rs` match arms and the `items::chances` aggregation helper.
  Verify: unit tests per variant assert the fold totals (equipped + pack,
  zero default) and that no variant is treated as triggered
  (`is_triggered`/`fires` unchanged).

## 4. Chance mechanics in the round loop

- [ ] 4.1 Crit (design D5): roll the crit slot per physical strike in the
  fixed order (design D4) — the player's volley attacks and the enemies'
  strikes alike; scale power before `apply_damage` with the house rounding
  (the player's through the volley fold, the enemy's through its raw
  potency); solar/lunar strikes and poison ticks never roll or mark; add
  `MAX_CRIT_DAMAGE_PERMILLES = 500` to `balance.rs` and cap the fold.
  Verify: unit tests — a seeded battle with crit chance 1000‰ and crit
  damage +300‰ deals exactly the scaled damage (assert the numbers), a
  1000‰-crit attacker's solar strike never crits, a zero-crit battle never
  marks a strike, an enemy crit lands scaled damage, and the cap holds at
  extreme folds.
- [ ] 4.2 Dodge and counter (design D4/D7), both sides: roll the dodge slot
  per incoming strike; on a nullified strike record the new `Dodge` exchange
  and skip damage; on a landed strike roll the counter slot and, on a fire,
  resolve the counter (player: the volley plan's first attack through the
  same fold; enemy: its own attacking strike; empty loadout: no counter).
  Verify: unit tests — a 1000‰-dodge player nullifies every enemy strike
  with no Health/shield loss; a 1000‰-dodge enemy nullifies volley attacks;
  a landed strike at 1000‰ counter records the expected strike from the
  defender; a dodged strike never counters; a counter never rolls further
  slots; a counter kill removes the enemy from the phase's remaining
  strikes.
- [ ] 4.3 Stun (design D6): roll the stun slot per landed strike; add
  `stunned` to `BattleCombatant`; the phase that follows skips and consumes
  — the enemy phase for a stunned enemy, the volley position for a stunned
  player. Verify: unit tests — a stunned enemy fires no attack the next
  phase and the flag is consumed (a later phase attacks normally); a stunned
  player fires no volley the next round and the flag is consumed; poison and
  item effects still tick a stunned combatant; re-stun refreshes the skip.
- [ ] 4.4 Log shapes (design D13): `Strike.crit`, the `Dodge`/`Stun`
  payloads and `StepEvent` variants, the `RoundLog` vectors; the roll-order
  pin (design D4) gets a stream-consumption test. Verify: a trace test
  replays a seeded battle from its `RoundLog` alone and reconstructs the
  crits, dodges, and stuns with their actors named (the self-contained-log
  property extended to the new exchanges).

## 5. Luck in offer generation

- [ ] 5.1 Add the `luck_permille` parameter to `offer_rewards` and the Rare
  weight shift (design D8: `LUCK_WEIGHT_DIVISOR = 100` in `balance.rs`, no
  cap — stacked luck is a legitimate exploit). Update both callers in
  lockstep: `examples/gameplay.rs` passes the loadout's total luck;
  `prototype/src/run.rs` passes the loadout's total luck (or `0` with a
  `shortcut:` comment if the prototype's loadout fold is not yet wired —
  flag it in the task note). Verify: unit tests — the same seed/wave/unlocks
  with different luck produce different milestone offers and identical
  ordinary-wave offers; zero luck reproduces the pre-change offer stream
  bit-for-bit.

## 6. Catalog batch

- [ ] 6.1 Add the six chance items (design D10) as `RewardChoice` builders
  in `reward.rs`, joining the offer pool at the stated rarities, with the
  blurbs matching the house style; the values are placeholders — the
  balance lane owns them. Verify: a pool test asserts each item is
  reachable at its rarity (milestone pool includes the Rares; ordinary
  waves the Commons), and an equip test asserts each effect folds into the
  profile (task 3.1's helper) end to end.

## 7. Text example wiring and arc re-baseline

- [ ] 7.1 Seed each fight from the run seed (design D2/D11):
  `Battle::new_with_seed(player, foes, rng::battle_seed(RUN_SEED, index))`
  in the example's fight path; print the new exchanges in the round/log
  output — crit marks on physical strikes, dodge and stun lines naming
  actors on either side, and counters reading as strikes from whoever
  countered. Verify: `cargo run -p game --example gameplay -- --fast` runs
  to the run's end without panic; the interactive path still steps waves.
- [ ] 7.2 Feed the run's luck to offers (task 5.1's example side) and
  re-baseline the committed arc (design D11): run the `--fast` probe,
  record the new fall wave and the shifted beats in the `RUN_SEED` doc
  comment; adjust wave/balance constants only if the fall point drops
  below ~10 waves (note any adjustment in the change's verification).
  Verify: the probe clears the recorded baseline and falls at the next
  wave; a second `--fast` run replays the identical arc (the seed
  reproducibility property, end to end).

## 8. Prototype lockstep slice

- [ ] 8.1 Land the presentation-lane edits the core change forces: the
  `step_line` match arms for `Dodge`/`Stun` (and crit marks in the strike
  line), `playback.rs` seeding fights with the derived battle seed, and
  `run.rs`'s `offer_rewards` call carrying the loadout's luck. Coordinate:
  `prototype-playable-ui` is complete and committed — these are additive
  edits; note them in the change's verification for Craig's review.
  Verify: `cargo check -p bevy_prototype` and `cargo clippy -p
  bevy_prototype --all-targets -- -D warnings` are clean; a `PROTO_AUTOPLAY`
  smoke run progresses waves without panic.

## 9. Hard gates

- [ ] 9.1 `cargo fmt --all -- --check`; `cargo clippy --all-targets -- -D
  warnings`; `cargo test --all --all-targets` all green; the re-baselined
  probe clears its recorded arc and replays identically; the text
  frontend's per-round flow is unchanged apart from the new exchanges
  (`fight_interactive` spot-check); `openspec validate combat-rng --strict`
  passes.

## Workflow follow-up

- Archive per the project convention (sync specs, move to
  `openspec/changes/archive/`) after Craig approves the apply and the
  grounding decisions (design D1–D13) survive review.
- Balance tuning (Phase 4's open half) takes over from the re-baselined
  arc; the chance-item values (design D10) are its first levers.