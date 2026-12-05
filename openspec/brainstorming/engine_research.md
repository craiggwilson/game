# Engine Research: Rust Game Engines for Roguelite/Auto-Battler

## Contenders

### 1. Bevy
- **Philosophy**: Data-driven ECS (Entity Component System), code-only.
- **Version**: ~0.18 (2026)
- **Focus**: 2D & 3D, complex systems, RPGs, simulations.
- **Pros**: 
    - Pure Rust ECS is perfect for data-heavy games (inventory, synergies).
    - Massive community and ecosystem growth.
    - High performance (custom ECS).
    - No "editor overhead" - pure code.
- **Cons**: 
    - No visual editor (by design).
    - Frequent breaking changes in versions.
    - Steeper learning curve for ECS concepts.

### 2. Fyrox
- **Philosophy**: Full engine with visual editor, closer to Unity/Godot.
- **Version**: ~0.36.2 (2026)
- **Focus**: 3D, level design, visual development.
- **Pros**: 
    - Visual editor included.
    - More "cohesive" experience (less plugin-hopping than Bevy).
    - Good 2D/3D physics and rendering.
- **Cons**: 
    - Smaller ecosystem compared to Bevy.
    - Visual editor might be overkill for a 2D auto-battler.
    - Less "Rusty" feel (more traditional engine architecture).

### 3. Macroquad
- **Philosophy**: Minimal friction, Raylib-inspired.
- **Version**: ~0.4.14 (2026)
- **Focus**: 2D, quick prototyping, game jams.
- **Pros**: 
    - Extremely easy to get started.
    - Immediate mode GUI (fast UI prototyping).
- **Cons**: 
    - No built-in ECS (manual state management).
    - Less suitable for complex, data-driven systems.

## Recommendation

**Bevy** is the strongest candidate for this project.

**Rationale:**
1.  **Data-Driven Nature**: An auto-battler with "wildly diverse items" and "complex synergies" is a perfect fit for ECS. Bevy's ECS is its core strength.
2.  **Complexity Handling**: The inventory system (weight limits, set bonuses, equippable slots) requires robust data modeling, which Bevy handles natively.
3.  **Code-First Approach**: Aligns with the "Ponytail" philosophy - we want the smallest working solution, and a visual editor adds a layer of abstraction we don't need yet.
4.  **Rust Integration**: Pure Rust API makes it easier to leverage the entire Rust ecosystem (crates.io) for things like pathfinding, random number generation, and state machines.

## Next Steps

1.  **Prototype**: Create a minimal Bevy project to test ECS performance and rendering of simple 2D sprites.
2.  **Validation**: Ensure the chosen engine supports the required Nix/Rust linting standards.
