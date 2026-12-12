//! The prototype's sprite handles: one per combatant, plus a generic icon
//! per item archetype and per potion type. Loaded once at startup from the
//! pinned asset root; the global `ImagePlugin` nearest sampler keeps the
//! pixels crisp when the scene scales them up.

use bevy::prelude::*;

use game::components::ItemArchetype;
use game::potions::PotionId;

/// The loaded sprite handles, keyed by what they draw.
#[derive(Resource)]
pub struct Sprites {
    /// The flat gray fallback for a name without a sprite — defensive: the
    /// wave generator only draws from the eight named sprites.
    placeholder: Handle<Image>,
    /// The player's sprite.
    player: Handle<Image>,
    /// One sprite per enemy name the wave generator draws from.
    husk: Handle<Image>,
    /// One sprite per enemy name the wave generator draws from.
    wisp: Handle<Image>,
    /// One sprite per enemy name the wave generator draws from.
    snake: Handle<Image>,
    /// One sprite per enemy name the wave generator draws from.
    brute: Handle<Image>,
    /// One sprite per enemy name the wave generator draws from.
    gargoyle: Handle<Image>,
    /// One sprite per enemy name the wave generator draws from.
    reaver: Handle<Image>,
    /// One sprite per enemy name the wave generator draws from.
    warden: Handle<Image>,
    /// One sprite per enemy name the wave generator draws from.
    revenant: Handle<Image>,
    /// The generic icon for a physical-archetype item.
    item_physical: Handle<Image>,
    /// The generic icon for a magic-archetype item.
    item_magic: Handle<Image>,
    /// The generic icon for an artifact-archetype item.
    item_artifact: Handle<Image>,
    /// The generic bottle for a healing potion.
    potion_healing: Handle<Image>,
    /// The generic bottle for a purifying potion.
    potion_purifying: Handle<Image>,
    /// The generic bottle for a potency potion.
    potion_potency: Handle<Image>,
}

impl Sprites {
    /// Loads every sprite handle from the pinned asset root.
    pub fn load(assets: Res<AssetServer>) -> Self {
        let load = |name: &str| assets.load(format!("sprites/{name}.png"));
        Self {
            placeholder: load("placeholder"),
            player: load("player"),
            husk: load("husk"),
            wisp: load("wisp"),
            snake: load("snake"),
            brute: load("brute"),
            gargoyle: load("gargoyle"),
            reaver: load("reaver"),
            warden: load("warden"),
            revenant: load("revenant"),
            item_physical: load("item_physical"),
            item_magic: load("item_magic"),
            item_artifact: load("item_artifact"),
            potion_healing: load("potion_healing"),
            potion_purifying: load("potion_purifying"),
            potion_potency: load("potion_potency"),
        }
    }

    /// The gray placeholder handle, for a combatant without dedicated art.
    pub const fn placeholder(&self) -> &Handle<Image> {
        &self.placeholder
    }

    /// The player's sprite handle.
    pub const fn player(&self) -> &Handle<Image> {
        &self.player
    }

    /// The enemy sprite for a formation name; an unknown name falls back to
    /// the gray placeholder.
    pub fn enemy(&self, name: &str) -> Handle<Image> {
        match name {
            "Husk" => self.husk.clone(),
            "Wisp" => self.wisp.clone(),
            "Snake" => self.snake.clone(),
            "Brute" => self.brute.clone(),
            "Gargoyle" => self.gargoyle.clone(),
            "Reaver" => self.reaver.clone(),
            "Warden" => self.warden.clone(),
            "Revenant" => self.revenant.clone(),
            _ => self.placeholder.clone(),
        }
    }

    /// The generic icon for an item archetype — the doll, the pack, and the
    /// loadout all draw these; unique per-item art is a later decision.
    pub const fn item(&self, archetype: ItemArchetype) -> &Handle<Image> {
        match archetype {
            ItemArchetype::Physical => &self.item_physical,
            ItemArchetype::Magic => &self.item_magic,
            ItemArchetype::Artifact => &self.item_artifact,
        }
    }

    /// The generic potion bottle for a potion type, color-coded per type.
    pub const fn potion(&self, id: PotionId) -> &Handle<Image> {
        match id {
            PotionId::Healing => &self.potion_healing,
            PotionId::Purifying => &self.potion_purifying,
            PotionId::Potency => &self.potion_potency,
        }
    }
}

/// Startup system: loads every sprite handle into a [`Sprites`] resource.
pub fn load_sprites(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Sprites::load(assets));
}
