use bevy_app::{PluginGroup, PluginGroupBuilder};

pub mod attack;
pub mod block_update;
pub mod brand;
#[cfg(feature = "online-mode")]
pub mod chat_signing;
pub mod chunks;
pub mod client_chat;
pub mod client_information;
pub mod client_inventory;
pub mod connection;
pub mod cookies;
pub mod disconnect;
pub mod interact;
pub mod join;
pub mod loading;
pub mod logging;
pub mod login;
pub mod mining;
pub mod mod_list;
pub mod movement;
pub mod packet;
pub mod pong;
pub mod respawn;
pub mod task_pool;
pub mod tick_counter;
pub mod tick_end;

/// This plugin group will add all the default plugins necessary for Azalea to
/// work.
pub struct DefaultPlugins;

impl PluginGroup for DefaultPlugins {
    fn build(self) -> PluginGroupBuilder {
        #[allow(unused_mut)]
        let mut group = PluginGroupBuilder::start::<Self>();

        // add this one first to ensure that logging during plugin builds works
        #[cfg(feature = "log")]
        {
            group = group.add(crate::logging::LogPlugin::default());
        }

        group = group
            .add(crate::client::AmbiguityLoggerPlugin)
            .add(bevy_time::TimePlugin)
            .add(packet::PacketPlugin)
            .add(crate::client::AzaleaPlugin)
            .add(azalea_entity::EntityPlugin)
            .add(azalea_physics::PhysicsPlugin)
            .add(task_pool::TaskPoolPlugin::default())
            .add(client_inventory::InventoryPlugin)
            .add(client_chat::ChatPlugin)
            .add(disconnect::DisconnectPlugin)
            .add(movement::MovementPlugin)
            .add(interact::InteractPlugin)
            .add(respawn::RespawnPlugin)
            .add(mining::MiningPlugin)
            .add(attack::AttackPlugin)
            .add(chunks::ChunksPlugin)
            .add(block_update::BlockUpdatePlugin)
            .add(tick_end::TickEndPlugin)
            .add(loading::PlayerLoadedPlugin)
            .add(brand::BrandPlugin)
            .add(mod_list::ModListPlugin)
            .add(client_information::ClientInformationPlugin)
            .add(tick_counter::TickCounterPlugin)
            .add(pong::PongPlugin)
            .add(connection::ConnectionPlugin)
            .add(login::LoginPlugin)
            .add(join::JoinPlugin)
            .add(cookies::CookiesPlugin);
        #[cfg(feature = "online-mode")]
        {
            group = group.add(chat_signing::ChatSigningPlugin);
        }
        group
    }
}
