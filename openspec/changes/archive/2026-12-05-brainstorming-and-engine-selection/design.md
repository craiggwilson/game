# Design

## Context

The project is in its earliest inception phase. The high-level gameplay loop and itemization concepts are outlined in `openspec/brainstorming/game_design.md`. We are building from scratch in Rust.

## Goals / Non-Goals

**Goals:**

- Evaluate and select a suitable Rust game engine.
- Establish a robust, idiomatic development environment (Nix, Rust lints).
- Define a clear, phased roadmap for incremental implementation.

**Non-Goals:**

- Developing the game's story or narrative.
- Writing core gameplay or combat logic.
- Implementing the full item/inventory system.

## Decisions

### Engine Selection

We must select a Rust-based engine (e.g., Bevy, Fyrox, or a custom ECS-based solution) before starting any implementation. This choice is foundational and will dictate the architecture, data model, and developer experience.

### Architecture Pattern

A decision must be made regarding the level of ECS (Entity Component System) integration. An auto-battler/roguelike naturally favors ECS for its data-driven nature and scalability of complex item synergies.

## Risks / Trade-offs

- [Risk] Engine choice is difficult to reverse once core systems are built → [Mitigation] Start with a small, well-documented prototype to validate the chosen engine's suitability for the intended genre.
- [Risk] Over-engineering the engine/architecture too early → [Mitigation] Follow the "Ponytail" philosophy: use the smallest possible solution that fulfills the core requirements.

## Open Questions

- Which specific Rust engine best fits the auto-battler/roguelite genre and the desired developer experience?
- How much of the engine's built-in features should we leverage versus writing custom implementations for core game systems?
