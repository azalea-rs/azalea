use azalea_buf::AzBuf;
use azalea_protocol_macros::ServerboundGamePacket;

#[derive(AzBuf, Clone, Debug, PartialEq, ServerboundGamePacket)]
pub struct ServerboundPlaceRecipe {
    #[var]
    pub container_id: i32,
    pub recipe_display_id: RecipeDisplayId,
    pub shift_down: bool,
}

#[derive(AzBuf, Clone, Debug, PartialEq)]
pub struct RecipeDisplayId {
    #[var]
    pub id: i32,
}
