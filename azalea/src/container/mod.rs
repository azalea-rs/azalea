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

use crate::{
    Client,
    client_impl::error::AzaleaResult,
    container::{
        crafting::{CraftingError, CraftingHandle},
        player::{PlayerInventoryHandle, PlayerInventoryHandleRef},
    },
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
    /// # use azalea::{prelude::*, registry::builtin::BlockKind};
    /// # async fn example(mut bot: azalea::Client) -> azalea::error::AzaleaResult<()> {
    /// let target_pos = bot
    ///     .world()?
    ///     .read()
    ///     .find_block(bot.position()?, &BlockKind::Chest.into());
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
    ) -> AzaleaResult<Option<handle::ContainerHandle>> {
        self.open_container_at_with_timeout_ticks(pos, Some(20 * 5))
            .await
    }
    /// Try to open a crafting table at the given position.
    ///
    /// Returns `None` if opening the container failed, or if it wasn't a
    /// crafting table.
    ///
    /// See [`Self::open_container_at`] for more info.
    pub async fn open_crafting_table_at(
        &self,
        pos: BlockPos,
    ) -> AzaleaResult<Option<CraftingHandle>> {
        let Some(container) = self.open_container_at(pos).await? else {
            return Ok(None);
        };
        let Ok(Some(MenuKind::Crafting)) = container.kind() else {
            return Ok(None);
        };
        Ok(Some(CraftingHandle::from(container)))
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
    ) -> AzaleaResult<Option<handle::ContainerHandle>> {
        let mut ticks = self.get_tick_broadcaster();
        // wait until it's not air (up to 10 ticks)
        for _ in 0..10 {
            let block = self
                .world()?
                .read()
                .get_block_state(pos)
                .unwrap_or_default();
            if !block.is_collision_shape_empty() {
                break;
            }
            let _ = ticks.recv().await;
        }

        self.ecs
            .write()
            .entity_mut(self.entity)
            .insert(WaitingForInventoryOpen);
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
    ) -> AzaleaResult<Option<CraftingHandle>> {
        let Some(container) = self
            .open_container_at_with_timeout_ticks(pos, timeout_ticks)
            .await?
        else {
            return Ok(None);
        };
        let Ok(Some(MenuKind::Crafting)) = container.kind() else {
            return Ok(None);
        };
        Ok(Some(CraftingHandle::from(container)))
    }

    /// Wait until a container is open, up to the specified number of ticks.
    ///
    /// Returns `None` if the container was immediately opened and closed, or if
    /// the timeout expired.
    ///
    /// If `timeout_ticks` is None, there will be no timeout.
    pub async fn wait_for_container_open(
        &self,
        timeout_ticks: Option<usize>,
    ) -> AzaleaResult<Option<handle::ContainerHandle>> {
        let mut ticks = self.get_tick_broadcaster();
        let mut elapsed_ticks = 0;
        while ticks.recv().await.is_ok() {
            let ecs = self.ecs.read();
            if ecs.get::<WaitingForInventoryOpen>(self.entity).is_none() {
                break;
            }

            elapsed_ticks += 1;
            if let Some(timeout_ticks) = timeout_ticks
                && elapsed_ticks >= timeout_ticks
            {
                return Ok(None);
            }
        }

        let inventory_id = self.component::<Inventory>()?.id;
        if inventory_id == 0 {
            Ok(None)
        } else {
            Ok(Some(handle::ContainerHandle::new(
                inventory_id,
                self.clone(),
            )))
        }
    }

    /// Open the player's inventory.
    ///
    /// This will return None if another container is open.
    ///
    /// Note that this will send a packet to the server once it's dropped. Also,
    /// due to how it's implemented, you could call this function multiple times
    /// while another inventory handle already exists (but you shouldn't).
    ///
    /// If you just want to get the items in the player's inventory without
    /// sending any packets, use [`Client::menu`], [`Menu::player_slots_range`],
    /// and [`Menu::slots`].
    pub fn open_inventory(&self) -> AzaleaResult<Option<PlayerInventoryHandle>> {
        let inventory = self.component::<Inventory>()?;
        Ok(if inventory.id == 0 {
            Some(PlayerInventoryHandle::from(handle::ContainerHandle::new(
                0,
                self.clone(),
            )))
        } else {
            None
        })
    }

    /// Craft something in the player's inventory crafting grid based on its
    /// vanilla recipe.
    ///
    /// This will error if we already have another container open.
    ///
    /// Also see [`Self::open_inventory`] and
    /// [`PlayerInventoryHandleRef::craft`].
    pub async fn craft_2x2(
        &self,
        result: impl Into<HolderSet<ItemKind>>,
    ) -> AzaleaResult<Result<(), CraftingError>> {
        let Some(inv) = self.open_inventory()? else {
            return Ok(Err(CraftingError::NotACraftingMenu));
        };
        Ok(inv.craft(result).await)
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
    pub fn get_inventory(&self) -> AzaleaResult<PlayerInventoryHandleRef> {
        Ok(PlayerInventoryHandleRef(handle::ContainerHandleRef::new(
            self.component::<Inventory>()?.id,
            self.clone(),
        )))
    }

    /// Get the item in the bot's hotbar that is currently being held in its
    /// main hand.
    pub fn get_held_item(&self) -> AzaleaResult<ItemStack> {
        Ok(self.component::<Inventory>()?.held_item().clone())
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

// TODO: when we remove these, strip all the `handle::`s from the usages
// elsewhere in this file
#[doc(hidden)]
#[deprecated = "moved to `handle::ContainerHandle`."]
pub type ContainerHandle = handle::ContainerHandle;
#[doc(hidden)]
#[deprecated = "moved to `handle::ContainerHandleRef`."]
pub type ContainerHandleRef = handle::ContainerHandleRef;
