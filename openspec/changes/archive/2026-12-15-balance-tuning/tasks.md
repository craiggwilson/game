# Tasks

## Verification notes

### 1.1 — Baseline evidence (seed 0x55, pre-tuning)

Probe: `cargo run -p game --example gameplay -- --fast` (`/tmp/opencode/probe-baseline.txt`).
Fall wave 13 — matches the `RUN_SEED` doc (clears 12 / falls 13). Health budget
is a flat 60 (`START_HEALTH`; the maximum never grows).

| wave | in HP | out HP | burn | rounds | out dmg | in dmg | E-dodge | P-dodge | E-crit | P-crit | P-stun | E-stun |
|------|-------|--------|------|--------|---------|--------|---------|---------|--------|--------|--------|--------|
|  1   |  60   |  60    |   0  |   2    |   14    |   0    |    0    |   0     |   0    |   0    |   0    |   0    |
|  2   |  60   |  60    |   0  |   2    |   16    |   0    |    0    |   0     |   0    |   0    |   0    |   0    |
|  3   |  60   |  60    |   0  |   4    |   36    |   0    |    0    |   0     |   0    |   0    |   0    |   0    |
|  4   |  60   |  60    |   0  |   4    |   40    |   0    |    0    |   0     |   0    |   0    |   0    |   0    |
|  5   |  60   |  54    |   6  |   8    |   66    |   6    |    1    |   0     |   0    |   0    |   0    |   0    |
|  6   |  54   |  47    |   7  |   8    |   72    |   7    |    1    |   0     |   0    |   0    |   0    |   0    |
|  7   |  47   |  39    |   8  |   8    |   78    |   8    |    0    |   0     |   0    |   0    |   0    |   0    |
|  8   |  39   |  22    |  17  |   7    |   84    |  17    |    1    |   0     |   1    |   0    |   1    |   0    |
|  9   |  22   |  30    |  -8  |   5    |   90    |  12    |    0    |   0     |   0    |   0    |   0    |   0    |
| 10   |  30   |  20    |  10  |   5    |   96    |  10    |    1    |   0     |   0    |   0    |   0    |   0    |
| 11   |  20   |  11    |   9  |   5    |  102    |   9    |    0    |   0     |   1    |   0    |   0    |   0    |
| 12   |  11   |   5    |   6  |   4    |  108    |   6    |    1    |   0     |   0    |   0    |   0    |   0    |
| 13   |   5   |   0    |   5  |   2    |   41    |   5    |    1    |   0     |   1    |   0    |   0    |   0    |

Wave 13 is the fall (no BETWEEN WAVES Health line after it — the run ends).
Wave 9's negative burn is the auto-drink save: the trace shows
`you drink a healing potion — +20 health` inside wave 9 (22 in, 30 out).

Columns: E-dodge = enemy nullified the player's strike; P-dodge = player
nullified an enemy strike; E-crit = enemy crit on the player; P-crit = player
crit; P-stun = player stunned; E-stun = enemy stunned. Dodge semantics per the
example's print: `Dodge { attacker, victim }` where the victim nullified the
strike, printed `{attacker} dodges {victim}` — so "You dodges Reaver" is the
enemy (Reaver) dodging the player's strike.

Beats (all confirmed in the trace): corruption at wave 5 (`state: Corrupted`),
answered by wave 6's reward — `→ chose [Uncommon] Purifying Locket`; Uniqueness
by wave 6 (first `state: Unique { ability: "Uniqueness" }` inside wave 6);
Massive Rift set complete visible from wave 6's loadout header
(`sets: Massive Rift (+200‰ potency)`, completed at wave 5's Iron Sword);
auto-drink saves the run at wave 9.

Chance exchanges, all enemy-side — the player-side count is zero (the arc's
player never carries a chance item; `Chances::default()` is all zeroes):

- wave 5: Reaver dodged your strike
- wave 6: Reaver dodged your strike
- wave 8: Wisp crit (3 dmg on you)
- wave 8: you were stunned
- wave 8: Wisp dodged your strike
- wave 10: Wisp dodged your strike
- wave 11: Gargoyle crit (3 dmg on you)
- wave 12: Brute dodged your strike
- wave 13: Gargoyle dodged your strike
- wave 13: Reaver crit (3 dmg on you)

Note: the briefing's claim that the wave-13 Reaver crit is the *only* chance
exchange in the trace is not what the probe shows — the trace carries 6 enemy
dodges, 3 enemy crits, and 1 player stun (above). All are enemy-side; the
player-side zero holds either way.

### 2.1 — Iteration 1: threat multiplier halved (`ENEMY_CHANCES`)

Constants (per-mille): dodge 40→20, crit_chance 40→20, crit_damage 200→150,
stun_chance 20→10, counter_chance 20→10 (design D2 knob 1, as proposed).

Trajectory (`/tmp/opencode/probe-i1.txt`): still **clears 12 / falls 13**.
The halving shifts the RNG stream but not the outcome — the burn profile is
near-identical (wave-8 spike 17 unchanged; wave 13 entered at 8 HP instead of
5):

| wave | in HP | out HP | burn | rounds | out dmg | in dmg | E-dodge | P-dodge | E-crit | P-crit | P-stun | E-stun |
|------|-------|--------|------|--------|---------|--------|---------|---------|--------|--------|--------|--------|
|  1   |  60   |  60    |   0  |   2    |   14    |   0    |    0    |   0     |   0    |   0    |   0    |   0    |
|  2   |  60   |  60    |   0  |   2    |   16    |   0    |    0    |   0     |   0    |   0    |   0    |   0    |
|  3   |  60   |  60    |   0  |   4    |   36    |   0    |    0    |   0     |   0    |   0    |   0    |   0    |
|  4   |  60   |  60    |   0  |   4    |   40    |   0    |    0    |   0     |   0    |   0    |   0    |   0    |
|  5   |  60   |  54    |   6  |   8    |   66    |   6    |    0    |   0     |   0    |   0    |   0    |   0    |
|  6   |  54   |  47    |   7  |   8    |   72    |   7    |    1    |   0     |   0    |   0    |   0    |   0    |
|  7   |  47   |  39    |   8  |   8    |   78    |   8    |    0    |   0     |   0    |   0    |   0    |   0    |
|  8   |  39   |  22    |  17  |   7    |   84    |  17    |    1    |   0     |   1    |   0    |   1    |   0    |
|  9   |  22   |  30    |  -8  |   5    |   90    |  12    |    0    |   0     |   0    |   0    |   0    |   0    |
| 10   |  30   |  22    |   8  |   5    |   96    |   8    |    0    |   0     |   0    |   0    |   0    |   0    |
| 11   |  22   |  14    |   8  |   5    |  102    |   8    |    0    |   0     |   0    |   0    |   0    |   0    |
| 12   |  14   |   8    |   6  |   4    |  108    |   6    |    1    |   0     |   0    |   0    |   0    |   0    |
| 13   |   8   |   0    |   8  |   4    |  100    |   8    |    1    |   0     |   0    |   0    |   0    |   0    |

Chance exchanges (all enemy-side; D4 mechanics still live): wave 6 Reaver
dodge, wave 8 Wisp crit + player stun + Wisp dodge, wave 12 Brute dodge,
wave 13 Gargoyle dodge. Auto-drink still saves wave 9.

Verdict: knob 1 alone does not reach the band — the attrition arithmetic
(design diagnosis point 3) dominates. Continue the knob order per D2.

### 2.2 — Iteration 2: chance-item values halved

Constants (per-mille, design D2 knob 2 as proposed): Wayfinder's Edge
CritChance 150→75, Sunforge Brand CritDamage 300→150, Wispwind Cloak Dodge
100→50, Thunder Maul StunChance 100→50, Thornbed Buckler CounterChance
100→50; Lunar Coin Luck stays 100 (feeds offer weights, not combat math).
Blurbs updated to match (+7.5% / +15% / +5% / +5% / +5%).

Trajectory (`/tmp/opencode/probe-i2.txt`): **byte-identical to iteration 1**
— clears 12 / falls 13, same exchanges. Expected: the arc's picker never
carries a chance item (the batch is milestone-pool Rare-only and the picker
is set-first), so the values cannot touch this arc; the move answers
Craig's "way too high" flag for play generally, and sets up knob 3.

### 2.3 — Iteration 3: reachability (Wispwind Cloak → Uncommon)

The move: Wispwind Cloak's Rarity Rare→Uncommon; the pool entry moved from
the milestone Rare push to the ordinary-wave pool at Uncommon weight
(`OFFER_WEIGHT_UNCOMMON`). Tests updated to the new placement (never
weakened): `the_pool_holds_the_full_catalog` and
`an_empty_unlock_set_leaves_the_base_pool_untouched` ordinary-pool count
43→44 (milestone 51 unchanged — the entry moved, it did not multiply);
`the_chance_batch_is_reachable_at_the_milestone_tier_only` now pins the
remaining five at Rare/milestone-only; a new
`wispwind_cloak_reaches_ordinary_waves_at_uncommon` sweep pins the new
placement (surfaces at ordinary waves, always Uncommon). The fold test's
Wispwind expectation moved with the 2.2 value (100→50).

Verification of the task's clause — does the arc's trace show the picker
carrying a chance item? **No.** Wispwind Cloak was never presented in any of
the 53 offers this seed's stream drew (reachability is restored in
principle — the seed-sweep test proves it surfaces across seeds — but the
0x55 stream simply never drew it).

The move's real effect on the arc was the pool-modulus shift the design
anticipated ("the iteration loop absorbs the shift") — and it absorbed hard
(`/tmp/opencode/probe-i3.txt`): **clears 53 / falls at 54**, far past the
12/13 baseline. The shifted stream handed the picker a different build:
defensive stacking (resistance items + the Petrificant Guard set's +4
physical resistance) instead of the baseline's Massive Rift timing.

| wave | in HP | out HP | burn | rounds | out dmg | in dmg | E-dodge | P-dodge | E-crit | P-crit | P-stun | E-stun |
|------|-------|--------|------|--------|---------|--------|---------|---------|--------|--------|--------|--------|
|  1   |  60   |  60    |   0  |   2    |   14    |   0    |    0    |   0     |   0    |   0    |   0    |   0    |
|  2   |  60   |  60    |   0  |   2    |   16    |   0    |    0    |   0     |   0    |   0    |   0    |   0    |
|  3   |  60   |  57    |   3  |   3    |   36    |   3    |    0    |   0     |   0    |   0    |   0    |   0    |
|  4   |  57   |  51    |   6  |   4    |   40    |   6    |    0    |   0     |   0    |   0    |   0    |   0    |
|  5   |  51   |  27    |  24  |   7    |   66    |  24    |    0    |   0     |   0    |   0    |   0    |   0    |
|  6   |  27   |  32    |  -5  |   5    |   72    |  15    |    1    |   0     |   0    |   0    |   0    |   0    |
|  7   |  32   |  14    |  18  |   4    |   78    |  18    |    0    |   0     |   0    |   0    |   0    |   0    |
|  8–49 | 14/34 | 14/34  |   0  | 3–8    |  84→330 |   0    |  ~1/w   |   0     |   0    |   0    |   0    |   0    |
| 50   |  34   |  22    |  12  |   9    |  336    |  12    |    0    |   0     |   1    |   0    |   0    |   0    |
| 51   |  22   |  31    |  -9  |   9    |  342    |  11    |    0    |   0     |   1    |   0    |   0    |   0    |
| 52   |  31   |  17    |  14  |  10    |  348    |  14    |    1    |   0     |   2    |   0    |   0    |   0    |
| 53   |  17   |   4    |  13  |  11    |  354    |  13    |    1    |   0     |   0    |   0    |   0    |   0    |
| 54   |   4   |   0    |   4  |   4    |  131    |   4    |    0    |   0     |   0    |   0    |   0    |   0    |

(Wave 13's -20 is the second auto-drink; the 8–49 row compresses 42 waves
of zero Health burn — enemy potency 4→10 nullified by the resistance stack,
strikes landing at power 0–1 on shields.)

Shape verdict against D1: the band's floor holds (53 ≥ 15) and D4 is amply
met (34 exchanges), belt saves fired (waves 6, 13, 51), but the run does
**not** read as a run: a wave-5 spike burns 40% of the budget in one wave,
then waves 8–49 are a zero-threat plateau — the opposite of gradual
attrition. The dominance engine: the stream shift removed the baseline's
Uniqueness-at-wave-6 beat; the player corrupts at wave 5 and stays
Corrupted to the end (no Purifying Locket in the stream), and Corrupted
grants up to +100% potency at high instability (`scale`'s cap) while the
resistance stack nullifies enemy physical strikes. Enemy threat (potency
3 + 1/7 waves) never catches the stack until wave ~50.

The loop continues at D2 knob 4 (iteration showed need — the design's own
trigger): the threat lever inside the wave-constants family is the enemy
potency slope.

### 2.4a — Iteration 4: knob 4 first probe (potency slope 7→3) — FAILED, reverted

`WAVE_POTENCY_EVERY` 7→3 (restore the pre-re-tune slope; enemy threat must
catch the resistance stack). Trajectory (`/tmp/opencode/probe-i4.txt`):
**clears 6 / falls at 7** — the steep slope kills the shifted stream's weak
early build outright (waves 4–7 burn 10 + 14 + 22 + 11 = 57 of 60 before the
resistance stack ever forms).

The two failure modes bracket the slope: steep (3) → early death (this
probe); flat (7) → the 42-wave late plateau (iteration 3). Intermediate
values trade one for the other — the early build is too weak to absorb any
potency rise at waves 5–7 (the stream delayed the first set completion to
wave 6), and the resistance stack is too deep for any slope to catch inside
a 15–20-wave horizon. The knob-4 slope direction cannot produce D1's shape
on the shifted stream.

### 2.4b — The revert: reachability move reverted, Rare-only stands

Judgment call (flagged for Craig): the evidence says the reachability
move's stream shift — not the curve — is what breaks D1's run-feel on seed
0x55. The design reserves rarities to the balance lane ("the balance lane
owns the final rarities") and the loop's mandate is to adjust within the
families as evidence dictates, so Wispwind Cloak returns to Rare-only and
the ordinary-wave pool returns byte-identical to the pre-change one. The
reachability goal (the arc's picker carrying a counter-chance) is given up
for this arc; Craig's 2026-12-14 Rare-only experiment is re-confirmed by
probe evidence, not by fiat. The knob-2 value halving stays (arc-neutral,
answers Craig's "way too high" flag).

Tests restored to the Rare-only placement (the assertions are the original
ones, tightened with the revert's provenance; the temporary
`wispwind_cloak_reaches_ordinary_waves_at_uncommon` test is removed with
the placement it pinned). `WAVE_POTENCY_EVERY` restored to 7 (iteration 4
left no move on it).

State after the revert = iteration 2's state (knobs 1 + 2, baseline pool).
Probe i5 (`/tmp/opencode/probe-i5.txt`) is the determinism gate: it must
replay iteration 1/2's 12/13 trajectory exactly. **It does** — i5 is
byte-identical to i2 modulo cargo's build-time line (12 cleared / falls 13,
same exchanges).

### 2.4c — Iteration 5: knob 4 on the restored stream (Health slope 2→1) — BAND HOLDS

`WAVE_HEALTH_PER_WAVE` 2→1 (the design's named re-flattening knob; enemy
Health growth halves, late battles stop dragging). Trajectory
(`/tmp/opencode/probe-i6.txt`): **clears 15 / falls at wave 16** — D1's
band holds (clear ≥15, fall at the next wave).

| wave | in HP | out HP | burn | rounds | out dmg | in dmg | E-dodge | P-dodge | E-crit | P-crit | P-stun | E-stun |
|------|-------|--------|------|--------|---------|--------|---------|---------|--------|--------|--------|--------|
|  1   |  60   |  60    |   0  |   2    |   14    |   0    |    0    |   0     |   0    |   0    |   0    |   0    |
|  2   |  60   |  60    |   0  |   2    |   15    |   0    |    0    |   0     |   0    |   0    |   0    |   0    |
|  3   |  60   |  60    |   0  |   4    |   32    |   0    |    0    |   0     |   0    |   0    |   0    |   0    |
|  4   |  60   |  60    |   0  |   4    |   34    |   0    |    0    |   0     |   0    |   0    |   0    |   0    |
|  5   |  60   |  57    |   3  |   6    |   54    |   3    |    0    |   0     |   0    |   0    |   0    |   0    |
|  6   |  57   |  51    |   6  |   7    |   57    |   6    |    1    |   0     |   0    |   0    |   0    |   0    |
|  7   |  51   |  45    |   6  |   7    |   60    |   6    |    0    |   0     |   1    |   0    |   1    |   0    |
|  8   |  45   |  31    |  14  |   6    |   63    |  14    |    0    |   0     |   2    |   0    |   1    |   0    |
|  9   |  31   |  23    |   8  |   5    |   66    |   8    |    0    |   0     |   0    |   0    |   0    |   0    |
| 10   |  23   |  17    |   6  |   4    |   69    |   6    |    0    |   0     |   0    |   0    |   0    |   0    |
| 11   |  17   |  31    | -14  |   4    |   72    |   6    |    0    |   0     |   0    |   0    |   0    |   0    |
| 12   |  31   |  25    |   6  |   4    |   75    |   6    |    1    |   0     |   0    |   0    |   0    |   0    |
| 13   |  25   |  19    |   6  |   4    |   78    |   6    |    1    |   0     |   0    |   0    |   0    |   0    |
| 14   |  19   |  13    |   6  |   4    |   81    |   6    |    0    |   0     |   0    |   0    |   0    |   0    |
| 15   |  13   |   1    |  12  |   4    |   84    |  12    |    0    |   0     |   0    |   0    |   0    |   0    |
| 16   |   1   |   0    |   1  |   1    |   11    |   1    |    1    |   0     |   0    |   0    |   0    |   0    |

Shape against D1: gradual attrition (the largest single-wave burn is 14 at
wave 8 — gentler than the 12/13 baseline's 17), the belt save matters
(wave 11's auto-drink, -14, keeps the run alive into the 3-foe grind), and
the baseline's beats survive nearly intact: corruption at wave 5 (answered
by wave 6's Purifying Locket), Uniqueness by wave 6, Massive Rift complete
at wave 5's reward (the Iron Sword); the auto-drink save moved from wave 9
to wave 11 as the late waves eased. The precedent's discipline — stop at
the first trajectory inside the target band — applies; no further retune
(D3: no retune beyond what D1 requires).

Test consequence: `wave.rs`'s `scaling_grows_without_bound` probed wave
10,000 against a `WAVE_BASE_HEALTH × 1000` bound; at slope 1 that wave
holds 10,013 Health and the bound fails. The late probe moved to wave
20,000 (20,013 Health) — both assertions' bounds are unchanged, not
relaxed.

### 3.1 — Final baseline (recorded)

`RUN_SEED` doc comment re-baselined to **clears 15 / falls at wave 16**
with the beat summary and the 17/18 → 14/15 → 12/13 → 15/16 history.
Replay gate: probe i7 (a second consecutive `--fast` run on the final
state, `/tmp/opencode/probe-i7.txt`) is byte-identical to i6 modulo cargo's
build-time line — the shard-balance line matched too (both runs start from
the restored savegame, 21 shards, and earn 3: balance 24).

D4 evidence — the final trace's chance exchanges (9, quoted from
`/tmp/opencode/probe-i6.txt`, replayed identically by i7):

- wave 6: Reaver dodged your strike
- wave 7: you were stunned
- wave 7: Husk crit (1 dmg on you)
- wave 8: Wisp crit (3 dmg on you)
- wave 8: you were stunned
- wave 8: Wisp crit (3 dmg on you)
- wave 12: Brute dodged your strike
- wave 13: Gargoyle dodged your strike
- wave 16: Revenant dodged your strike

The symmetric mechanics are live in play: crits and stuns land on the
player, dodges nullify both sides' strikes. (Player-side chance items
remain absent from the arc — the Rare-only re-confirmation of 2.4b — but
D4 asks for exchanges from *either* side.)

### Full constants ledger (every constant moved, from → to)

| constant | from | to | moved in | final? |
|---|---|---|---|---|
| `ENEMY_CHANCES.counter_chance` | 20 | 10 | 2.1 | kept |
| `ENEMY_CHANCES.crit_chance` | 40 | 20 | 2.1 | kept |
| `ENEMY_CHANCES.crit_damage` | 200 | 150 | 2.1 | kept |
| `ENEMY_CHANCES.dodge` | 40 | 20 | 2.1 | kept |
| `ENEMY_CHANCES.stun_chance` | 20 | 10 | 2.1 | kept |
| Wayfinder's Edge `CritChance` | 150 | 75 | 2.2 | kept |
| Sunforge Brand `CritDamage` | 300 | 150 | 2.2 | kept |
| Wispwind Cloak `Dodge` | 100 | 50 | 2.2 | kept |
| Thunder Maul `StunChance` | 100 | 50 | 2.2 | kept |
| Thornbed Buckler `CounterChance` | 100 | 50 | 2.2 | kept |
| Lunar Coin `Luck` | 100 | 100 | — | unchanged by design (D2 knob 2) |
| Wispwind Cloak Rarity | Rare | Uncommon → Rare | 2.3 → 2.4b | reverted |
| `WAVE_POTENCY_EVERY` | 7 | 3 → 7 | 2.4a → 2.4b | reverted |
| `WAVE_HEALTH_PER_WAVE` | 2 | 1 | 2.4c | kept |

Blurbs updated with the values: Wayfinder's Edge "+15% crit chance" →
"+7.5% crit chance"; Sunforge Brand "+30% crit damage" → "+15% crit
damage"; Wispwind Cloak "+10% dodge" → "+5% dodge"; Thunder Maul "+10%
stun chance" → "+5% stun chance"; Thornbed Buckler "+10% counter chance"
→ "+5% counter chance".

Tests touched (expectations updated to the final placement, never
weakened): `reward.rs::each_chance_item_folds_its_effect_end_to_end` (the
halved values); `reward.rs::the_chance_batch_is_reachable_at_the_milestone_tier_only`,
`reward.rs::the_pool_holds_the_full_catalog`,
`reward.rs::an_empty_unlock_set_leaves_the_base_pool_untouched` (assertions
back to the original Rare-only placement, comments carry the revert's
provenance); `wave.rs::scaling_grows_without_bound` (late probe 10,000 →
20,000, bounds unchanged). Net test-function count delta: zero (the
temporary Uncommon-placement test added in 2.3 was removed with the
revert).

## 1. Diagnosis pass (evidence)

- [x] 1.1 Capture the current 12/13 arc's per-wave evidence from the
  `--fast` probe: Health trajectory (enter/exit per wave), incoming and
  outgoing damage per wave, and chance-exchange counts per side. Record the
  evidence table in this change's verification note. Verify: the table is
  recorded and the fall wave matches the `RUN_SEED` doc (13).

## 2. Knob iterations (the loop)

- [x] 2.1 First pass — threat multiplier: move `ENEMY_CHANCES` per design
  D2 knob 1 (or the iteration's adjusted numbers); probe; record the
  constants from → to and the trajectory in the verification note. Verify:
  the probe runs to completion and the move is reported.
- [x] 2.2 First pass — chance-item values: per design D2 knob 2; probe;
  record. Verify: the probe runs to completion and the move is reported.
- [x] 2.3 First pass — reachability: move Wispwind Cloak to Uncommon per
  design D2 knob 3 (or the iteration's choice); probe; record. Verify: the
  probe runs to completion, the move is reported, and the arc's trace shows
  whether the picker now carries a chance item.
- [x] 2.4 Iterate the loop — any knob family in design D2's order, any
  number of iterations, probe after each — until D1's band holds with D4's
  evidence, or the knob order is exhausted and Craig is asked. Verify: the
  final trajectory meets the band; every constant moved across all
  iterations is reported from → to.

## 3. Arc re-baseline

- [x] 3.1 Record the final baseline in the `RUN_SEED` doc comment
  (`gameplay.rs`) and the verification note: cleared/fall waves, the beat
  summary, D4's evidence (the chance exchanges present in the final trace),
  and the full constants ledger. Verify: the doc matches the probe, and a
  second `--fast` run replays the arc identically.

## 4. Hard gates

- [x] 4.1 `cargo fmt --all -- --check`; `cargo clippy --all-targets -- -D
  warnings`; `cargo test --all --all-targets`; `openspec validate
  balance-tuning --strict`; the probe replays identically on consecutive
  runs; the text frontend's per-round flow is unchanged
  (`fight_interactive` spot-check).

### 4.1 — Hard gates (all green, 2026-12-15)

- `cargo fmt --all -- --check` — clean.
- `cargo clippy --all-targets -- -D warnings` (workspace: game +
  bevy_prototype) — clean.
- `cargo clippy -p bevy_prototype --all-targets -- -D warnings` — clean.
- `cargo test --all --all-targets` — 242 + 23 tests passed, 0 failed (the
  net test-function count is unchanged from before the change: the
  temporary Uncommon-placement test added in 2.3 was removed with the 2.4b
  revert).
- `openspec validate balance-tuning --strict` — valid (`skip_specs` noted).
- Probe replay — i7 byte-identical to i6 modulo cargo's build-time line
  (see 3.1).
- `fight_interactive` spot-check (non-fast run, EOF stdin) — the per-round
  flow is unchanged: the `-- round N --` state header and prompt lines
  precede each round, the round logs match the fast trace's, the arc is the
  same run (15 cleared / falls 16, reward list byte-identical to i6's), and
  the savegame was restored afterwards.

## Workflow follow-up

- Archive per the project convention after Craig approves the apply (the
  change declares `skip_specs: true` — no spec sync).
- The dead-player-revives-via-auto-drink hole remains open (`combat-rng`'s
  workflow follow-up).