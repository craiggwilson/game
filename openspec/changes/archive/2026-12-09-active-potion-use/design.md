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

## Balance pass — chosen values and judgment calls *(vetoable)*

Recorded at implementation time; every number below is a one-constant edit in
`crates/game/src/balance.rs` (or a one-line frontend edit) unless noted.

### Balance constants

| Constant | Chosen | Rationale |
| --- | --- | --- |
| `POTION_BELT_CAPACITY` | 3 | Decision 2's starting cap. The kit fills 2 of 3, so reward-lane and shop potions ride from wave one with one open position. |
| `HEALING_POTION_RESTORE` | 20 | A third of the frontends' 60-Health run budget: the headline recovery under attrition, meaningful between waves without erasing attrition. |
| `POTENCY_POTION_PERMILLES` | +200‰ | Above the largest single item effect and in the set-bonus range — a consumable spike worth a belt position. No round decay (Decision 3). |
| `AUTO_DRINK_HEALTH_PERMILLES` | 300‰ | "Death is almost upon us" approximated by a threshold (Decision 5): at a 60 budget, the drink fires below 18 Health. |
| Potion shard cost | 1 each | The cheapest lane in the shop; the repeatable spend should never gate on the unlock economy's pricing. |

### Judgment calls

- **Starting kit contents**: one healing + one purifying potion. The healing
  potion is what makes the auto-drink policy reachable from wave one; the
  purifying potion answers the committed arc's corruption beat (wave 5).
- **Potion offers ride Common weight** in the offer pool (all three potions),
  widening the draw without touching the item tiers' composition. The pool
  grows 40→43 ordinary / 42→45 milestone; the determinism guarantee is
  unchanged (same seed, wave, unlocks → same offers). Side effect accepted:
  the widened pool shifts the seeded draw stream, so the text example's
  committed arc now clears 17 waves instead of 11 — the probe target, not a
  wave-constant re-tune.
- **Belt-full routing**: a potion offer picked with a full belt is left behind,
  mirroring the pack rule (the auto-picker's first pass skips potions when the
  belt is full; the first-offer fallback still shows the refusal).
- **Between-wave use refusals don't spend the potion**: purifying on a
  non-corrupted state and a second potency potion while one is readied are
  refused with the potion staying on the belt — a mis-click costs nothing.
- **Readied potency buff lives on the run** (`Run.potency_buff`): drinking
  between waves sets it, the next battle's combatant carries it into the same
  additive per-mille path the item bonuses use, and `carry_back` zeroes it —
  the buff dies with the battle, matching Decision 3's "rest of the current
  battle" and the spec's "next battle's attack power" for between-wave use.
- **Auto-drink events land on `RoundLog`** (`auto_drinks`) so the trace, the
  text replay, and the prototype's Health bar all show the drink; the prototype
  reveals them at the round's start to keep the bar in step with the snapshot.
- **Shop carry semantics**: `SaveSlot.carried_potions` holds purchased potions
  between runs; a new run's belt takes them from the front while it has room
  (the kit leaves exactly one position), and the rest stays in the carry.
  Purchases are repeatable (no owns-check, unlike the unlock lanes).
- **Autobattle flag defaults to on** on both frontends' run state; combat stays
  fully auto either way (Decision 6).
- **Save-file drift safety**: `carried_potions` is `#[serde(default)]` and
  unknown potion names are dropped on load, so a pre-potion save file loads
  without losing shards or unlocks.
