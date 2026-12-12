// login packets aren't actually handled here because compression/encryption
// would make packet handling a lot messier

mod events;

use azalea_protocol::packets::{
    ConnectionProtocol,
    login::{
        ClientboundApplyOptions, ClientboundCookieRequest, ClientboundCustomQuery, ClientboundKey,
        ClientboundLoginDisconnect, ClientboundLoginFinished, ClientboundLoginPacket,
        ClientboundSetupCompression, ServerboundLoginAcknowledged, ServerboundOptionsApplied,
    },
};
use bevy_ecs::prelude::*;
pub use events::*;
use tracing::{debug, error, warn};

use super::as_system;
use crate::{
    InConfigState, account::Account, connection::RawConnection, cookies::RequestCookieEvent,
    disconnect::DisconnectEvent, packet::declare_packet_handlers, player::GameProfileComponent,
};

pub fn process_packet(ecs: &mut World, player: Entity, packet: &ClientboundLoginPacket) {
    let mut handler = LoginPacketHandler { player, ecs };

    declare_packet_handlers!(
        ClientboundLoginPacket,
        packet,
        handler,
        [
            key,
            login_disconnect,
            login_finished,
            setup_compression,
            custom_query,
            cookie_request,
            apply_options,
        ]
    );
}

/// A marker component for local players that are currently in the
/// `login` state.
#[derive(Clone, Component, Debug)]
pub struct InLoginState;

pub struct LoginPacketHandler<'a> {
    pub ecs: &'a mut World,
    pub player: Entity,
}
impl LoginPacketHandler<'_> {
    pub fn key(&mut self, p: &ClientboundKey) {
        debug!("Got encryption request {p:?}");

        as_system::<(Commands, Query<&Account>)>(self.ecs, |(mut commands, query)| {
            let Ok(account) = query.get(self.player) else {
                error!(
                    "Expected Account component to be present on player when receiving hello packet."
                );
                return;
            };
            commands.trigger(ReceiveKeyEvent {
                entity: self.player,
                account: account.clone(),
                packet: p.clone(),
            });
        });
    }
    pub fn login_disconnect(&mut self, p: &ClientboundLoginDisconnect) {
        debug!("Got disconnect {:?}", p);

        as_system::<MessageWriter<_>>(self.ecs, |mut events| {
            events.write(DisconnectEvent {
                entity: self.player,
                reason: Some(p.reason.clone()),
            });
        });
    }
    pub fn login_finished(&mut self, p: &ClientboundLoginFinished) {
        debug!(
            "Got profile {:?}. login is finished and we're now switching to the config state",
            p.game_profile
        );

        as_system::<(Commands, Query<&mut RawConnection>)>(
            self.ecs,
            |(mut commands, mut query)| {
                commands.trigger(SendLoginPacketEvent::new(
                    self.player,
                    ServerboundLoginAcknowledged,
                ));

                commands
                    .entity(self.player)
                    .remove::<InLoginState>()
                    .insert(InConfigState)
                    .insert(GameProfileComponent(p.game_profile.clone()));

                let mut conn = query
                    .get_mut(self.player)
                    .expect("RawConnection component should be present when receiving packets");
                conn.state = ConnectionProtocol::Configuration;
            },
        );
    }
    pub fn setup_compression(&mut self, p: &ClientboundSetupCompression) {
        debug!("Got compression request {p:?}");

        as_system::<Query<&mut RawConnection>>(self.ecs, |mut query| {
            let mut conn = query
                .get_mut(self.player)
                .expect("RawConnection component should be present when receiving packets");
            if let Some(net_conn) = &mut conn.net_conn() {
                net_conn.set_compression_threshold(Some(p.compression_threshold as u32));
            }
        })
    }
    pub fn custom_query(&mut self, p: &ClientboundCustomQuery) {
        debug!("Got custom query {p:?}");

        as_system::<MessageWriter<ReceiveCustomQueryEvent>>(self.ecs, |mut events| {
            events.write(ReceiveCustomQueryEvent {
                entity: self.player,
                packet: p.clone(),
                disabled: false,
            });
        });
    }
    pub fn cookie_request(&mut self, p: &ClientboundCookieRequest) {
        debug!("Got cookie request packet {p:?}");
        as_system::<Commands>(self.ecs, |mut commands| {
            commands.trigger(RequestCookieEvent {
                entity: self.player,
                key: p.key.clone(),
            });
        });
    }
    pub fn apply_options(&mut self, p: &ClientboundApplyOptions) {
        debug!("Got apply options packet {p:?}");

        as_system::<Query<&mut RawConnection>>(self.ecs, |mut query| {
            let mut conn = query
                .get_mut(self.player)
                .expect("RawConnection component should be present when receiving packets");
            let pending_opts = conn.pending_opts.clone();
            if let Some(net_conn) = conn.net_conn() {
                // we reply immediately before setting the options
                if let Err(e) = net_conn.write(Default::default(), ServerboundOptionsApplied) {
                    warn!(
                        "connection seemingly closed while handling ClientboundApplyOptions: {e}"
                    );
                    return;
                };

                if p.options.compression {
                    net_conn.set_compression_threshold(pending_opts.compression_threshold);
                }
                if p.options.encryption {
                    let Some((session_keys, iv_seeds)) = pending_opts.encryption.as_deref() else {
                        warn!("secret key not initialized");
                        return;
                    };
                    net_conn.set_encryption_key(session_keys, iv_seeds);
                }
            }
        })
    }
}
