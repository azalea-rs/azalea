#![doc = include_str!("../README.md")]
// used for `azalea_codec::types::ConstFromStr` impls
#![feature(const_trait_impl, const_cmp)]

// needed for the registry macro to be able to reference itself
extern crate self as azalea_registry_builtin;

use std::{fmt::Debug, hash::Hash};

use azalea_buf::AzBuf;
use azalea_core::identifier::Identifier;

pub mod builtin;

// surely a reasonable number of constraints
pub trait BuiltinRegistry:
    AzBuf
    + PartialEq
    + PartialOrd
    + Ord
    + Clone
    + Hash
    + Into<Identifier>
    + TryFrom<Identifier, Error: Debug>
    + Debug
    + 'static
{
    const NAME: Identifier;

    fn builtin_from_id(id: u32) -> Option<Self>;
    fn builtin_into_id(&self) -> u32;
}

macro_rules! declare_registries {
    (
        $(
            $name:literal => $ty:ty,
        )*
    ) => {
        /// Resolve a built-in registry from its protocol ID into its [`Identifier`].
        ///
        /// Also see `RegistryContents::protocol_id_to_identifier`.
        ///
        /// [`Identifier`]: azalea_core::identifier::Identifier
        pub fn protocol_id_to_identifier(
            registry: &azalea_core::identifier::Identifier,
            id: u32,
        ) -> Option<azalea_core::identifier::Identifier> {
            if registry.namespace() != "minecraft" {
                return None;
            }
            Some(match registry.path() {
                $(
                    $name => <$ty>::from_u32(id)?.to_identifier(),
                )*
                _ => return None,
            })
        }


        /// Resolve a built-in registry from its protocol ID into its [`Identifier`].
        ///
        /// Also see `RegistryContents::identifier_to_protocol_id`.
        ///
        /// [`Identifier`]: azalea_core::identifier::Identifier
        pub fn identifier_to_protocol_id(
            registry: &azalea_core::identifier::Identifier,
            variant: &azalea_core::identifier::Identifier,
        ) -> Option<u32> {
            if registry.namespace() != "minecraft" {
                return None;
            }
            Some(match registry.path() {
                $(
                    $name => $crate::BuiltinRegistry::builtin_into_id(&<$ty>::try_from(variant).ok()?),
                )*
                _ => return None,
            })
        }
    };
}
pub(crate) use declare_registries;
