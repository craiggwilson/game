//! The wasm bridge: this repo's real Rust rules behind the HTML
//! prototype's engine contract.
//!
//! [`create_game`] returns a [`Game`] whose methods mirror
//! `window.GAME.engine.createGame`'s API one for one (see
//! `prototype-html/CONTRACT.md`): every action returns the JSON
//! `{ok, message}` (or the contract's step shapes), and [`Game::get_state`]
//! returns the contract snapshot as a JSON string. The JS side
//! (`prototype-html/src/engine-wasm.js`) parses these, owns the subscriber
//! list (the wasm side is synchronous request/response), and falls back to
//! the JS engine on any failure.
//!
//! The run glue lives in [`engine`] (a port of `prototype/src/run.rs` and
//! the JS engine's action gating); the snapshot lives in [`snapshot`].
//! `serde_json` renders the JSON here so the core crate stays serde-free.

pub(crate) mod catalog;
pub(crate) mod engine;
pub(crate) mod snapshot;

use std::cell::RefCell;

use engine::{Engine, RUN_SEED};
use wasm_bindgen::prelude::*;

/// A live run: the engine contract's `game` object.
///
/// Every method is synchronous request/response over the JSON the UI
/// consumes; the state lives behind a [`RefCell`] because wasm is
/// single-threaded and the bridge hands out no references.
#[wasm_bindgen]
pub struct Game {
    engine: RefCell<Engine>,
}

#[wasm_bindgen]
impl Game {
    /// The contract snapshot as a JSON string (camelCase; see
    /// `prototype-html/CONTRACT.md`).
    #[must_use]
    pub fn get_state(&self) -> String {
        self.engine.borrow().get_state().to_string()
    }

    /// manage → battle: builds the battle seeded as the Bevy prototype
    /// wires seeds. Returns `{ok, message}`.
    #[must_use]
    pub fn start_battle(&self) -> String {
        self.engine
            .borrow_mut()
            .start_battle()
            .to_string()
    }

    /// Drives the battle one exchange: `{kind:'exchange', event}` or
    /// `{kind:'roundComplete', outcome}`, or `{ok:false, message}` when
    /// no battle is in progress.
    #[must_use]
    pub fn step(&self) -> String {
        self.engine.borrow_mut().step().to_string()
    }

    /// Designates the standing enemy with `enemy_id` as the volley's
    /// target (autobattle off, between rounds). Returns `{ok, message}`.
    #[must_use]
    pub fn designate(&self, enemy_id: usize) -> String {
        self.engine.borrow_mut().designate(enemy_id).to_string()
    }

    /// Drinks the belt potion at `belt_index` between rounds (autobattle
    /// off). Returns `{ok, message}`.
    #[must_use]
    pub fn drink(&self, belt_index: usize) -> String {
        self.engine.borrow_mut().drink(belt_index).to_string()
    }

    /// Queues the belt potion at `belt_index` for the next turn
    /// (autobattle on). Returns `{ok, message}`.
    #[must_use]
    pub fn queue_potion(&self, belt_index: usize) -> String {
        self.engine.borrow_mut().queue_potion(belt_index).to_string()
    }

    /// Fires the carried item at `pack_index`'s trigger (autobattle off).
    /// Returns `{ok, message}`.
    #[must_use]
    pub fn fire_pack_item(&self, pack_index: usize) -> String {
        self.engine.borrow_mut().fire_pack_item(pack_index).to_string()
    }

    /// Retreats between rounds: once per run, the wave repeats. Returns
    /// `{ok, message}`.
    #[must_use]
    pub fn retreat(&self) -> String {
        self.engine.borrow_mut().retreat().to_string()
    }

    /// Equips the pack item at `pack_index` (manage phase). Returns
    /// `{ok, message}`.
    #[must_use]
    pub fn equip_from_pack(&self, pack_index: usize) -> String {
        self.engine
            .borrow_mut()
            .equip_from_pack(pack_index)
            .to_string()
    }

    /// Unequips the loadout item at `loadout_index` into the pack (manage
    /// phase). Returns `{ok, message}`.
    #[must_use]
    pub fn unequip_to_pack(&self, loadout_index: usize) -> String {
        self.engine
            .borrow_mut()
            .unequip_to_pack(loadout_index)
            .to_string()
    }

    /// Discards the item at `index` in `zone` ("pack" or "loadout")
    /// outright (manage and reward phases). Returns `{ok, message}`.
    #[must_use]
    pub fn discard(&self, zone: &str, index: usize) -> String {
        self.engine.borrow_mut().discard(zone, index).to_string()
    }

    /// Drinks the belt potion at `belt_index` between waves (manage
    /// phase). Returns `{ok, message}`.
    #[must_use]
    pub fn drink_potion(&self, belt_index: usize) -> String {
        self.engine.borrow_mut().drink_potion(belt_index).to_string()
    }

    /// Flips the autobattle setting (manage phase). Returns `{ok, message}`.
    #[must_use]
    pub fn toggle_autobattle(&self) -> String {
        self.engine.borrow_mut().toggle_autobattle().to_string()
    }

    /// Applies the reward offer at `offer_index` (reward phase) and
    /// advances to the next wave. An item that fits nowhere is refused
    /// (`ok: false`). Returns `{ok, message}`.
    #[must_use]
    pub fn choose_reward(&self, offer_index: usize) -> String {
        self.engine.borrow_mut().choose_reward(offer_index).to_string()
    }

    /// Forges the reward offer without taking anything (reward phase):
    /// the wave still advances. Returns `{ok, message}`.
    #[must_use]
    pub fn skip_reward(&self) -> String {
        self.engine.borrow_mut().skip_reward().to_string()
    }

    /// Swaps the items at (`from_zone`, `from_index`) and (`to_zone`,
    /// `to_index`) — zones "pack" or "loadout" (manage phase). The
    /// contract's `swap({zone, index}, {zone, index})` arrives flattened:
    /// wasm-bindgen takes no JS objects. Returns `{ok, message}`.
    #[must_use]
    pub fn swap(
        &self,
        from_zone: &str,
        from_index: usize,
        to_zone: &str,
        to_index: usize,
    ) -> String {
        self.engine
            .borrow_mut()
            .swap(from_zone, from_index, to_zone, to_index)
            .to_string()
    }

    /// A fresh run: `seed` when given, the current seed otherwise.
    /// Returns `{ok, message}`.
    #[must_use]
    pub fn new_run(&self, seed: Option<u64>) -> String {
        self.engine.borrow_mut().new_run(seed).to_string()
    }
}

/// Creates a game for `seed` (the JS engine's `createGame({seed})`;
/// `None` keeps the frontend's fixed run seed, 85).
#[must_use]
#[wasm_bindgen]
pub fn create_game(seed: Option<u64>) -> Game {
    Game {
        engine: RefCell::new(Engine::new(seed.unwrap_or(RUN_SEED))),
    }
}