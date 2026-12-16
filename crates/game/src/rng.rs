//! The core's single source of randomness: the seeded splitmix64 PRNG.
//!
//! Every random outcome in the core derives from this module — the streams
//! are built per domain (reward offers, battles) from a run seed mixed with
//! the wave index, so a run stays reproducible from its seed without a
//! dependency. Wave generation ([`crate::wave`]) stays RNG-free by design.
//!
//! Not cryptographic and not for simulation fidelity: the PRNG exists so
//! offer generation and combat chances stay pure, reproducible functions of
//! their seeds. A future swap to a seeded `rand` crate absorbs into the same
//! pure-function shape.

/// The splitmix64 golden-ratio constant: advances the PRNG state and seeds
/// the per-wave stream.
pub(crate) const SPLITMIX_GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

/// A tiny deterministic PRNG (a splitmix64 stream).
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    /// Creates a stream from `seed`. A zero seed is kicked off with the
    /// golden-ratio constant so the stream never stalls at zero.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self(if seed == 0 { SPLITMIX_GOLDEN } else { seed })
    }

    /// The next value in the stream.
    pub const fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(SPLITMIX_GOLDEN);
        mix64(self.0)
    }

    /// A value in `0..bound`, or zero for a zero bound.
    ///
    /// The modulo bias is negligible at offer-pool sizes. The modulo
    /// happens in `u64` and the remainder casts back, so the draw stays
    /// uniform on 32-bit platforms too: a full `u64` does not fit a
    /// `usize` there, and a naive narrowing would collapse large draws
    /// onto zero. The cast is lossless because the remainder is below
    /// `bound`, which fits a `usize`.
    pub fn below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        let bound_u64: u64 = bound.try_into().unwrap_or(u64::MAX);
        let remainder = self.next_u64() % bound_u64;
        // The remainder is below `bound`, which fits a `usize` on every
        // target, so the conversion cannot miss.
        usize::try_from(remainder).unwrap_or(0)
    }

    /// Rolls against a per-mille chance: true when the draw lands under it.
    ///
    /// The draw is consumed whatever the chance — a zero chance never fires
    /// but still advances the stream, so every slot that rolls rolls even
    /// at zero chance (design D4, `combat-rng`): "the same battle rolls
    /// the same stream" holds regardless of loadout.
    pub fn roll(&mut self, permille: i32) -> bool {
        let draw = self.below(1000);
        usize::try_from(permille).unwrap_or_default() > draw
    }
}

/// The deterministic per-battle seed: the run seed mixed with the wave
/// index.
///
/// The same shape as the offer seed, so a run always replays the same
/// fights and different waves draw from unrelated parts of the stream.
#[must_use]
pub const fn battle_seed(run_seed: u64, wave_index: i32) -> u64 {
    // The offer seed's mix, clamped the same way: `Ord::max` and `TryFrom`
    // are not yet const, and the wave index is positive in play, so the
    // guard is an explicit comparison. The cast is lossless: a guarded
    // positive i32 always fits a u64.
    let wave = if wave_index > 0 {
        wave_index.unsigned_abs() as u64
    } else {
        1
    };
    mix64(run_seed ^ wave.wrapping_mul(SPLITMIX_GOLDEN))
}

/// The splitmix64 finalizer: avalanches every input bit into every output
/// bit, so nearby seeds draw from unrelated parts of the stream.
pub(crate) const fn mix64(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prng_stream_is_deterministic_and_in_range() {
        let mut first = Rng::new(42);
        let mut second = Rng::new(42);
        assert_eq!(first.next_u64(), second.next_u64());
        assert_eq!(first.next_u64(), second.next_u64());
        // Different seeds draw from unrelated streams.
        assert_ne!(Rng::new(1).next_u64(), Rng::new(2).next_u64());
        // A zero seed kicks off rather than stalling.
        let mut zeroed = Rng::new(0);
        assert_ne!(zeroed.next_u64(), zeroed.next_u64());
        // Draws stay inside the bound, including the zero edge.
        let mut rng = Rng::new(7);
        for bound in 1..=8 {
            assert!(rng.below(bound) < bound);
        }
        assert_eq!(rng.below(0), 0);
    }

    #[test]
    fn a_roll_fires_under_its_chance_and_never_over() {
        // A zero and a negative chance never fire...
        let mut rng = Rng::new(0x55);
        for _ in 0..64 {
            assert!(!rng.roll(0));
            assert!(!rng.roll(-100));
        }
        // ...and a full or greater chance always does.
        let mut rng = Rng::new(0x55);
        for _ in 0..64 {
            assert!(rng.roll(1000));
            assert!(rng.roll(1500));
        }
    }

    #[test]
    fn a_roll_consumes_the_stream_even_at_zero_chance() {
        // Uniform consumption: a zero-chance roll leaves the stream exactly
        // where a fired roll would have.
        let mut rolled = Rng::new(0x55);
        let mut skipped = Rng::new(0x55);
        for _ in 0..8 {
            assert!(!rolled.roll(0));
            let _ = skipped.next_u64();
        }
        assert_eq!(rolled.next_u64(), skipped.next_u64());
    }

    #[test]
    fn the_battle_seed_mirrors_the_offer_mix() {
        // The same shape as the offer seed: a pure function of the run seed
        // and the wave index, unrelated across waves.
        assert_eq!(battle_seed(0x55, 1), battle_seed(0x55, 1));
        assert_ne!(battle_seed(0x55, 1), battle_seed(0x55, 2));
        assert_ne!(battle_seed(0x55, 1), battle_seed(0x56, 1));
        // A wave index below one clamps like the offer seed does.
        assert_eq!(battle_seed(0x55, 0), battle_seed(0x55, 1));
    }
}
