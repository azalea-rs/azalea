// this module is contained in azalea-registry (as opposed to being in
// azalea-inventory or its own thing) because Particle needs ItemStack. maybe we
// should move `item` and `registry_holder` to its own crate? idk, it's probably
// fine like this for now.

pub mod checksum;
pub mod components;
pub mod consume_effect;
pub mod default_components;
pub mod template;

use std::{
    fmt::Debug,
    io::{self, Cursor, Write},
};

use azalea_buf::{AzBuf, AzBufVar, BufReadError};
use azalea_codec::Codec;

use crate::{
    builtin::ItemKind,
    item::{
        components::{
            DataComponent, DataComponentTrait, MaxStackSize,
            patch::{DataComponentPatch, EMPTY_DATA_COMPONENT_PATCH},
        },
        default_components::get_default_component,
    },
};

/// A trait for item-related types with data components.
pub trait ItemComponentsExt {
    /// Get the value of a data component for this item.
    ///
    /// This is used for things like getting the damage of an item, or seeing
    /// how much food it replenishes.
    fn get_component<T: DataComponentTrait>(&self) -> Option<&T>;
    /// Get the maximum stack size for this item.
    ///
    /// This is a signed integer to be consistent with the `count` field of
    /// [`ItemStackData`].
    ///
    /// [`ItemStackData`]: crate::item::ItemStackData
    fn max_stack_size(&self) -> i32 {
        self.get_component::<MaxStackSize>().map_or(64, |s| s.count)
    }

    /// Whether this item can be stacked with other items.
    ///
    /// This is equivalent to `self.max_stack_size() > 1`.
    fn stackable(&self) -> bool {
        self.max_stack_size() > 1
    }
}

impl ItemComponentsExt for ItemKind {
    /// Get the default component value for this item kind.
    fn get_component<T: DataComponentTrait>(&self) -> Option<&T> {
        get_default_component::<T>(*self)
    }
}
impl ItemComponentsExt for ItemStack {
    fn get_component<T: DataComponentTrait>(&self) -> Option<&T> {
        self.as_present().and_then(|i| i.get_component::<T>())
    }
}
impl ItemComponentsExt for ItemStackData {
    fn get_component<T: DataComponentTrait>(&self) -> Option<&T> {
        if let Some(c) = self.component_patch.get::<T>() {
            Some(c)
        } else {
            get_default_component::<T>(self.kind)
        }
    }
}

/// The contents of an inventory slot.
///
/// This is the main type for representing items, and it's used for the case
/// where an item may or may not be present. When the slot is guaranteed to be
/// non-empty, [`ItemStackData`] should be used instead.
///
/// This type can be cheaply cloned, as the inner [`DataComponentPatch`] is
/// backed by an `Arc`. It does not have interior mutability, however.
///
/// Also see [`ItemStackTemplate`].
///
/// [`ItemStackTemplate`]: template::ItemStackTemplate
#[derive(Clone, Debug, Default, PartialEq, Codec)]
pub enum ItemStack {
    #[codec(unit)]
    #[default]
    Empty,
    Present(ItemStackData),
}
/// An item in an inventory, with a count and a set of data components.
///
/// Usually you want [`ItemStack`] or [`ItemKind`] instead.
#[derive(Clone, PartialEq, Codec)]
pub struct ItemStackData {
    #[codec(rename = "id")]
    pub kind: ItemKind,
    /// The amount of the item in this slot.
    ///
    /// The count can be zero or negative, but this is rare.
    pub count: i32,
    /// The item's components that the server set to be different from the
    /// defaults.
    #[codec(optional, rename = "components")]
    pub component_patch: DataComponentPatch,
}

impl ItemStack {
    /// Create a new [`ItemStack`] with the given number of [`ItemKind`]s.
    ///
    /// If item is air or the count isn't positive, then it'll be set to an
    /// empty `ItemStack`.
    pub fn new(item: ItemKind, count: i32) -> Self {
        let mut i = ItemStack::Present(ItemStackData::new(item, count));
        // set it to Empty if the item is air or if the count isn't positive
        i.update_empty();
        i
    }

    /// Check if the slot is ItemStack::Empty, if the count is <= 0, or if the
    /// item is air.
    ///
    /// This is the opposite of [`ItemStack::is_present`].
    pub fn is_empty(&self) -> bool {
        match self {
            ItemStack::Empty => true,
            ItemStack::Present(item) => item.is_empty(),
        }
    }
    /// Check if the slot is not ItemStack::Empty, if the count is > 0, and if
    /// the item is not air.
    ///
    /// This is the opposite of [`ItemStack::is_empty`].
    pub fn is_present(&self) -> bool {
        !self.is_empty()
    }

    /// Return the amount of the item in the slot, or 0 if the slot is empty.
    ///
    /// Note that it's possible for the count to be zero or negative when the
    /// slot is present.
    pub fn count(&self) -> i32 {
        match self {
            ItemStack::Empty => 0,
            ItemStack::Present(i) => i.count,
        }
    }

    /// Remove `count` items from this slot, returning the removed items.
    pub fn split(&mut self, count: u32) -> ItemStack {
        match self {
            ItemStack::Empty => ItemStack::Empty,
            ItemStack::Present(i) => {
                let returning = i.split(count);
                if i.is_empty() {
                    *self = ItemStack::Empty;
                }
                ItemStack::Present(returning)
            }
        }
    }

    /// Get the `kind` of the item in this slot, or [`ItemKind::Air`]
    pub fn kind(&self) -> ItemKind {
        match self {
            ItemStack::Empty => ItemKind::Air,
            ItemStack::Present(i) => i.kind,
        }
    }

    /// Update whether this slot is empty, based on the count.
    pub fn update_empty(&mut self) {
        if let ItemStack::Present(i) = self
            && i.is_empty()
        {
            *self = ItemStack::Empty;
        }
    }

    /// Convert this slot into an [`ItemStackData`], if it's present.
    pub fn as_present(&self) -> Option<&ItemStackData> {
        match self {
            ItemStack::Empty => None,
            ItemStack::Present(i) => Some(i),
        }
    }

    pub fn as_present_mut(&mut self) -> Option<&mut ItemStackData> {
        match self {
            ItemStack::Empty => None,
            ItemStack::Present(i) => Some(i),
        }
    }

    pub fn component_patch(&self) -> &DataComponentPatch {
        self.as_present()
            .map_or_else(|| &*EMPTY_DATA_COMPONENT_PATCH, |i| &i.component_patch)
    }

    pub fn with_component<T: DataComponentTrait>(
        mut self,
        component: impl Into<Option<T>>,
    ) -> Self {
        if let ItemStack::Present(i) = &mut self {
            let component: Option<T> = component.into();
            let component: Option<DataComponent> = component.map(|c| c.into());
            i.component_patch.insert_component(T::KIND, component);
        }
        self
    }

    /// Returns whether this item could be merged into another item, ignoring
    /// counts.
    ///
    /// If either stacks are [`ItemStack::Empty`], this will also return true.
    ///
    /// Also see [`ItemStackData::is_same_item_and_components`].
    pub fn is_compatible(&self, other: &ItemStack) -> bool {
        let Some(this) = self.as_present() else {
            return true;
        };
        let Some(other) = other.as_present() else {
            return true;
        };
        this.is_same_item_and_components(other)
    }

    /// Returns whether this stack's count is greater than or equal to its stack
    /// size.
    pub fn stack_limit_reached(&self) -> bool {
        self.count() >= self.max_stack_size()
    }
}

impl ItemStackData {
    /// Create a new [`ItemStackData`] with the given number of [`ItemKind`]s.
    pub fn new(item: ItemKind, count: i32) -> Self {
        ItemStackData {
            count,
            kind: item,
            component_patch: Default::default(),
        }
    }

    /// Remove `count` items from this slot, returning the removed items.
    pub fn split(&mut self, count: u32) -> ItemStackData {
        let returning_count = i32::min(count as i32, self.count);
        let mut returning = self.clone();
        returning.count = returning_count;
        self.count -= returning_count;
        returning
    }

    /// Check if the count of the item is <= 0 or if the item is air.
    pub fn is_empty(&self) -> bool {
        self.count <= 0 || self.kind == ItemKind::Air
    }

    /// Whether this item is the same as another item, ignoring the count.
    ///
    /// ```
    /// # use azalea_registry::{builtin::ItemKind, item::ItemStackData};
    /// let mut a = ItemStackData::from(ItemKind::Stone);
    /// let mut b = ItemStackData::new(ItemKind::Stone, 2);
    /// assert!(a.is_same_item_and_components(&b));
    ///
    /// b.kind = ItemKind::Dirt;
    /// assert!(!a.is_same_item_and_components(&b));
    /// ```
    pub fn is_same_item_and_components(&self, other: &ItemStackData) -> bool {
        self.kind == other.kind && self.component_patch == other.component_patch
    }

    /// Returns whether this stack's count is greater than or equal to its stack
    /// size.
    pub fn stack_limit_reached(&self) -> bool {
        self.count >= self.max_stack_size()
    }
}

impl AzBuf for ItemStack {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let count = i32::azalea_read_var(ctx, buf)?;
        if count <= 0 {
            Ok(Self::Empty)
        } else {
            let kind = ItemKind::azalea_read(ctx, buf)?;
            let component_patch = DataComponentPatch::azalea_read(ctx, buf)?;
            Ok(Self::from(ItemStackData {
                count,
                kind,
                component_patch,
            }))
        }
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        match self {
            Self::Empty => 0_i32.azalea_write_var(ctx, buf)?,
            Self::Present(i) => {
                i.count.azalea_write_var(ctx, buf)?;
                i.kind.azalea_write(ctx, buf)?;
                i.component_patch.azalea_write(ctx, buf)?;
            }
        };
        Ok(())
    }
}

impl Debug for ItemStackData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = f.debug_struct("ItemStackData");
        s.field("kind", &self.kind);
        s.field("count", &self.count);
        if !self.component_patch.is_empty() {
            s.field("component_patch", &self.component_patch);
        }
        s.finish()
    }
}

impl From<ItemStackData> for ItemStack {
    fn from(item: ItemStackData) -> Self {
        if item.is_empty() {
            ItemStack::Empty
        } else {
            ItemStack::Present(item)
        }
    }
}
impl From<ItemKind> for ItemStack {
    fn from(item: ItemKind) -> Self {
        ItemStack::new(item, 1)
    }
}
impl From<(ItemKind, i32)> for ItemStack {
    fn from(item: (ItemKind, i32)) -> Self {
        ItemStack::new(item.0, item.1)
    }
}
impl From<ItemKind> for ItemStackData {
    fn from(item: ItemKind) -> Self {
        ItemStackData::new(item, 1)
    }
}
impl From<(ItemKind, i32)> for ItemStackData {
    fn from(item: (ItemKind, i32)) -> Self {
        ItemStackData::new(item.0, item.1)
    }
}

#[doc(hidden)]
#[deprecated = "moved to `item::template::ItemStackTemplate`."]
pub type ItemStackTemplate = crate::item::template::ItemStackTemplate;
