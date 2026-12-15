use azalea_buf::{AzBuf, impl_azbuf_bitset};
use azalea_core::bitset::FixedBitSet;
use azalea_protocol_macros::ClientboundGamePacket;
use azalea_registry::{builtin::RecipeBookCategory, holder::recipe::Ingredient};

use crate::{common::recipe::RecipeDisplayData, packets::game::s_place_recipe::RecipeDisplayId};

#[derive(AzBuf, ClientboundGamePacket, Clone, Debug, PartialEq)]
pub struct ClientboundRecipeBookAdd {
    pub entries: Box<[RecipeBookAddEntry]>,
    pub replace: bool,
}

#[derive(AzBuf, Clone, Debug, PartialEq)]
pub struct RecipeBookAddEntry {
    pub contents: RecipeDisplayEntry,
    pub flags: RecipeBookAddEntryFlags,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RecipeBookAddEntryFlags {
    pub notification: bool,
    pub highlight: bool,
}
impl_azbuf_bitset! {
    RecipeBookAddEntryFlags as FixedBitSet<2>,
    notification = 0,
    highlight = 1,
}

#[derive(AzBuf, Clone, Debug, PartialEq)]
pub struct RecipeDisplayEntry {
    pub id: RecipeDisplayId,
    pub display: RecipeDisplayData,
    // optional varint
    #[var]
    pub group: u32,
    pub category: RecipeBookCategory,
    pub crafting_requirements: Option<Box<[Ingredient]>>,
}
