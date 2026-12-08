## Context

Equip eligibility is one pure fold today: `can_equip(items, candidate,
base_stability)` sums the candidate's archetype weight against
`balance::weight_capacity`. The roadmap's "inventory system (slots, weight
limits)" shipped weight only. Craig defined the slot model on 2026-12-07 and
revised it the same day: **helmet, body, boots, hand (interchangeable —
"left or right doesn't matter"), ring ×2, necklace** — eight equipped
positions across six slot types — plus a backpack for carried items that
ships as its own change. An earlier grounding of this change proposed
per-archetype limits (3/3/1); Craig's list supersedes it.

Archetype and slot are orthogonal axes: the archetype (physical/magic/
artifact) is the item's stat identity, the slot is where it is worn. That
orthogonality is exactly what the future item catalog needs — a template is
slot × archetype × affixes — so slots land as a field on `Item`, not as a
replacement for archetypes.

The roster: Iron Sword (physical, potency), Arcane Focus (magic, solar
strike), Venom Vial (magic, poison), Wardstone (physical, resistance),
Lodestone (physical, +10 stability), Era 6 Elixir (magic, purify), Chaos Orb
(artifact, big potency). Weight capacity is 16 (base stability 60); physical
weighs 3, magic 1, artifact 2.

## Decisions

Judgment calls made while working unsupervised, with how to reverse each.

1. **Body-part slots replace per-archetype caps; hand items are
   interchangeable.** `Slot { Helmet, Body, Boots, Hand, Ring, Necklace }` —
   six slot types, eight positions. Capacities from balance constants: Hand
   2, Ring 2, every other slot 1. Craig's same-day revision: **"Hand items
   should be interchangeable... Left or right, doesn't matter. Items are just
   hand items. Everything else is specific."** So right/left hands merge into
   one `Hand` type holding two — the same pattern as rings, and no
   left/right bookkeeping anywhere. Why: Craig's explicit design; archetypes
   remain the stat axis, so nothing is lost. Reversal: split Hand back into
   left/right if a future mechanic ever cares which hand holds an item
   (nothing today does).
2. **Provisional roster mappings.** The seven POC items get slots so the
   model is exercisable today:

   | Item | Slot | Why |
   |---|---|---|
   | Iron Sword | Hand (two-handed) | the classic big sword — occupies both hand positions, so picking it trades the second hand slot (and with it Balanced Alignment) for its +15% potency |
   | Chaos Orb | Hand | an orb weapon — one hand; competes with the sword's hand positions, which is the point of slots |
   | Arcane Focus | Hand | a hand focus |
   | Venom Vial | Hand | a held vial |
   | Wardstone | Necklace | a ward amulet |
   | Lodestone | Body | a lodestone-coreed harness |
   | Era 6 Elixir | Ring | the "ring of purification" trope; Ring's capacity 2 keeps the corruption arc's save item equippable |

   Helmet and Boots stay empty until the catalog fills them. Why provisional:
   the real catalog assigns slot semantics per template; these are
   placeholders that keep the POC honest. Noted gap: vials and elixirs may
   want a belt slot someday — Craig's list has none. Reversal: one-line
   content edits.
3. **Slot state derives from the equipped items — no new component.** Why:
   nothing unequips today (corruption degrades condition, never removes
   gear), so a count over `&[Item]` cannot drift. The backpack change may
   break this (spare equipment in the pack is not equipped) — it will carry
   its own decision. Reversal: persist occupancy once items can leave the
   loadout.
4. **One `equip_rejection` fold returns the reason; `can_equip` wraps it.**
   `SlotFull(Slot)` carries which slot so frontends can say "ring slots full
   (2/2)"; `Overweight` keeps the weight message. Why: two frontends need
   the reason and must not duplicate the check. Reversal: drop the payload
   if the messages prove unnecessary.
5. **The tuned arc is allowed to shift; no seed retuning.** Slots bind
   differently than weight (nine slots, ring competition for the Elixir), so
   the seed-0x55 corruption arc's beats will move. The arc is a prototype
   demo, not a spec requirement; retuning is its own documented pass. The
   new trajectory is reported for Craig to judge.
6. **The backpack is a separate change.** Why: it is a distinct system —
   carry capacity, spare equipment, potions, passive carry-auras, expandable
   backpack items — and Craig's ordering was slots first, then momentum.
   Splitting keeps this change shippable and verifiable on its own.
   Reversal: fold it in if Craig wants both at once.
7. **Two-handed items consume both hand positions.** Craig asked for
   two-handed support the same day — "just another choice for a user to
   make": `Item` gains `two_handed: bool`; a two-handed hand item occupies
   both hand slots, so it is equippable only while both hand positions are
   free, and no other hand item fits while it is equipped. Hand occupancy
   counts positions — a two-handed item counts 2 toward hand capacity. Why
   this shape: nothing unequips today, so a two-handed item cannot displace
   a filled hand slot — "both free or nothing" is the honest minimum, and it
   makes the hand choice real: one big two-handed item, or two one-handed
   items. Roster: the Iron Sword is two-handed (provisional, like the rest
   of decision 2's table). Reversal: displacement semantics (stash the
   displaced item) arrive naturally with the backpack change.

## Risks

- **Runs may end sooner or later.** Nine slots vs capacity 16 changes which
  constraint binds when; the wave-13 defeat may move. The report says how
  far.
- **The Elixir's save moment now depends on a free ring.** Ring capacity 2
   makes this likely early (nothing else claims rings yet), but a run that
   fills both rings before wave 6 loses the purification arc. The trajectory
   report will show whether it happened.
- **Helmet and boots are dead slots today.** Intended until the catalog
   fills them; the auto-pick must not waste picks on them.