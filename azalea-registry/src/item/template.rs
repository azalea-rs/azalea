use azalea_buf::AzBuf;
use azalea_codec::Codec;
use azalea_registry_builtin::builtin::ItemKind;

use crate::item::components::{DataComponent, DataComponentTrait, patch::DataComponentPatch};

/// A representation of an item that isn't in an inventory yet.
#[derive(Codec, Clone, Debug, PartialEq, AzBuf)]
#[codec(try_from = ItemKind)]
pub struct ItemStackTemplate {
    #[codec(rename = "id")]
    pub kind: ItemKind,
    #[var]
    #[codec(optional, default = 1)]
    pub count: i32,
    #[codec(optional, rename = "components")]
    pub component_patch: DataComponentPatch,
}
impl ItemStackTemplate {
    pub fn with_component<T: DataComponentTrait>(
        mut self,
        component: impl Into<Option<T>>,
    ) -> Self {
        let component: Option<T> = component.into();
        let component: Option<DataComponent> = component.map(|c| c.into());
        self.component_patch.insert_component(T::KIND, component);
        self
    }
}
impl Default for ItemStackTemplate {
    fn default() -> Self {
        Self {
            kind: ItemKind::Air,
            count: 1,
            component_patch: Default::default(),
        }
    }
}
impl From<ItemKind> for ItemStackTemplate {
    fn from(kind: ItemKind) -> Self {
        Self {
            kind,
            ..Default::default()
        }
    }
}
