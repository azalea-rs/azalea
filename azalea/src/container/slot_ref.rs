use azalea_inventory::operations::ThrowClick;
use azalea_registry::item::{ItemComponentsExt, ItemStack, components::DataComponentTrait};

use crate::container::handle::{ContainerError, ContainerHandleRef, ContainerResult};

#[derive(Clone, Debug)]
pub struct SlotRef {
    container: ContainerHandleRef,
    index: u16,
}

impl SlotRef {
    pub fn new(container: ContainerHandleRef, index: u16) -> Self {
        Self { container, index }
    }
    /// Returns the index of this slot.
    pub fn index(&self) -> u16 {
        self.index
    }

    /// Returns the [`ItemStack`] at the slot if the container is still open, or
    /// an error if the container is closed.
    ///
    /// Consider using [`Self::map_item`] for performance if you want to avoid
    /// cloning the `ItemStack`.
    pub fn item(&self) -> ContainerResult<ItemStack> {
        self.container
            .menu()?
            .slot(self.index)
            .cloned()
            .ok_or(ContainerError::InvalidSlot)
    }

    pub fn map_item<R>(&self, f: impl FnOnce(&ItemStack) -> R) -> ContainerResult<R> {
        self.container
            .menu()?
            .slot(self.index)
            .map(f)
            .ok_or(ContainerError::InvalidSlot)
    }

    /// Returns true if the slot is empty.
    ///
    /// See [`ItemStack::is_empty`].
    pub fn is_empty(&self) -> ContainerResult<bool> {
        self.item().map(|i| i.is_empty())
    }
    /// Returns the amount of the item in the slot.
    ///
    /// See [`ItemStack::count`].
    pub fn count(&self) -> ContainerResult<i32> {
        self.item().map(|i| i.count())
    }

    #[doc(hidden)]
    #[deprecated = "use `slot.item()?.get_component()` instead."]
    pub fn get_component<T: DataComponentTrait>(&self) -> Option<T> {
        self.item().ok()?.get_component().cloned()
    }

    /// Shortcut for [`ContainerHandleRef::left_click`].
    pub fn left_click(&self) {
        self.container.left_click(self.index);
    }
    /// Shortcut for [`ContainerHandleRef::right_click`].
    pub fn right_click(&self) {
        self.container.right_click(self.index);
    }
    /// Shortcut for [`ContainerHandleRef::shift_click`].
    pub fn shift_click(&self) {
        self.container.shift_click(self.index);
    }
    /// Shortcut for [`ContainerHandleRef::hotbar_swap`].
    pub fn hotbar_swap(&self, hotbar_idx: u8) {
        self.container.hotbar_swap(self.index, hotbar_idx);
    }

    /// Dropping an item, like pressing Q on it.
    pub fn throw_one(&self) {
        self.container
            .click(ThrowClick::Single { slot: self.index });
    }
    /// Dropping this entire item stack, like pressing Shift+Q on it.
    pub fn throw_all(&self) {
        self.container.click(ThrowClick::All { slot: self.index });
    }
}
