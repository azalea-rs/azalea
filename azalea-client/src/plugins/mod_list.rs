use azalea_protocol::packets::game::{ServerboundCustomPayload, s_custom_payload::ModListPayload};
use bevy_app::prelude::*;
use bevy_ecs::prelude::*;

use super::packet::config::SendConfigPacketEvent;
use crate::{
    brand::send_brand, client_information::send_client_information, packet::login::InLoginState,
};

/// Send [`ModListPayload`] on join.
pub struct ModListPlugin;
impl Plugin for ModListPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            send_mod_list
                .after(send_brand)
                .before(send_client_information),
        );
    }
}

pub fn send_mod_list(mut commands: Commands, mut removed: RemovedComponents<InLoginState>) {
    for entity in removed.read() {
        commands.trigger(SendConfigPacketEvent::new(
            entity,
            ServerboundCustomPayload::from(ModListPayload::default()),
        ));
    }
}
