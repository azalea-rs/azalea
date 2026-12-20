use azalea_client::test_utils::prelude::*;
use azalea_core::{
    entity_id::MinecraftEntityId,
    position::{ChunkPos, Vec3},
};
use azalea_entity::{EntityKindComponent, Position, metadata::Player};
use azalea_protocol::packets::{ConnectionProtocol, game::ClientboundRemoveEntities};
use azalea_registry::builtin::EntityKind;
use bevy_ecs::query::Without;
use tracing::Level;

#[test]
fn test_move_despawned_entity() {
    let _lock = init_with_level(Level::ERROR); // a warning is expected here

    let mut simulation = Simulation::new(ConnectionProtocol::Game);
    simulation.receive_packet(default_login_packet());

    simulation.receive_packet(make_basic_empty_chunk(ChunkPos::new(0, 0), (384 + 64) / 16));
    simulation.tick();

    // spawn a cow, immediately despawn it, and then spawn another entity with
    // the same id
    simulation.receive_packet(make_basic_add_entity(EntityKind::Cow, 123, (0.5, 64., 0.5)));
    simulation.receive_packet(ClientboundRemoveEntities {
        entity_ids: vec![MinecraftEntityId(123)],
    });
    simulation.receive_packet(make_basic_add_entity(EntityKind::Pig, 123, (0.5, 65., 0.5)));

    simulation.update();

    // make sure only the last entity is present

    let mut mobs_in_world_query = simulation
        .app
        .world_mut()
        .query_filtered::<(&EntityKindComponent, &Position), Without<Player>>();
    let mut iter = mobs_in_world_query.iter(simulation.app.world());
    assert_eq!(iter.clone().count(), 1, "an entity should've been spawned");
    let (kind, pos) = iter.next().unwrap();
    assert_eq!(kind.0, EntityKind::Pig);
    assert_eq!(**pos, Vec3::new(0.5, 65., 0.5));
}
