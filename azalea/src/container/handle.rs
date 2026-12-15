use std::{fmt, fmt::Debug};

use azalea_chat::FormattedText;
use azalea_client::client_inventory::{CloseContainerEvent, ContainerClickEvent};
use azalea_entity::inventory::Inventory;
use azalea_inventory::{
    Menu,
    operations::{ClickOperation, PickupClick, QuickMoveClick},
};
use azalea_registry::builtin::MenuKind;
use derive_more::Deref;
use thiserror::Error;

use crate::{Client, container::slot_ref::SlotRef, error::MissingComponentError};

/// A handle to a container that may be open.
///
/// This does not close the container when it's dropped. See [`ContainerHandle`]
/// if that behavior is desired.
#[derive(Clone)]
pub struct ContainerHandleRef {
    pub id: i32,
    pub client: Client,
}
impl Debug for ContainerHandleRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ContainerHandle")
            .field("id", &self.id())
            .finish()
    }
}
impl ContainerHandleRef {
    pub fn new(id: i32, client: Client) -> Self {
        Self { id, client }
    }

    pub fn close(&self) {
        self.client.ecs.write().trigger(CloseContainerEvent {
            entity: self.client.entity,
            id: self.id,
        });
    }

    /// Get the ID of the container.
    ///
    /// If this is 0, that means it's the player's inventory. Otherwise, the
    /// number isn't really meaningful since only one container can be open
    /// at a time.
    pub fn id(&self) -> i32 {
        self.id
    }

    /// Returns the menu of the container.
    ///
    /// If the container is closed, this will return `None`.
    ///
    /// Note that any modifications you make to the `Menu` you're given will not
    /// actually cause any packets to be sent. If you're trying to modify your
    /// inventory, use [`Self::click`] instead
    pub fn menu(&self) -> ContainerResult<Menu> {
        self.map_inventory(|inv| {
            if self.id == 0 {
                *inv.inventory_menu.clone()
            } else {
                *inv.container_menu.clone().unwrap()
            }
        })
    }

    fn map_inventory<R>(&self, f: impl FnOnce(&Inventory) -> R) -> ContainerResult<R> {
        self.client.query_self::<&Inventory, _>(|inv| {
            if inv.id == self.id {
                return Ok(f(inv));
            }
            Err(ContainerError::ContainerClosed)
        })?
    }

    /// Returns the item slots in the container, not including the player's
    /// inventory.
    pub fn contents(&self) -> ContainerResult<Box<[SlotRef]>> {
        Ok(self
            .menu()?
            .content_indices()
            .into_iter()
            .map(|idx| self.slot_ref_for(idx))
            .collect())
    }
    /// Returns the item slots in the container that correspond to the player's
    /// inventory.
    pub fn player_slots(&self) -> ContainerResult<Box<[SlotRef]>> {
        Ok(self
            .menu()?
            .player_slots_range()
            .map(|idx| self.slot_ref_for(idx))
            .collect())
    }

    /// Return the contents of the menu, including the player's inventory.
    ///
    /// If the container is closed, this will return `None`.
    pub fn slots(&self) -> ContainerResult<Box<[SlotRef]>> {
        Ok(self
            .menu()?
            .slot_indices()
            .into_iter()
            .map(|idx| self.slot_ref_for(idx))
            .collect())
    }

    pub fn slot_ref_for(&self, slot: impl Into<usize>) -> SlotRef {
        SlotRef::new(self.clone(), slot.into() as u16)
    }

    /// Returns the title of the container, or an error if the container is not
    /// open.
    ///
    /// ```no_run
    /// # use azalea::prelude::*;
    /// # fn example(bot: &Client) -> eyre::Result<()> {
    /// let inventory = bot.get_inventory()?;
    /// let inventory_title = inventory.title()?.unwrap_or_default().to_string();
    /// // would be true if an unnamed chest is open
    /// assert_eq!(inventory_title, "Chest");
    /// # Ok(())
    /// # }
    /// ```
    pub fn title(&self) -> ContainerResult<Option<FormattedText>> {
        Ok(self
            .map_inventory(|inv| inv.container_menu_title.clone())?
            .map(|t| *t))
    }

    /// Returns the [`MenuKind`] of this container, or `None` if it's the player
    /// inventory.
    ///
    /// This is a shortcut for `self.menu()?.kind()`.
    ///
    /// Also see [`Menu::kind`].
    pub fn kind(&self) -> ContainerResult<Option<MenuKind>> {
        Ok(self.menu()?.kind())
    }

    /// A shortcut for [`Self::click`] with `PickupClick::Left`.
    pub fn left_click(&self, slot: impl Into<usize>) {
        self.click(PickupClick::Left {
            slot: Some(slot.into() as u16),
        });
    }
    /// A shortcut for [`Self::click`] with `QuickMoveClick::Left`.
    pub fn shift_click(&self, slot: impl Into<usize>) {
        self.click(QuickMoveClick::Left {
            slot: slot.into() as u16,
        });
    }
    /// A shortcut for [`Self::click`] with `PickupClick::Right`.
    pub fn right_click(&self, slot: impl Into<usize>) {
        self.click(PickupClick::Right {
            slot: Some(slot.into() as u16),
        });
    }

    /// Simulate a click in the container and send the packet to perform the
    /// action.
    pub fn click(&self, operation: impl Into<ClickOperation>) {
        let operation = operation.into();
        self.client.ecs.write().trigger(ContainerClickEvent {
            entity: self.client.entity,
            window_id: self.id,
            operation,
        });
    }
}

/// A handle to the open container.
///
/// The container will be closed once this is dropped.
#[derive(Deref)]
pub struct ContainerHandle(ContainerHandleRef);

impl Drop for ContainerHandle {
    fn drop(&mut self) {
        self.0.close();
    }
}
impl Debug for ContainerHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ContainerHandle")
            .field("id", &self.id())
            .finish()
    }
}
impl ContainerHandle {
    pub fn new(id: i32, client: Client) -> Self {
        Self(ContainerHandleRef { id, client })
    }

    /// Closes the inventory by dropping the handle.
    pub fn close(self) {
        // implicitly calls drop
    }
}

#[derive(Error, Debug)]
pub enum ContainerError {
    #[error("Tried to access a closed container")]
    ContainerClosed,
    #[error("This slot is out-of-bounds")]
    InvalidSlot,
    #[error(transparent)]
    MissingComponent(#[from] MissingComponentError),
}
pub type ContainerResult<T> = Result<T, ContainerError>;
