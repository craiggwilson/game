# Tasks

Builds on `active-potion-use` (land that first — its autobattle flag is the
agency seam and its belt is what between-round drinking consumes). Sequenced
core-first; the prototype's stepped playback (2.3) is the heaviest piece and
the first thing to cut to a minimum if the change balloons — report rather
than cut silently.

## 1. Core: the seam and the designation (crates/game)

- [ ] 1.1 Enemies gain a stable identity: an `id` assigned from the entry's
  position at battle construction, surviving the fallen-partition so a
  designation never silently re-targets after a kill.
- [ ] 1.2 The battle carries a designated target (an enemy id, absent by
  default): a pure setter/clearer and a validity rule — the designation is
  absent once its enemy falls, and falls back to the frontmost-first auto rule.
- [ ] 1.3 Extract the round loop into a single-round resolver (one round, the
  same internal order, reporting ongoing/victory/defeat/stalemate);
  `resolve_battle` becomes a loop wrapper capped by `MAX_BATTLE_ROUNDS`
  exactly as today. Stepping equals full resolution.
- [ ] 1.4 The designation redirects the player's volley while its enemy stands
  (kill-carry onto the next frontmost survivor preserved); triggered item
  effects keep their own targeting.
- [ ] 1.5 The pause-and-queue slot *(design decision 4a)*: the battle carries
  at most one queued potion; a pure queue rule consumes it from the belt and
  refuses when the slot is occupied; the round loop applies the queued potion
  at the start of the character's turn — just before the strike phase — and
  the round log records the application so replays show it.

## 2. Frontends

- [ ] 2.1 The autobattle setting becomes flippable in both frontends (default
  on, as shipped): a sanctum/menu toggle in the text example, a manage-phase
  key in the prototype.
- [ ] 2.2 Text example: the agency loop when the setting is off — between
  rounds the player sees the battle state and may designate a target (number),
  drink a potion (number), or continue; with the setting on, interactive
  battles step round by round with a between-round prompt that queues a potion
  (number) or continues (Enter/EOF); `--fast` scripted mode keeps today's
  auto-resolve regardless, so the committed arc stays reproducible.
- [ ] 2.3 Prototype: stepped playback when the setting is off — one round
  resolved at a time with in-combat input between rounds (digits designate a
  target, `P` drinks), the designation shown in the banner; with the setting
  on, a pause key between rounds opens the belt menu where digits queue a
  potion (applied next turn); the resolved-trace playback stays the default
  shape.

## 3. Tests

- [ ] 3.1 Designation: redirects the volley; persists across rounds; falls back
  to frontmost when the designated enemy falls; determinism holds (same
  designation → same trace).
- [ ] 3.2 Stepping equivalence: a battle stepped round by round produces the
  same trace and result as `resolve_battle` from the same state.
- [ ] 3.3 Between-round drinking: healing caps at max; purifying cleanses the
  corrupted state; the potency buff applies for the rest of the battle and
  dies with it.
- [ ] 3.4 Pause-and-queue: a queued potion applies at the start of the
  character's next turn (the buff colors that turn's volley); queuing while
  occupied is refused; a queued heal lifting Health above the auto-drink
  threshold suppresses the policy's drink; determinism holds (same queue →
  same trace).
- [ ] 3.5 The existing core + example tests stay green — list any legitimate
  adjustments (the `Enemy` struct and the battle/run fields touch their
  constructors).

## 4. Docs

- [ ] 4.1 Update `openspec/brainstorming/` (game_design roadmap: the Phase 2
  agency slice shipped; retreating and auto-throwing remain deferred) to
  reflect the shipped layer.