pub mod crafting;
pub mod handle;
pub mod player;
pub mod slot_ref;

use std::fmt::Debug;

use azalea_client::packet::game::ReceiveGamePacketEvent;
use azalea_core::position::BlockPos;
use azalea_entity::inventory::Inventory;
use azalea_physics::collision::BlockWithShape;
use azalea_protocol::packets::game::ClientboundGamePacket;
use azalea_registry::{
    HolderSet,
    builtin::{ItemKind, MenuKind},
    item::ItemStack,
};
use bevy_app::{App, Plugin, Update};
use bevy_ecs::{component::Component, prelude::MessageReader, system::Commands};
use thiserror::Error;

use crate::{
    Client,
    client_impl::error::AzaleaResult,
    container::{
        crafting::{CraftingError, CraftingHandle, CraftingHandleRef},
        handle::{ContainerError, ContainerResult, TransferItemsError},
        player::PlayerInventoryHandle,
    },
    error::MissingComponentError,
};

pub struct ContainerPlugin;
impl Plugin for ContainerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, handle_menu_opened_event);
    }
}

impl Client {
    /// Try to open a container in the world, like a chest.
    ///
    /// Use [`Client::open_inventory`] to open your own inventory.
    ///
    /// This function times out after 5 seconds (100 ticks). Use
    /// [`Self::open_container_at_with_timeout_ticks`] if you would like to
    /// configure this.
    ///
    /// If you're opening a crafting table, you should use
    /// [`Self::open_crafting_table_at`] instead.
    ///
    /// ```
    /// # use azalea::prelude::*;
    /// # async fn example(mut bot: azalea::Client) -> Result<(), azalea::container::OpenContainerError> {
    /// let target_pos = bot
    ///     .world()?
    ///     .read()
    ///     .find_block(bot.position()?, BlockKind::Chest);
    /// let Some(target_pos) = target_pos else {
    ///     bot.chat("no chest found");
    ///     return Ok(());
    /// };
    /// let container = bot.open_container_at(target_pos).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn open_container_at(
        &self,
        pos: BlockPos,
    ) -> Result<handle::ContainerHandle, OpenContainerError> {
        self.open_container_at_with_timeout_ticks(pos, Some(20 * 5))
            .await
    }
    /// Try to open a crafting table at the given position.
    ///
    /// Returns `None` if opening the container failed, or if it wasn't a
    /// crafting table.
    ///
    /// See [`Self::open_container_at`] for more info.
    pub async fn open_crafting_table_at(&self, pos: BlockPos) -> ContainerResult<CraftingHandle> {
        let container = self.open_container_at(pos).await?;
        let menu_kind = container.kind()?;
        let expected_menu_kind = Some(MenuKind::Crafting);
        if menu_kind != expected_menu_kind {
            return Err(OpenContainerError::WrongContainer {
                got: menu_kind,
                expected: expected_menu_kind,
            }
            .into());
        };
        Ok(CraftingHandle::from(container))
    }

    /// Open a container in the world, or time out after a specified amount of
    /// ticks.
    ///
    /// See [`Self::open_container_at`] for more information. That function
    /// defaults to a timeout of 5 seconds (100 ticks), which is usually good
    /// enough. However to detect failures faster or to account for server
    /// lag, you may find it useful to adjust the timeout to a different
    /// value.
    ///
    /// The timeout is measured in game ticks (on the client, not the server),
    /// i.e. 1/20th of a second.
    pub async fn open_container_at_with_timeout_ticks(
        &self,
        pos: BlockPos,
        timeout_ticks: Option<usize>,
    ) -> Result<handle::ContainerHandle, OpenContainerError> {
        let mut ticks = self.get_tick_broadcaster();
        // wait until it's not air (up to 10 ticks)
        for _ in 0..10 {
            // also, make sure that we wait a tick (so any previous open
            // containers should be properly closed by now)
            let _ = ticks.recv().await;

            let block = self
                .world()?
                .read()
                .get_block_state(pos)
                .unwrap_or_default();
            if !block.is_collision_shape_empty() {
                break;
            }
        }

        self.block_interact(pos);

        self.wait_for_container_open(timeout_ticks).await
    }
    /// Open a crafting table in the world, or time out after a specified amount
    /// of ticks.
    ///
    /// See [`Self::open_container_at_with_timeout_ticks`] and
    /// [`Self::open_crafting_table_at`].
    pub async fn open_crafting_table_at_with_timeout_ticks(
        &self,
        pos: BlockPos,
        timeout_ticks: Option<usize>,
    ) -> ContainerResult<CraftingHandle> {
        let container = self
            .open_container_at_with_timeout_ticks(pos, timeout_ticks)
            .await?;
        let menu_kind = container.kind()?;
        let expected_menu_kind = Some(MenuKind::Crafting);
        if menu_kind != expected_menu_kind {
            return Err(OpenContainerError::WrongContainer {
                got: menu_kind,
                expected: expected_menu_kind,
            }
            .into());
        }
        Ok(CraftingHandle::from(container))
    }

    /// Wait until a container is open, up to the specified number of ticks.
    ///
    /// If `timeout_ticks` is None, there will be no timeout.
    pub async fn wait_for_container_open(
        &self,
        timeout_ticks: Option<usize>,
    ) -> Result<handle::ContainerHandle, OpenContainerError> {
        self.ecs
            .write()
            .entity_mut(self.entity)
            .insert(WaitingForInventoryOpen);

        let mut ticks = self.get_tick_broadcaster();
        let mut elapsed_ticks = 0;
        while ticks.recv().await.is_ok() {
            if Some(elapsed_ticks) == timeout_ticks {
                return Err(OpenContainerError::Timeout);
            }

            let ecs = self.ecs.read();
            if ecs.get::<WaitingForInventoryOpen>(self.entity).is_none() {
                break;
            }

            elapsed_ticks += 1;
        }

        let inventory_id = self.component::<Inventory>()?.id;
        if inventory_id == 0 {
            Err(OpenContainerError::InventoryOpen)
        } else {
            Ok(handle::ContainerHandle::new(inventory_id, self.clone()))
        }
    }

    /// Open the player's inventory.
    ///
    /// This will return [`OpenContainerError::WrongContainer`] if another
    /// container is open.
    ///
    /// Note that this will send a packet to the server once it's dropped. Also,
    /// due to how it's implemented, you could call this function multiple times
    /// while another inventory handle already exists (but you shouldn't).
    ///
    /// If you just want to get the items in the player's inventory without
    /// sending any packets, use [`Client::menu`], [`Menu::player_slots_range`],
    /// and [`Menu::slots`].
    ///
    /// [`Menu::player_slots_range`]: azalea_inventory::Menu::player_slots_range
    /// [`Menu::slots`]: azalea_inventory::Menu::slots
    pub fn open_inventory(&self) -> Result<PlayerInventoryHandle, OpenContainerError> {
        let inventory = self.component::<Inventory>()?;
        if inventory.id == 0 {
            Ok(PlayerInventoryHandle::from(handle::ContainerHandle::new(
                0,
                self.clone(),
            )))
        } else {
            Err(OpenContainerError::WrongContainer {
                got: inventory.menu().kind(),
                expected: None,
            })
        }
    }

    /// Get our current container, and treat it as if it were a crafting table.
    ///
    /// This function will return a [`OpenContainerError::WrongContainer`] if
    /// the container isn't the player's inventory or a crafting table.
    pub fn get_container_as_crafting_table(&self) -> Result<CraftingHandleRef, ContainerError> {
        let container = self.get_container()?;
        // this should not be able to error when running synchronously
        let kind = container.kind().unwrap_or_default();

        if !matches!(kind, None | Some(MenuKind::Crafting)) {
            return Err(OpenContainerError::WrongContainer {
                got: kind,
                expected: Some(MenuKind::Crafting),
            }
            .into());
        }

        Ok(CraftingHandleRef(container))
    }

    /// Craft something in the player's inventory crafting grid based on its
    /// vanilla recipe.
    ///
    /// This will error if we already have another container open.
    ///
    /// Also see [`Self::open_inventory`] and
    /// [`PlayerInventoryHandleRef::craft`].
    ///
    /// [`PlayerInventoryHandleRef::craft`]: crate::container::player::PlayerInventoryHandleRef::craft
    pub async fn craft_2x2(
        &self,
        result: impl Into<HolderSet<ItemKind>>,
    ) -> Result<ItemStack, CraftingError> {
        let inv = self.open_inventory().map_err(ContainerError::from)?;
        inv.craft(result).await
    }

    /// Returns a [`ContainerHandleRef`] to the client's currently open
    /// container, or their inventory.
    ///
    /// This will not send a packet to close the container when it's dropped,
    /// which may cause anticheat compatibility issues if you modify your
    /// inventory without closing it afterwards.
    ///
    /// To simulate opening your own inventory (like pressing 'e') in a way that
    /// won't trigger anticheats, use [`Client::open_inventory`].
    ///
    /// To open a container in the world, use [`Client::open_container_at`].
    pub fn get_container(&self) -> AzaleaResult<handle::ContainerHandleRef> {
        Ok(handle::ContainerHandleRef::new(
            self.component::<Inventory>()?.id,
            self.clone(),
        ))
    }
    #[doc(hidden)]
    #[deprecated = "renamed to `get_container`"]
    pub fn get_inventory(&self) -> AzaleaResult<handle::ContainerHandleRef> {
        self.get_container()
    }

    /// Get the item in the bot's hotbar that is currently being held in its
    /// main hand.
    pub fn get_held_item(&self) -> AzaleaResult<ItemStack> {
        Ok(self.component::<Inventory>()?.held_item().clone())
    }

    /// Returns all 9 [`ItemStack`]s in the client's hotbar.
    pub fn hotbar(&self) -> AzaleaResult<[ItemStack; 9]> {
        let menu = self.menu()?;
        let r = menu.slots()[menu.hotbar_slots_range()].to_vec();
        // this should definitely always pass, otherwise it's an azalea bug
        Ok(r.try_into().expect("the hotbar should always have 9 slots"))
    }

    /// Move the specified item into our hotbar and make sure that the bot is
    /// holding it.
    ///
    /// The newly held [`ItemStack`] is returned. If the item isn't present,
    /// [`TransferItemsError::MissingItems`] is returned.
    ///
    /// This function will search container slots if a container is open.
    pub fn hold(
        &self,
        allowed: impl Into<HolderSet<ItemKind>>,
    ) -> Result<ItemStack, TransferItemsError> {
        let allowed = allowed.into();
        let tags = &self.tags()?;

        // check if we're already holding it
        let current_held_item = self.get_held_item()?;
        if let Some(item) = current_held_item.as_present()
            && allowed.contains(item.kind, tags)
        {
            return Ok(current_held_item);
        }

        // if we're not in a menu, try changing our hotbar slot to the item
        if self.menu()?.kind().is_none() {
            // check if it's in our hotbar
            for (idx, item) in self.hotbar()?.into_iter().enumerate() {
                if allowed.contains(item.kind(), tags) {
                    self.set_selected_hotbar_slot(idx as u8);
                    return Ok(item);
                }
            }
        }

        // otherwise, search our inventory and swap the item into our hotbar
        // slot
        let hotbar_idx = self.selected_hotbar_slot()?;
        let item = if let Ok(inventory) = self.open_inventory() {
            inventory.put_item_in_hotbar_slot(allowed, hotbar_idx)?
        } else {
            let container = self.get_container()?;
            container.put_item_in_hotbar_slot(allowed, hotbar_idx)?
        };

        Ok(item)
    }
}

#[derive(Component, Debug)]
pub struct WaitingForInventoryOpen;

pub fn handle_menu_opened_event(
    mut commands: Commands,
    mut events: MessageReader<ReceiveGamePacketEvent>,
) {
    for event in events.read() {
        if let ClientboundGamePacket::ContainerSetContent { .. } = event.packet.as_ref() {
            commands
                .entity(event.entity)
                .remove::<WaitingForInventoryOpen>();
        }
    }
}

#[derive(Error, Debug)]
pub enum OpenContainerError {
    #[error("Container took too long to open")]
    Timeout,
    #[error("Unexpected menu type for container. Got {got:?} but expected {expected:?}")]
    WrongContainer {
        got: Option<MenuKind>,
        expected: Option<MenuKind>,
    },
    #[error("Couldn't open the container because the player's inventory is open")]
    InventoryOpen,
    #[error(transparent)]
    MissingComponent(#[from] MissingComponentError),
}

// TODO: when we remove these, strip all the `handle::`s from the usages
// elsewhere in this file
#[doc(hidden)]
#[deprecated = "moved to `handle::ContainerHandle`."]
pub type ContainerHandle = handle::ContainerHandle;
#[doc(hidden)]
#[deprecated = "moved to `handle::ContainerHandleRef`."]
pub type ContainerHandleRef = handle::ContainerHandleRef;
