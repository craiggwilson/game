## Context

The inventory story is half-built: weight capacity and nine body-part slots
(hands and rings pair at two, everything else is specific, two-handed items
take both hand positions) ship as of `equippable-slots`, but nothing unequips,
so a pick that fails the equip check is simply lost, and there is no way to
exist outside a slot. Craig's backpack vision fills both gaps: a carry space
with "some number of things", spare equipment, and slotless items —
"magical items that imbue some benefit just by having them in the pack."

The existing shape to extend: `Equipment { items: Vec<Item> }` on the
character entity, pure folds over `&[Item]` in `itemization`/`items`/`rules`,
and `Run { items: Vec<Item>, ... }` in both frontends. Effects fold through
`EffectKind` aggregation points (potency, granted attacks, resistance,
poison, shield, purify, stability effects); the corruption/uniqueness path
reads equipped items' stability and purify effects.

## Decisions

Judgment calls made while working unsupervised, with how to reverse each.

1. **The pack carries by count, not weight.** `BACKPACK_CAPACITY` = 4 to
   start; each carried item is one position. Why: Craig said "carry some
   number of things" — count is the literal dial, and weight is already the
   equipment constraint; two dials on one space would muddy both. Reversal:
   a weight-based pack is a capacity-accessor edit.
2. **Carried items are slotless items: `Item.slot` becomes `Option<Slot>`.**
   Why: one item type keeps every existing fold working on the equipment
   slice; a parallel `CarriedItem` type would duplicate the effect machinery
   for one field's difference. Reversal: split the types if carried semantics
   diverge hard (e.g. stackables).
3. **Carry aura = explicit effects, no loadout identity.** A carried item
   folds its `ItemEffect`s into the same aggregation points as equipped
   items' effects (so a stability charm shifts the corruption comparison),
   but contributes no archetype stability profile, no pressure, no weight,
   and no affinity membership. Why: "benefit just by having them in the
   pack" is the item's effects; loadout identity is what *equipping* is for,
   and affinity/set language already says "equipped set". Consequence to
   know: aura effects are full strength — a carried +10 is the same +10 as
   equipped; the capacity of 4 is the limiter. Reversal: aura scaling is a
   fold edit.
4. **Pack items do not degrade this pass.** Corruption degradation folds
   through the equipment component; pack items keep full condition — safe
   storage. Why: the minimal honest slice, and "the pack protects what it
   carries" is a defensible fiction. Reversal: run the degradation pass over
   the pack too if parked value becomes an exploit.
5. **Routing: equipment → pack → left behind.** A pick failing the equip
   check is packed when there's room; slotless items always route to the
   pack; only a full pack AND a failed equip check leaves an item behind.
   Auto-pick prefers equipment-fit, then pack-fit. Why: the pack exists
   precisely so picks stop being lost; this is where Craig's "extra
   helmets" story starts (they arrive by pick until swapping lands).
   Reversal: left-behind-first if pack overflow becomes a problem.
6. **Deep Sea Charm: the roster's first carry item** — Uncommon, slotless,
   magic archetype, `EffectKind::Stability(6)` aura. Why: the offer pool
   needs a carry item or the pack never appears in the arc; a stability aura
   exercises the fold and touches the corruption line; Deep Sea is existing
   lore (a Deep Sea Connection set candidate). Reversal: name/magnitude are
   one-line content edits.
7. **`EquipRejection::NoSlot` keeps the fold total.** A slotless candidate
   passed to `equip_rejection` is rejected as not-equipable rather than
   falling through the slot logic. Why: `equip_rejection` sold itself as the
   single source of truth; a partial function would reopen the hole the
   slots change closed. Reversal: drop the variant if routing checks
   `slot.is_some()` upstream and the variant proves dead.

## Risks

- **The arc shifts again.** The charm changes offer-pool composition, so the
  seed-0x55 trajectory moves (it already moved once with slots: 12 → 6
  waves). Report, do not retune.
- **Auras could outshine equipping** for effect-only items (no weight, no
  slot). Capacity 4 and the missing loadout identity are the limiters; if
  stability-charm stacking trivializes corruption, aura scaling is the dial.
- **Degenerate data is unvalidated**: a slotless item marked `two_handed`
  folds as one carried item (two_handed is ignored without a Hand slot); no
  validation this pass.