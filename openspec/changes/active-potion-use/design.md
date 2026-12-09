# active-potion-use — Design

Decisions recorded for Craig's veto. Builds on `persistent-health` (between-wave
healing is a no-op until Health carries across waves). Numbers marked
*(balance)* are probe targets, not fixed here.

## Decision 1 — A potion is its own typed consumable, not an `Item`

A potion is a `PotionId`-keyed definition (like `RelicId`/`PerkId`) with an
effect and a use count — **not** an `Item`. Equipment is slot/set/archetype/
condition-centric; shoehorning charges and a "consumable" marker into `Item`
would complicate the equip model and the aura fold for no gain. Potions get a
new `RewardKind::Potion` referencing a `PotionId`, so the seeded offer
machinery is reused without touching `Item`.

*Alternative considered:* potions as slotless `Item`s in the backpack. Rejected —
it forces an aura-fold exclusion, charges-on-`Item`, and pack-routing surgery.
*(Vetoable.)*

## Decision 2 — A dedicated potion belt, separate from the backpack

Potions ride a **potion belt**: a small, balance-capped carry space (start cap
3, *(balance)*) holding carried potions. It is separate from the backpack so
consumables never compete with gear for pack positions and never enter the
passive aura fold. `game_design.md`'s "carried in the pack" phrasing is honored
in spirit (carried, not worn in a body slot).

*Alternative considered:* potions in the backpack (shared cap 4). Rejected —
contests pack positions with aura items and muddies the pack's "passive aura"
identity. *(Vetoable.)*

## Decision 3 — Three starting effects: healing, purifying, potency buff

- **Healing**: restores a balance-defined amount of Health, capped at max. The
  headline effect (auto-drink target; between-wave recovery under persistent
  Health).
- **Purifying**: cleanses the corrupted state, reusing the existing
  `rules::purify` transition (Corrupted → Blank). Meaningful between waves
  (corruption persists) and in battle.
- **Potency buff**: a temporary attack-power boost. Modeled as a potency bonus
  for the **rest of the current battle** (no round-decay timer — the simplest
  meaningful shape; a timed/decaying buff is a vetoable upgrade).

*Why three:* the user endorsed "heal/purify/buff." Healing and purifying reuse
existing machinery (Health restore is trivial; purification already exists). The
buff is the heaviest — kept to a no-decay rest-of-battle bonus so it doesn't
pull in a new timed-status system. *(Vetoable, especially the buff shape.)*

## Decision 4 — All three sources: starting kit, reward lane, sanctum shop

- **Starting kit**: each run begins with a small fixed potion supply (like a
  starting perk) — the simplest source, guarantees potions are in play from
  wave one.
- **Reward lane**: potions join the seeded 1-of-3 offers as `RewardKind::Potion`;
  the determinism guarantee (seed + wave + unlocks) is unchanged — potions just
  widen the pool.
- **Sanctum shop**: Artifact Shards buy potions between runs, extending the
  `meta-progression` spend. Craig asked for all three; the shop is the heaviest
  (a spend UI + catalog), so it is sequenced last and is the natural candidate
  to defer if the change balloons.

*(Vetoable — trimming to kit + reward lane would cut the shop machinery.)*

## Decision 5 — Auto-drink: heal when Health drops below a threshold

During battle, before the enemy phase, if the player's Health is below a
balance-defined threshold *(balance)* and a healing potion is carried, the
autobattler consumes one (restoring Health). "Death is almost upon us" is
approximated by the threshold rather than predicting the killing blow.

*Why a threshold:* simplest deterministic rule; a predictive "would the next hit
kill us" rule needs incoming-damage forecasting and is a vetoable upgrade. The
policy is gated by the autobattle setting (Decision 6). *(Vetoable.)*

## Decision 6 — Autobattling is a config setting gating the policy

A config flag (per run / frontend) enables or disables the auto-drink policy
(and will gate the future human-agency layer). Combat stays fully auto in this
change; the setting is the seam Phase 2 (human in-battle agency) hangs from. No
steppable-combat refactor here.

## Decision 7 — Between-wave use lives in the manage phase

The manage phase (already present for equip/pack swapping) gains a potion-use
step: heal (meaningful under persistent Health) and purify. This is the human's
out-of-combat agency; it needs no combat-core change.

## Sequencing note

`persistent-health` lands first (it makes between-wave healing meaningful).
Within this change, the shop (Decision 4) is last and is the first thing to cut
if scope grows. Human in-battle agency, target selection, retreating, and
auto-throwing offensive consumables are explicitly deferred.
