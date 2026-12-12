use std::collections::HashMap;

use azalea_buf::AzBuf;
use azalea_core::identifier::Identifier;
use azalea_protocol_macros::ClientboundGamePacket;
use azalea_registry::{builtin::ItemKind, holder::recipe::Ingredient};

use crate::common::recipe::SlotDisplayData;

#[derive(AzBuf, ClientboundGamePacket, Clone, Debug, PartialEq)]
pub struct ClientboundUpdateRecipes {
    pub item_sets: HashMap<Identifier, RecipePropertySet>,
    pub stonecutter_recipes: Vec<SingleInputEntry>,
}

#[derive(AzBuf, Clone, Debug, PartialEq)]
pub struct SingleInputEntry {
    pub input: Ingredient,
    pub recipe: SelectableRecipe,
}
#[derive(AzBuf, Clone, Debug, PartialEq)]
pub struct SelectableRecipe {
    pub option_display: SlotDisplayData,
}

#[derive(AzBuf, Clone, Debug, PartialEq)]
pub struct RecipePropertySet {
    pub items: Vec<ItemKind>,
}
