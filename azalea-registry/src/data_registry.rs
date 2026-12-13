use std::io;

use azalea_buf::BufReadError;
use simdnbt::owned::NbtTag;

use crate::{
    Registry,
    data::{self},
    holder::{Registries, RegistryDeserializesTo},
};

pub(crate) fn protocol_id_to_registry<R: Registry>(
    ctx: azalea_buf::Ctx,
    id: u32,
) -> Result<R, BufReadError> {
    let registries = <&Registries>::from(ctx);
    let ident = registries
        .contents
        .protocol_id_to_identifier(R::NAME.into(), id)
        .ok_or_else(|| {
            BufReadError::custom(format!(
                "got a resolvable {} with id {id}, which isn't in our registry",
                R::NAME
            ))
        })?;
    let ident = ident.clone();
    R::try_from(ident).map_err(|_| panic!("identifier returned by `protocol_id_to_identifier` should always be valid for this registry"))
}
pub(crate) fn registry_to_protocol_id<R: Registry>(
    registry: &R,
    ctx: azalea_buf::Ctx,
) -> io::Result<u32> {
    let registries = <&Registries>::from(ctx);
    let ident = registry.clone().into();
    let id = registries
        .contents
        .identifier_to_protocol_id(R::NAME, ident.clone())
        .ok_or_else(|| {
            io::Error::other(format!(
                "got a resolvable {} with value {ident}, which isn't in our registry",
                R::NAME
            ))
        })?;
    Ok(id)
}

pub trait DeserializableDataRegistry: Registry {
    type DeserializesTo: RegistryDeserializesTo;

    fn resolve<'a>(&self, registries: &'a Registries) -> Option<&'a Self::DeserializesTo> {
        let protocol_id = registry_to_protocol_id(self, azalea_buf::Ctx::new(registries)).ok()?;
        Self::DeserializesTo::get_for_registry(&registries.contents, Self::NAME, protocol_id)
    }
}

macro_rules! define_deserializes_to {
    ($($t:ty => $deserializes_to:ty),* $(,)?) => {
        $(
            impl DeserializableDataRegistry for $t {
                type DeserializesTo = $deserializes_to;
            }
        )*
    };
}
macro_rules! define_default_deserializes_to {
    ($($t:ty),* $(,)?) => {
        $(
            impl DeserializableDataRegistry for $t {
                type DeserializesTo = NbtTag;
            }
        )*
    };
}

define_deserializes_to! {
    data::DimensionKind => crate::holder::dimension_type::DimensionKindElement,
    data::Enchantment => crate::holder::enchantment::EnchantmentData,
}

define_default_deserializes_to! {
    data::DamageKind,
    data::Dialog,
    data::WolfSoundVariant,
    data::CowVariant,
    data::ChickenVariant,
    data::FrogVariant,
    data::CatVariant,
    data::PigVariant,
    data::PaintingVariant,
    data::WolfVariant,
    data::Biome,
}
