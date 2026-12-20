use azalea_core::{
    entity_id::MinecraftEntityId,
    position::{BlockPos, Vec3},
};
use azalea_entity::{
    Attributes, Dead, Physics, Position, dimensions::EntityDimensions, metadata::Health,
};
use azalea_world::WorldName;

use super::EntityRef;
use crate::{Client, client_impl::error::AzaleaResult};

macro_rules! impl_entity_functions {
    ( $(
        Client:
        $(#[$client_doc:meta])*
        EntityRef:
        $(#[$entityref_doc:meta])*
        pub fn $fn_name:ident (&$fn_self:ident) -> $fn_returns:ty $fn_impl:block
    )* ) => {
        $(
            impl Client {
                $(#[$client_doc])*
                pub fn $fn_name(&$fn_self) -> $fn_returns $fn_impl
            }
            impl EntityRef {
                $(#[$entityref_doc])*
                pub fn $fn_name(&$fn_self) -> $fn_returns $fn_impl
            }
        )*
    };
}

// these functions are defined this way because we want them to be duplicated
// for both Client and EntityRef but still have their own documentation
impl_entity_functions! {
    Client:
    /// Get the client's position in the world, which is the same as its feet
    /// position.
    ///
    /// This is a shortcut for `**bot.component::<Position>()?`.
    ///
    /// To get the client's eye position, use [`Self::eye_position`]. If you
    /// only need per-block coordinate precision, [`Self::block_pos`] is also
    /// available.
    ///
    /// Note that this value is given a default of [`Vec3::ZERO`] when it
    /// receives the login packet, its true position may be set ticks
    /// later.
    EntityRef:
    /// Get the entity's position in the world, which is the same as its feet
    /// position.
    ///
    /// To get the entity's eye position, use [`Self::eye_position`]. If you
    /// only need per-block coordinate precision, [`Self::block_pos`] is also
    /// available.
    ///
    /// Also see [`Client::position`].
    pub fn position(&self) -> AzaleaResult<Vec3> {
        Ok(**self.component::<Position>()?)
    }

    Client:
    /// Get the client's block position in the world.
    ///
    /// Also see [`Self::position`].
    EntityRef:
    /// Get the entity's block position in the world.
    ///
    /// Also see [`Client::block_pos`].
    pub fn block_pos(&self) -> AzaleaResult<BlockPos> {
        self.position().map(BlockPos::from)
    }

    Client:
    /// Get the bounding box dimensions for our client, which contains our
    /// width, height, and eye height.
    ///
    /// This is a shortcut for
    /// `self.component::<EntityDimensions>()`.
    EntityRef:
    /// Get the bounding box dimensions for the entity, which contains its
    /// width, height, and eye height.
    ///
    /// Also see [`Client::dimensions`]
    pub fn dimensions(&self) -> AzaleaResult<EntityDimensions> {
        Ok(self.component::<EntityDimensions>()?.clone())
    }

    Client:
    /// Get the position of this client's eyes.
    ///
    /// Also see [`Self::position`].
    ///
    /// This is a shortcut for
    /// `bot.position().up(bot.dimensions().eye_height)`.
    ///
    /// The default eye height for players is 1.62.
    EntityRef:
    /// Get the position of this entity's eyes.
    ///
    /// Also see [`Client::eye_position`].
    pub fn eye_position(&self) -> AzaleaResult<Vec3> {
        self.query_self::<(&Position, &EntityDimensions), _>(|(pos, dim)| {
            pos.up(dim.eye_height as f64)
        })
    }

    Client:
    /// Get the health of this client, typically in the range `0..=20`.
    ///
    /// This is a shortcut for `*bot.component::<Health>()`.
    EntityRef:
    /// Get the health of this entity, typically in the range `0..=20`.
    ///
    /// Also see [`Client::health`].
    pub fn health(&self) -> AzaleaResult<f32> {
        Ok(**self.component::<Health>()?)
    }

    Client:
    /// Get the Minecraft ID of this client.
    ///
    /// See [`MinecraftEntityId`] for more details. For persistent identifiers,
    /// consider using [`Self::uuid`] instead.
    ///
    /// This is a shortcut for `**self.component::<MinecraftEntityId>()`.
    EntityRef:
    /// Get the Minecraft ID of this entity.
    ///
    /// See [`MinecraftEntityId`] for more details. For persistent identifiers,
    /// consider using [`Self::uuid`] instead.
    ///
    /// Also see [`Client::minecraft_id`].
    pub fn minecraft_id(&self) -> AzaleaResult<MinecraftEntityId> {
        Ok(*self.component::<MinecraftEntityId>()?)
    }

    Client:
    /// Returns the attribute values of our player, which can be used to
    /// determine things like our movement speed.
    EntityRef:
    /// Returns the attribute values of the entity, which can be used to
    /// determine things like its movement speed.
    pub fn attributes(&self) -> AzaleaResult<Attributes> {
        // this *could* return a mapped read guard for performance but that rarely
        // matters and it's just easier for the user if it doesn't.
        Ok(self.component::<Attributes>()?.clone())
    }

    Client:
    #[doc(hidden)]
    #[deprecated = "renamed to `world_name`."]
    EntityRef:
    #[doc(hidden)]
    #[deprecated = "renamed to `world_name`."]
    pub fn instance_name(&self) -> AzaleaResult<WorldName> {
        self.world_name()
    }

    Client:
    /// Get the name of the world that the bot is in.
    ///
    /// This can be used to check if the client is in the same world as another
    /// entity.
    #[doc(alias("dimension_name"))]
    EntityRef:
    /// Get the name of the world that the entity is in.
    ///
    /// This can be used to check if the entity is in the same world as another
    /// entity.
    ///
    /// Also see [`Client::world_name`],
    #[doc(alias("dimension_name"))]
    pub fn world_name(&self) -> AzaleaResult<WorldName> {
        Ok((*self.component::<WorldName>()?).clone())
    }

    Client:
    /// Returns whether the client is alive and in the world.
    ///
    /// You should avoid using this if you have auto-respawn enabled (which is
    /// the default), instead consider watching for
    /// [`Event::Death`](crate::Event::Death) instead.
    ///
    /// Also see [`Self::exists`].
    EntityRef:
    /// Returns whether the entity is alive and hasn't despawned.
    ///
    /// Unlike most functions in `EntityRef`, this one will not panic if the
    /// entity is despawned. Because of this, it may be useful to check `is_alive`
    /// before calling functions that request data from the world.
    ///
    /// Also see [`Client::is_alive`] and [`Self::exists`].
    pub fn is_alive(&self) -> bool {
        self.query_self::<Option<&Dead>, _>(|dead| dead.is_none()).unwrap_or(false)
    }

    Client:
    /// Returns whether the client is in the world (has been assigned an entity ID).
    ///
    /// Like [`Self::is_alive`], this will not panic.
    EntityRef:
    /// Returns whether the entity is in the world and hasn't despawned.
    ///
    /// Like [`Self::is_alive`], this will not panic.
    ///
    /// Also see [`Client::exists`].
    pub fn exists(&self) -> bool {
        self.query_self::<Option<&MinecraftEntityId>, _>(|entity_id| entity_id.is_some()).unwrap_or(false)
    }

    Client:
    /// Returns the complete [`Physics`] data for this client, including velocity, bounding box,
    /// collisions, etc.
    EntityRef:
    /// Returns the complete [`Physics`] data for this entity, including velocity, bounding box,
    /// collisions, etc.
    ///
    /// Also see [`Client::physics`].
    pub fn physics(&self) -> AzaleaResult<Physics> {
        Ok(self.component::<Physics>()?.clone())
    }
}
