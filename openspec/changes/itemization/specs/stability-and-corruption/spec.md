# Spec Delta — stability-and-corruption

## MODIFIED Requirements

### Requirement: Stability resists corruption
The system SHALL track an effective stability per character, computed as the
character's base stability plus the net stability modifier of its equipped
loadout, and SHALL compare that effective stability against the character's
energy signature to determine corruption risk. The comparison SHALL treat the
equipped loadout's energy pressure as an addition to the character's
instability, so pressure counts against stability the same way excess energy
does.

#### Scenario: Stability covers energy
- **WHEN** a character's effective stability is at or above its energy signature
  and its equipped loadout adds no energy pressure
- **THEN** the character is not at corruption risk regardless of energy level

#### Scenario: Energy outruns stability
- **WHEN** a character's energy signature exceeds its effective stability by
  more than the corruption margin, after the loadout's energy pressure is added
  to the character's instability
- **THEN** the character enters the corrupted state

#### Scenario: Equipment shifts the stability floor
- **WHEN** a character equips items whose net stability modifier changes its
  effective stability
- **THEN** the corruption comparison uses the new effective stability, so
  stability-raising gear reduces corruption risk and stability-lowering gear
  increases it

#### Scenario: Pressure adds to instability
- **WHEN** a character equips items contributing energy pressure
- **THEN** that pressure raises the character's instability for the corruption
  comparison, even when the character's base stability is unchanged