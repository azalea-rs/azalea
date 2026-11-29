pub mod c_commands;
pub mod c_custom_payload;
pub mod s_custom_payload;

use azalea_buf::AzBuf;
use azalea_core::{
    game_type::{GameMode, OptionalGameType},
    identifier::Identifier,
    position::GlobalPos,
};
use azalea_registry::{
    data::DimensionKind,
    data_registry::DeserializableDataRegistry,
    registry_holder::{RegistryHolder, dimension_type::DimensionKindElement},
};
use tracing::error;

#[derive(AzBuf, Clone, Debug, PartialEq)]
pub struct CommonPlayerSpawnInfo {
    pub dimension_type: DimensionKind,
    pub dimension: Identifier,
    pub game_type: GameMode,
    pub previous_game_type: OptionalGameType,
    pub is_debug: bool,
    pub is_flat: bool,
    pub last_death_location: Option<GlobalPos>,
    #[var]
    pub portal_cooldown: u32,
    #[var]
    pub sea_level: i32,
}
impl CommonPlayerSpawnInfo {
    pub fn dimension_data<'a>(
        &self,
        registry_holder: &'a RegistryHolder,
    ) -> Option<&'a DimensionKindElement> {
        let dimension_res = self.dimension_type.resolve(registry_holder);
        let Some(dimension_data) = dimension_res else {
            error!("Couldn't resolve dimension_type {:?}", self.dimension_type);
            return None;
        };

        Some(dimension_data)
    }
}
