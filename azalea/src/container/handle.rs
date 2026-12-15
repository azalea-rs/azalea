use std::{
    fmt::{self, Debug},
    mem::ManuallyDrop,
    ptr,
};

use azalea_chat::FormattedText;
use azalea_client::client_inventory::{CloseContainerEvent, ContainerClickEvent};
use azalea_entity::inventory::Inventory;
use azalea_inventory::{Menu, operations::ClickOperation};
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

    /// Tell the server that we're closing this container.
    ///
    /// This should only be used if you're directly using
    /// [`ContainerHandleRef`], as wrapper types like [`ContainerHandle`]
    /// will typically call this for you.
    pub fn send_close(&self) {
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
            if inv.id != self.id {
                return Err(ContainerError::ContainerClosed);
            }
            Ok(f(inv))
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
        self.click(ClickOperation::left_click(slot));
    }
    /// A shortcut for [`Self::click`] with `PickupClick::Right`.
    pub fn right_click(&self, slot: impl Into<usize>) {
        self.click(ClickOperation::right_click(slot));
    }
    /// A shortcut for [`Self::click`] with `QuickMoveClick::Left`.
    pub fn shift_click(&self, slot: impl Into<usize>) {
        self.click(ClickOperation::shift_click(slot));
    }

    /// Simulate a click in the container and send the packet to perform the
    /// action.
    pub fn click(&self, operation: impl Into<ClickOperation>) {
        // this event does all that
        self.client.ecs.write().trigger(ContainerClickEvent {
            entity: self.client.entity,
            window_id: self.id,
            operation: operation.into(),
        });
    }

    /// Wait the given number of ticks until the container's [`Menu`] changes.
    ///
    /// The menu is considered to be different if the `Menu` is not equal (as
    /// in, `PartialEq`) to the Menu when the function was originally called.
    ///
    /// Returns `Ok(None)` on timeout, or `Ok(Some(()))` on success.
    ///
    /// If `timeout_ticks` is `None`, then we're allowed to wait forever.
    ///
    /// Also see [`Self::wait_for_change`].
    pub async fn wait_for_change_with_timeout_ticks(
        &self,
        timeout_ticks: Option<usize>,
    ) -> Result<Option<()>, ContainerError> {
        let menu = self.menu()?;
        let mut ticks_waited = 0;
        let mut wait = self.client.get_tick_broadcaster();

        loop {
            if Some(ticks_waited) == timeout_ticks {
                return Ok(None);
            }

            let _ = wait.recv().await;

            if self.client.menu()? != menu {
                return Ok(Some(()));
            }

            ticks_waited += 1;
        }
    }

    /// Wait until the container's [`Menu`] changes, up to 200 ticks (10
    /// seconds).
    ///
    /// See [`Self::wait_for_change_with_timeout_ticks`] for details.
    pub async fn wait_for_change(&self) -> Result<Option<()>, ContainerError> {
        self.wait_for_change_with_timeout_ticks(Some(20 * 10)).await
    }
}

/// A handle to the open container.
///
/// The container will be closed once this is dropped.
#[derive(Deref)]
pub struct ContainerHandle(ContainerHandleRef);

impl Drop for ContainerHandle {
    fn drop(&mut self) {
        self.0.send_close();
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

    pub fn get_ref_without_closing(self) -> ContainerHandleRef {
        let handle = ManuallyDrop::new(self);
        // https://stackoverflow.com/questions/68444150/how-do-i-destructure-an-object-without-dropping-it
        unsafe { ptr::read(&handle.0) }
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
