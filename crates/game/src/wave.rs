//! Deterministic wave generation: encounters derived from the wave index alone.
//!
//! [`generate_wave`] is a pure function of the wave index and the wave
//! constants in [`crate::balance`] — no RNG, no run state — so every frontend
//! gets the same formation for the same index and the difficulty curve is
//! testable. Enemy stats and the formation size grow with the index without
//! bound, while a player's loadout plateaus at the weight capacity, so a run
//! always ends in defeat and the wave reached is the score.

use crate::balance;
use crate::battle::EnemyEntry;
use crate::combat::Reward;

/// The fixed pool of enemy display names, drawn deterministically by wave
/// index and formation slot so encounters are legible and reproducible.
const ENEMY_NAMES: [&str; 8] = [
    "Husk", "Wisp", "Snake", "Brute", "Gargoyle", "Reaver", "Warden", "Revenant",
];

/// Fallback name used only if the pool lookup cannot resolve, which an
/// empty pool would make possible but never does.
const FALLBACK_NAME: &str = "Foe";

/// One generated wave's encounter formation.
#[derive(Debug, Clone)]
pub struct Wave {
    /// Enemies in the formation, frontmost first.
    pub enemies: Vec<EnemyEntry>,
}

/// Builds the encounter formation for wave `index` (1-based).
///
/// Every derived value — enemy count, names, Health, shields, potency, and
/// essence — comes from the index and the [`crate::balance`] wave constants
/// alone, so the same index always produces the same formation. Indices
/// below 1 are clamped to the first wave.
#[must_use]
pub fn generate_wave(index: i32) -> Wave {
    let index = index.max(1);
    let count = group_size(index);
    let mut enemies = Vec::new();
    for slot in 0..count {
        enemies.push(enemy(index, slot));
    }
    Wave { enemies }
}

/// The number of enemies the formation holds at wave `index`.
fn group_size(index: i32) -> i32 {
    let grown = balance::WAVE_BASE_GROUP + (index - 1) / balance::WAVE_GROUP_STEP;
    grown.min(balance::WAVE_MAX_GROUP)
}

/// Builds one enemy of wave `index` at formation `slot`.
fn enemy(index: i32, slot: i32) -> EnemyEntry {
    let mut entry = EnemyEntry::new(
        enemy_name(index, slot),
        balance::WAVE_BASE_HEALTH + balance::WAVE_HEALTH_PER_WAVE * (index - 1),
        balance::WAVE_BASE_POTENCY + (index - 1) / balance::WAVE_POTENCY_EVERY,
    );
    let shield = balance::WAVE_BASE_SHIELD + (index - 1) / balance::WAVE_SHIELD_EVERY;
    entry.magical_shield = shield;
    entry.physical_shield = shield;
    entry.essence = Reward {
        solar: balance::WAVE_BASE_SOLAR + (index - 1) / balance::WAVE_SOLAR_EVERY,
        lunar: balance::WAVE_BASE_LUNAR + (index - 1) / balance::WAVE_LUNAR_EVERY,
    };
    entry
}

/// The display name drawn from the fixed pool for wave `index` at formation
/// `slot`: the offset walks the pool as waves advance, so consecutive waves
/// open with different names while the same index always repeats.
fn enemy_name(index: i32, slot: i32) -> &'static str {
    let offset = usize::try_from(index - 1 + slot).map_or(0, |offset| offset % ENEMY_NAMES.len());
    ENEMY_NAMES.get(offset).copied().unwrap_or(FALLBACK_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The formation's aggregate Health, the strength half compared across
    /// successive waves.
    fn total_health(wave: &Wave) -> i32 {
        wave.enemies.iter().map(|foe| foe.health).sum()
    }

    /// The formation's aggregate attack potency, the threat half compared
    /// across successive waves.
    fn total_potency(wave: &Wave) -> i32 {
        wave.enemies
            .iter()
            .map(|foe| foe.attacks.first().map_or(0, |attack| attack.potency))
            .sum()
    }

    #[test]
    /// The same wave index always produces an identical formation: same
    /// names in the same order, same stats, same essence.
    fn the_same_index_generates_the_same_wave() {
        // Arrange
        let first = generate_wave(4);
        let second = generate_wave(4);

        // Act
        let names: Vec<&str> = second.enemies.iter().map(|foe| foe.name).collect();
        let again: Vec<&str> = first.enemies.iter().map(|foe| foe.name).collect();

        // Assert
        assert_eq!(names, again);
        assert_eq!(total_health(&second), total_health(&first));
        assert_eq!(total_potency(&second), total_potency(&first));
        for (foe, twin) in second.enemies.iter().zip(&first.enemies) {
            assert_eq!(foe.magical_shield, twin.magical_shield);
            assert_eq!(foe.physical_shield, twin.physical_shield);
            assert_eq!(foe.essence, twin.essence);
        }
    }

    #[test]
    /// Generated identities come from the fixed name pool, deterministically
    /// per index, and the first wave opens with the pool's first name.
    fn identities_come_from_the_fixed_pool() {
        // Arrange / Act
        let names: Vec<String> = generate_wave(1)
            .enemies
            .iter()
            .map(|foe| foe.name.to_owned())
            .collect();
        let all_names: Vec<String> = (1..50)
            .flat_map(|index| generate_wave(index).enemies)
            .map(|foe| foe.name.to_owned())
            .collect();

        // Assert
        assert_eq!(
            names.first().map(String::as_str),
            ENEMY_NAMES.first().copied()
        );
        assert!(
            all_names
                .iter()
                .all(|name| ENEMY_NAMES.contains(&name.as_str()))
        );
    }

    #[test]
    /// A later wave is never weaker in aggregate: formation size, Health,
    /// and potency all hold or grow with the index.
    fn aggregate_strength_never_decreases() {
        // Arrange
        let mut previous = generate_wave(1);

        // Act / Assert
        for index in 2..500 {
            let wave = generate_wave(index);
            assert!(total_health(&wave) >= total_health(&previous));
            assert!(total_potency(&wave) >= total_potency(&previous));
            assert!(wave.enemies.len() >= previous.enemies.len());
            previous = wave;
        }
    }

    #[test]
    /// Scaling has no cap: enemy stats keep climbing far past anything a
    /// finite loadout could sustain, so a run must eventually end.
    fn scaling_grows_without_bound() {
        // Arrange / Act
        let early = generate_wave(10);
        // The late probe sits deep enough that the flatter Health slope
        // (`balance-tuning`, design D2 knob 4) still clears the same bounds
        // at wave 20,000 that wave 10,000 cleared at the steeper one — the
        // assertions below are unchanged, not relaxed.
        let late = generate_wave(20_000);

        // Assert
        assert!(total_health(&late) > total_health(&early) * 100);
        assert!(total_potency(&late) > total_potency(&early) * 100);
        let foe = late.enemies.first().expect("a formation always has foes");
        assert!(foe.health > balance::WAVE_BASE_HEALTH * 1_000);
    }
}
