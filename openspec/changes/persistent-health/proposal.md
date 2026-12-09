## Why

Today every fight rebuilds the body fresh: Health, shields, and potency are
recreated at start values for each battle, and only essence, the uniqueness
state, items, and perks carry over (`player_combatant` / `carry_back` in both
frontends). A run is therefore a series of *independent* fights — the player
never feels the cumulative cost of a wave.

Craig (2026-12-08), deciding the shape of active potion use: **"Make Health
persist across waves."** Persistent Health is the enabling mechanism that makes
between-wave recovery (and healing potions) meaningful — without it a
between-wave heal is a no-op because the body is already at full. It turns the
run into the attrition war the roguelite framing wants: every wave is spent
Health, and recovery becomes a resource the player manages.

This is a deliberate balance-model change. It re-tunes the arc the
`balance-pass` change committed (which assumed a fresh body per fight) and
replaces that committed arc.

## What Changes

- **Health persists between waves**: a fight's ending Health carries into the
  next fight. A run is now attrition — damage taken is not erased between
  waves.
- **Shields reset per battle**: shields stay a per-fight buffer (they are
  rebuilt at each battle's start), so attrition lives in Health while shields
  remain a tactical, per-wave resource. Healing-potion shield rebuilds remain
  an in-combat effect.
- **The sanctum fully heals**: a new run begins at full Health (the existing
  `begin_run` behavior), preserving the roguelite "death resets the character"
  loop. Between-wave recovery comes from potions and the re-tuned balance, not
  from a silent reset.
- **Balance re-tune + a new committed arc**: because damage now accumulates,
  the wave constants and the demo arc are re-probed and re-committed so a
  well-played run still reaches a target depth. The old fresh-body arc is
  retired.
- **Spec delta**: a new `run-attrition` capability describing Health carrying
  between waves, the per-battle shield reset, and the sanctum full heal.

## Out of Scope

- **Potions and any recovery item** — `active-potion-use` builds the recovery
  machinery on top of this model. This change ships the attrition foundation
  (and the re-tune that keeps it winnable) without potions.
- **Human agency / steppable combat** — the combat core stays a deterministic
  round loop; this change only changes what carries between fights.
- **Persistent shields or persistent potency** — Health alone persists; shields
  and potency stay per-battle.
- **Between-wave regeneration** — no silent Health regen between waves; recovery
  is an explicit resource (potions, balance), not a hidden tick.
