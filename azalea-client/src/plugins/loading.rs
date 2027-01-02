use azalea_core::tick::GameTick;
use azalea_entity::{HasClientLoaded, InLoadedChunk, LocalEntity, update_in_loaded_chunk};
use azalea_physics::PhysicsSystems;
use azalea_protocol::packets::game::ServerboundPlayerLoaded;
use bevy_app::{App, Plugin};
use bevy_ecs::prelude::*;

use crate::{mining::MiningSystems, packet::game::SendGamePacketEvent};

pub struct PlayerLoadedPlugin;
impl Plugin for PlayerLoadedPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            GameTick,
            // vanilla runs this on gameMode.tick()
            (player_loaded, player_loaded_packet)
                .chain()
                .after(update_in_loaded_chunk)
                .before(PhysicsSystems)
                .before(MiningSystems)
                .before(crate::movement::send_position),
        );
    }
}

// this component is removed on respawn or disconnect
// (notably, it's not removed on login)

// mojmap interchangeably calls it 'has client loaded' and 'has player loaded',
// i prefer the client one because it makes it clear that the component is only
// present on our own clients

#[allow(clippy::type_complexity)]
pub fn player_loaded(
    mut commands: Commands,
    query: Query<
        (Entity, Option<&DefaultClientLoadedTicks>),
        (
            With<LocalEntity>,
            Without<HasClientLoaded>,
            Without<RemainingClientLoadedTicks>,
            // the vanilla client waits for the chunk mesh to be "compiled" for
            // the renderer (or some other conditions) before sending
            // PlayerLoaded. see LevelLoadTracker.isLevelReady in the decompiled
            // source
            With<InLoadedChunk>,
        ),
    >,
) {
    for (entity, default_ticks) in query.iter() {
        // on my vanilla client, it takes 5-6 ticks to send the client_loaded
        // (after we've joined any world once). with sodium it's 0, but azalea
        // does send a vanilla brand, so we can't just decide that we're
        // impersonating sodium now.... so we have to fake the vanilla client
        // being slow here :>
        commands.entity(entity).insert(RemainingClientLoadedTicks(
            default_ticks.cloned().unwrap_or_default().0,
        ));
    }
}

/// The number of ticks that this client waits before sending
/// [`ServerboundPlayerLoaded`].
///
/// To match vanilla behavior, this defaults to `5`. Though, vanilla varies
/// depending on factors such as hardware, optimization mods, and whether the
/// client has joined a world before in this session.
#[derive(Component, Clone)]
pub struct DefaultClientLoadedTicks(pub usize);
impl Default for DefaultClientLoadedTicks {
    fn default() -> Self {
        Self(5)
    }
}

/// The number of ticks remaining until we send [`ServerboundPlayerLoaded`].
#[derive(Component)]
pub struct RemainingClientLoadedTicks(usize);

pub fn player_loaded_packet(
    mut commands: Commands,
    mut query: Query<(Entity, &mut RemainingClientLoadedTicks)>,
) {
    for (entity, mut client_loaded_delay) in query.iter_mut() {
        if client_loaded_delay.0 == 0 {
            commands.trigger(SendGamePacketEvent::new(entity, ServerboundPlayerLoaded));
            commands
                .entity(entity)
                .insert(HasClientLoaded)
                .remove::<RemainingClientLoadedTicks>();
        } else {
            client_loaded_delay.0 -= 1;
        }
    }
}
