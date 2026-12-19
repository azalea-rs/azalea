use std::ops::Deref;

use azalea_registry::{HolderSet, builtin::ItemKind, item::ItemStack};

use crate::container::{
    crafting::{CraftingError, craft},
    handle::{ContainerHandle, ContainerHandleRef},
};

/// A container for a [`ContainerHandle`], where we're promising that it's the
/// player's inventory.
///
/// This is typically created from [`Client::open_inventory`].
///
/// [`Client::open_inventory`]: crate::Client::open_inventory
pub struct PlayerInventoryHandle(pub PlayerInventoryHandleRef);
pub struct PlayerInventoryHandleRef(pub ContainerHandleRef);
impl PlayerInventoryHandleRef {
    /// Craft an item in our 2x2 crafting grid based on its vanilla recipe.
    ///
    /// ```
    /// # use azalea::{prelude::*, container::crafting::CraftingError};
    /// # async fn example(bot: &Client) -> Result<(), CraftingError> {
    /// if let Ok(inv) = bot.open_inventory() {
    ///     inv.craft(items::PLANKS).await?;
    ///     inv.craft(ItemKind::CraftingTable).await?;
    /// }
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// Also see [`CraftingHandleRef::craft`].
    ///
    /// [`CraftingHandleRef::craft`]: crate::container::crafting::CraftingHandleRef::craft
    pub async fn craft(
        &self,
        result: impl Into<HolderSet<ItemKind>>,
    ) -> Result<ItemStack, CraftingError> {
        craft(&self.0, result).await
    }
}
impl PlayerInventoryHandle {
    /// Explicitly close the player inventory.
    pub fn close(self) {}
}
impl Deref for PlayerInventoryHandle {
    type Target = PlayerInventoryHandleRef;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl Deref for PlayerInventoryHandleRef {
    type Target = ContainerHandleRef;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl Drop for PlayerInventoryHandle {
    fn drop(&mut self) {
        self.send_close();
    }
}
impl From<ContainerHandle> for PlayerInventoryHandle {
    fn from(handle: ContainerHandle) -> Self {
        Self(handle.get_ref_without_closing().into())
    }
}
impl From<ContainerHandleRef> for PlayerInventoryHandleRef {
    fn from(handle: ContainerHandleRef) -> Self {
        Self(handle)
    }
}
