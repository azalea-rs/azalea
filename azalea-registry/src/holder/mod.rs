//! The data sent to the client in the `ClientboundRegistryDataPacket`.
//!
//! This module contains the structures used to represent the registry
//! sent to the client upon login. This contains a lot of information about
//! the game, including the types of chat messages, dimensions, and
//! biomes.

pub mod block_predicate;
pub mod block_state_provider;
pub mod components;
pub mod dimension_type;
pub mod enchantment;
pub mod entity_effect;
pub mod float_provider;
pub mod particle;
pub mod sound;
pub mod value;

use std::{any::Any, collections::HashMap, sync::LazyLock};

use azalea_codec::Codec;
use azalea_core::identifier::Identifier;
use indexmap::IndexMap;
use simdnbt::owned::{NbtCompound, NbtTag};
use tracing::error;

/// The base of the registry.
///
/// This is the registry that is sent to the client upon login.
///
/// Note that `azalea-client` stores registries per-world rather than
/// per-client like you might expect. This is an optimization for swarms to
/// reduce memory usage, since registries are expected to be the same for every
/// client in a world.
#[derive(Clone, Debug, Default)]
pub struct Registries {
    // if you add new fields here, don't forget to also update
    // `Registries::append`, `protocol_id_to_identifier`, and
    // `define_default_deserializes_to!` in `data_registry.rs`.
    #[rustfmt::skip] // allow empty line

    /// Attributes about the dimension.
    pub dimension_type: RegistryType<dimension_type::DimensionKindElement>,
    pub enchantment: RegistryType<enchantment::EnchantmentData>,

    // TODO: these should have codecs written for them instead of relying on
    // untyped `NbtCompound`s
    pub world_clock: RegistryType<NbtCompound>,
    pub biome: RegistryType<NbtCompound>,
    pub damage_type: RegistryType<NbtCompound>,
    pub chat_type: RegistryType<NbtCompound>,
    pub block_transformer: RegistryType<NbtCompound>,
    pub trim_material: RegistryType<NbtCompound>,
    pub trim_pattern: RegistryType<NbtCompound>,
    pub instrument: RegistryType<NbtCompound>,
    pub jukebox_song: RegistryType<NbtCompound>,
    pub banner_pattern: RegistryType<NbtCompound>,
    pub wolf_variant: RegistryType<NbtCompound>,
    pub wolf_sound_variant: RegistryType<NbtCompound>,
    pub pig_variant: RegistryType<NbtCompound>,
    pub pig_sound_variant: RegistryType<NbtCompound>,
    pub cow_variant: RegistryType<NbtCompound>,
    pub cow_sound_variant: RegistryType<NbtCompound>,
    pub chicken_variant: RegistryType<NbtCompound>,
    pub chicken_sound_variant: RegistryType<NbtCompound>,
    pub zombie_nautilus_variant: RegistryType<NbtCompound>,
    pub frog_variant: RegistryType<NbtCompound>,
    pub painting_variant: RegistryType<NbtCompound>,
    pub cat_variant: RegistryType<NbtCompound>,
    pub cat_sound_variant: RegistryType<NbtCompound>,
    pub decorated_pot_pattern: RegistryType<NbtCompound>,
    pub dialog: RegistryType<NbtCompound>,

    /// Registries that we haven't implemented deserializable types for.
    ///
    /// You can still access these just fine, but they'll be NBT instead of
    /// nicer structs.
    pub extra: Box<HashMap<Identifier, RegistryType<NbtCompound>>>,
}
registry_holder_macro::registry_holder!(
    dimension_type,
    enchantment,
    world_clock,
    biome,
    damage_type,
    chat_type,
    block_transformer,
    trim_material,
    trim_pattern,
    instrument,
    jukebox_song,
    banner_pattern,
    wolf_variant,
    wolf_sound_variant,
    pig_variant,
    pig_sound_variant,
    cow_variant,
    cow_sound_variant,
    chicken_variant,
    chicken_sound_variant,
    zombie_nautilus_variant,
    frog_variant,
    painting_variant,
    cat_variant,
    cat_sound_variant,
    decorated_pot_pattern,
    dialog,
);

// declared like this so we can use the macro before this block :>
mod registry_holder_macro {
    #[macro_export]
    macro_rules! registry_holder {
        ($($registry:ident),* $(,)?) => {
            impl Registries {
                pub fn append(
                    &mut self,
                    id: Identifier,
                    entries: Vec<(Identifier, Option<NbtCompound>)>,
                ) {
                    if id.namespace() == "minecraft" {
                        match id.path() {
                            $(
                                stringify!($registry) => {
                                    return self.$registry.append_nbt(id, entries);
                                }
                            )*
                            _ => {}
                        }
                    }

                    self.extra
                        .entry(id.clone())
                        .or_default()
                        .append_nbt(id, entries);
                }

                pub fn extend(&mut self, other: Registries) {
                    $(
                        self.$registry = other.$registry;
                    )*
                    self.extra.extend(*other.extra);
                }

                /// Convert a protocol ID for a registry key (like the protocol_id for
                /// something that implements `DataRegistry`) and convert it to its string
                /// name.
                pub fn protocol_id_to_identifier(
                    &self,
                    registry: Identifier,
                    protocol_id: u32,
                ) -> Option<&Identifier> {
                    let index = protocol_id as usize;

                    if registry.namespace() == "minecraft" {
                        match registry.path() {
                            $(
                                stringify!($registry) => {
                                    return self.$registry.map.get_index(index).map(|(k, _)| k);
                                }
                            )*
                            _ => {}
                        }
                    }

                    self.extra
                        .get(&registry)
                        .and_then(|r| r.map.get_index(index))
                        .map(|(k, _)| k)
                }

                pub fn identifier_to_protocol_id(
                    &self,
                    registry: &'static str,
                    ident: Identifier,
                ) -> Option<u32> {
                    let registry = Identifier::from(registry);
                    if registry.namespace() == "minecraft" {
                        match registry.path() {
                            $(
                                stringify!($registry) => {
                                    return self
                                        .$registry
                                        .map
                                        .get_index_of(&ident)
                                        .map(|i| i as u32);
                                }
                            )*
                            _ => {}
                        }
                    }

                    self.extra
                        .get(&registry)
                        .and_then(|r| r.map.get_index_of(&ident))
                        .map(|i| i as u32)
                }
            }
        };
    }

    pub use registry_holder;
}

impl Default for &'static Registries {
    fn default() -> Self {
        static DEFAULT: LazyLock<Registries> = LazyLock::new(Registries::default);
        &DEFAULT
    }
}
impl azalea_buf::ResolverTrait for Registries {}

/// A collection of values for a certain type of registry data.
#[derive(Clone, Debug, Codec)]
pub struct RegistryType<T: Codec<NbtTag>> {
    pub map: Box<IndexMap<Identifier, T>>,
}

impl<T: Codec<NbtTag>> Default for RegistryType<T> {
    fn default() -> Self {
        Self {
            map: Box::new(IndexMap::new()),
        }
    }
}

impl<T: Codec<NbtTag>> RegistryType<T> {
    fn append_nbt(&mut self, id: Identifier, entries: Vec<(Identifier, Option<NbtCompound>)>) {
        let map = &mut self.map;
        for (key, value) in entries {
            if let Some(value) = value {
                let parsed = T::codec_read(&NbtTag::from(value.clone()));
                match parsed {
                    Ok(value) => {
                        map.insert(key, value);
                    }
                    Err(err) => {
                        error!("Error deserializing {id} entry {key}: {err:?}\n{value:?}");
                    }
                }
            } else {
                map.shift_remove(&key);
            }
        }
    }
}

pub trait RegistryDeserializesTo {
    fn get_for_registry<'a>(
        registries: &'a Registries,
        registry_name: &'static str,
        protocol_id: u32,
    ) -> Option<&'a Self>;
}

impl RegistryDeserializesTo for NbtCompound {
    fn get_for_registry<'a>(
        registries: &'a Registries,
        registry_name: &'static str,
        protocol_id: u32,
    ) -> Option<&'a Self> {
        registries
            .extra
            .get(&Identifier::new(registry_name))?
            .map
            .get_index(protocol_id as usize)
            .map(|i| i.1)
    }
}
impl RegistryDeserializesTo for dimension_type::DimensionKindElement {
    fn get_for_registry<'a>(
        registries: &'a Registries,
        registry_name: &'static str,
        protocol_id: u32,
    ) -> Option<&'a Self> {
        if registry_name != "dimension_type" {
            error!(
                "called RegistryDeserializesTo::get_for_registry with the wrong registry: {registry_name}"
            );
        }
        registries
            .dimension_type
            .map
            .get_index(protocol_id as usize)
            .map(|i| i.1)
    }
}
impl RegistryDeserializesTo for enchantment::EnchantmentData {
    fn get_for_registry<'a>(
        registries: &'a Registries,
        registry_name: &'static str,
        protocol_id: u32,
    ) -> Option<&'a Self> {
        if registry_name != "enchantment" {
            error!(
                "called RegistryDeserializesTo::get_for_registry with the wrong registry: {registry_name}"
            );
        }
        registries
            .enchantment
            .map
            .get_index(protocol_id as usize)
            .map(|i| i.1)
    }
}

impl<'a> From<azalea_buf::Ctx<'a>> for &'a Registries {
    fn from(ctx: azalea_buf::Ctx<'a>) -> Self {
        (ctx.resolver as &dyn Any)
            .downcast_ref::<Registries>()
            .expect("ctx was expected to have `Registries`")
    }
}

impl<'a> From<&'a Registries> for azalea_buf::Ctx<'a> {
    fn from(registries: &'a Registries) -> Self {
        azalea_buf::Ctx::new(registries)
    }
}
