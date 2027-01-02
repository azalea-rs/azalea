//! The data sent to the client in the `ClientboundRegistryDataPacket`.
//!
//! This module contains the structures used to represent the registry
//! sent to the client upon login. This contains a lot of information about
//! the game, including the types of chat messages, dimensions, and
//! biomes.

pub mod block_predicate;
pub mod block_state_provider;
pub mod components;
pub mod default;
pub mod dimension_type;
pub mod enchantment;
pub mod entity_effect;
pub mod float_provider;
pub mod particle;
pub mod recipe;
pub mod sound;
pub mod tags;
pub mod value;

#[doc(hidden)]
pub mod default_server {
    use std::sync::LazyLock;

    use crate::holder::RegistryContents;

    #[deprecated = "moved to `VANILLA_REGISTRY_CONTENTS`"]
    pub static DEFAULT_VANILLA_SERVER_REGISTRIES: &LazyLock<RegistryContents> =
        &super::default::VANILLA_SYNCHRONIZED_REGISTRY_CONTENTS;
}

use std::{
    any::Any,
    fmt::Debug,
    sync::{
        LazyLock,
        atomic::{self, AtomicBool},
    },
};

use azalea_codec::Codec;
use azalea_core::identifier::Identifier;
use indexmap::IndexMap;
use simdnbt::owned::NbtTag;
use tracing::{error, warn};

use crate::holder::{default::VANILLA_SYNCHRONIZED_REGISTRY_CONTENTS, tags::TagContents};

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
    pub contents: RegistryContents,
    pub tags: TagContents,
}

#[derive(Clone, Debug, Default, Codec)]
pub struct RegistryContents {
    // if you add new fields here, don't forget to also update
    // `Registries::append`, `protocol_id_to_identifier`, and
    // `define_default_deserializes_to!` in `data_registry.rs`.
    #[rustfmt::skip] // allow empty line

    /// Attributes about the dimension.
    #[codec(optional)]
    pub dimension_type: RegistryType<dimension_type::DimensionKindElement>,
    #[codec(optional)]
    pub enchantment: RegistryType<enchantment::EnchantmentData>,
    #[codec(optional)]
    pub biome: RegistryType<NbtTag>,

    /// This registry is not sent to clients on join, but it is accessible
    /// through [`VANILLA_REGISTRY_CONTENTS`].
    ///
    /// [`VANILLA_REGISTRY_CONTENTS`]: default::VANILLA_REGISTRY_CONTENTS
    #[codec(optional)]
    pub recipe: RegistryType<recipe::RecipeData>,

    /// Registries that we haven't implemented deserializable types for.
    ///
    /// You can still access these just fine, but they'll be NBT instead of
    /// nicer structs.
    #[codec(flatten)]
    pub extra: Box<IndexMap<Identifier, RegistryType<NbtTag>>>,
}
registry_contents_macro::registry_contents!(
    dimension_type: dimension_type::DimensionKindElement,
    enchantment: enchantment::EnchantmentData,
    recipe: recipe::RecipeData,
    biome
);

// declared like this so we can use the macro before this block :>
mod registry_contents_macro {
    #[macro_export]
    macro_rules! registry_contents {
        ($($registry:ident $(: $ty:ty)?),* $(,)?) => {
            impl RegistryContents {
                pub fn append(
                    &mut self,
                    id: Identifier,
                    entries: Vec<(Identifier, Option<NbtTag>)>,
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

                pub fn keys(&self, id: &Identifier) -> Box<[Identifier]> {
                    if id.namespace() == "minecraft" {
                        match id.path() {
                            $(
                                stringify!($registry) => {
                                    return self.$registry.map.keys().cloned().collect();
                                }
                            )*
                            _ => {}
                        }
                    }

                    self.extra.get(id).map(|r| r.map.keys().cloned().collect()).unwrap_or_default()
                }

                pub fn get(&self, registry_id: &Identifier, key: &Identifier) -> Option<NbtTag> {
                    if registry_id.namespace() == "minecraft" {
                        match registry_id.path() {
                            $(
                                stringify!($registry) => {
                                    let v = self.$registry.map.get(key)?.clone();
                                    let Ok(r) = v.codec_write() else {
                                        warn!("codec_write failed when getting registry item {registry_id} {key}");
                                        return None;
                                    };
                                    return Some(r);
                                }
                            )*
                            _ => {}
                        }
                    }

                    self.extra.get(registry_id).and_then(|r| r.map.get(key).cloned())
                }

                /// Returns the identifiers of the registries that we know about, plus the
                /// registries that we've received.
                ///
                /// This is not necessarily equivalent to the list of registries
                /// that we've received from the server.
                pub fn registry_ids(&self) -> Box<[Identifier]> {
                    let mut idents = Vec::new();
                    $(
                        idents.push(Identifier::const_new(stringify!($registry)));
                    )*
                    idents.extend(self.extra.keys().cloned());
                    idents.into()
                }

                pub fn extend(&mut self, other: RegistryContents) {
                    $(
                        if !other.$registry.map.is_empty() {
                            self.$registry = other.$registry;
                        }
                    )*
                    self.extra.extend(*other.extra);
                }

                /// Convert a protocol ID for a registry key (like the protocol_id for
                /// something that implements `DataRegistry`) and convert it to its string
                /// name.
                ///
                /// If a registry is built-in, it will be resolved with
                /// [`crate::builtin::protocol_id_to_identifier`].
                pub fn protocol_id_to_identifier(
                    &self,
                    registry: &Identifier,
                    protocol_id: u32,
                ) -> Option<Identifier> {
                    if let Some(ident) = $crate::builtin::protocol_id_to_identifier(registry, protocol_id) {
                        return Some(ident);
                    }

                    let index = protocol_id as usize;

                    if registry.namespace() == "minecraft" {
                        match registry.path() {
                            $(
                                stringify!($registry) => {
                                    return self.$registry.map.get_index(index).map(|(k, _)| k.clone());
                                }
                            )*
                            _ => {}
                        }
                    }

                    self.extra
                        .get(registry)
                        .and_then(|r| r.map.get_index(index))
                        .map(|(k, _)| k.clone())
                }

                pub fn identifier_to_protocol_id(
                    &self,
                    registry: &Identifier,
                    ident: &Identifier,
                ) -> Option<u32> {
                    if let Some(id) = $crate::builtin::identifier_to_protocol_id(registry, ident) {
                        return Some(id);
                    }

                    if registry.namespace() == "minecraft" {
                        match registry.path() {
                            $(
                                stringify!($registry) => {
                                    return self
                                        .$registry
                                        .map
                                        .get_index_of(ident)
                                        .map(|i| i as u32);
                                }
                            )*
                            _ => {}
                        }
                    }

                    self.extra
                        .get(registry)
                        .and_then(|r| r.map.get_index_of(ident))
                        .map(|i| i as u32)
                }
            }

            $( $(
                impl RegistryDeserializesTo for $ty {
                    fn get_for_registry<'a>(
                        registries: &'a RegistryContents,
                        registry: &Identifier,
                        protocol_id: u32,
                    ) -> Option<&'a Self> {
                        if registry.namespace() != "minecraft" || registry.path() != stringify!($registry) {
                            error!(
                                "called RegistryDeserializesTo::get_for_registry with the wrong registry: {registry}"
                            );
                        }
                        registries
                            .$registry
                            .map
                            .get_index(protocol_id as usize)
                            .map(|i| i.1)
                    }
                }
            )? )*
            };
    }

    pub use registry_contents;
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
#[codec(transparent)]
pub struct RegistryType<T: Codec + Clone> {
    pub map: Box<IndexMap<Identifier, T>>,
}

impl<T: Codec + Clone> Default for RegistryType<T> {
    fn default() -> Self {
        Self {
            map: Box::new(IndexMap::new()),
        }
    }
}
azalea_codec::impl_defaultable!(<T: Codec + Clone> for RegistryType<T>, self, self.map.is_empty());

impl<T: Codec + Clone> RegistryType<T> {
    pub fn get(&self, ident: Identifier) -> Option<&T> {
        self.map.get(&ident.to_owned())
    }
}
impl<T: Codec + Clone> RegistryType<T> {
    fn append_nbt(&mut self, id: Identifier, entries: Vec<(Identifier, Option<NbtTag>)>) {
        let map = &mut self.map;
        for (key, value) in entries {
            let Some(value) = value.or_else(|| {
                let v = VANILLA_SYNCHRONIZED_REGISTRY_CONTENTS.get(&id, &key);
                if v.is_none() {
                    warn!("failed to get {id} {key} from vanilla registries");
                }
                v
            }) else {
                continue;
            };

            let parsed = T::codec_read(&value);
            match parsed {
                Ok(value) => {
                    map.insert(key, value);
                }
                Err(err) => {
                    error!("Error deserializing {id} entry {key}: {err:?}\n{value:?}");
                }
            }
        }
    }
}

pub trait RegistryDeserializesTo {
    fn get_for_registry<'a>(
        registries: &'a RegistryContents,
        registry: &Identifier,
        protocol_id: u32,
    ) -> Option<&'a Self>;
}

impl RegistryDeserializesTo for NbtTag {
    fn get_for_registry<'a>(
        registries: &'a RegistryContents,
        registry: &Identifier,
        protocol_id: u32,
    ) -> Option<&'a Self> {
        registries
            .extra
            .get(registry)?
            .map
            .get_index(protocol_id as usize)
            .map(|i| i.1)
    }
}

impl<'a> From<azalea_buf::Ctx<'a>> for &'a Registries {
    fn from(ctx: azalea_buf::Ctx<'a>) -> Self {
        if let Some(registries) = (ctx.resolver as &dyn Any).downcast_ref::<Registries>() {
            registries
        } else {
            {
                static WARNED: AtomicBool = AtomicBool::new(false);
                if !WARNED.swap(true, atomic::Ordering::Relaxed) {
                    error!(
                        "Ctx was expected to have `Registries`. This error will not appear again."
                    )
                }
                Default::default()
            }
        }
    }
}

impl<'a> From<&'a Registries> for azalea_buf::Ctx<'a> {
    fn from(registries: &'a Registries) -> Self {
        azalea_buf::Ctx::new(registries)
    }
}
