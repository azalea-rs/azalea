use azalea_client::test_utils::prelude::*;
use azalea_core::{entity_id::MinecraftEntityId, position::ChunkPos};
use azalea_entity::{Dead, EntityDataItem, EntityDataValue, EntityMetadataItems, metadata::Health};
use azalea_protocol::packets::{ConnectionProtocol, game::ClientboundSetEntityData};
use azalea_registry::builtin::EntityKind;
use tracing::Level;

fn set_health_packet(entity_id: i32, value: f32) -> ClientboundSetEntityData {
    ClientboundSetEntityData {
        id: MinecraftEntityId(entity_id),
        packed_items: EntityMetadataItems(vec![EntityDataItem {
            index: 9,
            value: EntityDataValue::Float(value),
        }]),
    }
}

#[test]
fn test_move_despawned_entity() {
    let _lock = init_with_level(Level::ERROR); // a warning is expected here

    let mut simulation = Simulation::new(ConnectionProtocol::Game);
    simulation.receive_packet(default_login_packet());

    simulation.receive_packet(make_basic_empty_chunk(ChunkPos::new(0, 0), (384 + 64) / 16));
    simulation.tick();

    simulation.receive_packet(make_basic_add_entity(EntityKind::Cow, 123, (0.5, 64., 0.5)));
    simulation.update();
    let entity = simulation
        .entity_id_by_minecraft_id(MinecraftEntityId(123))
        .unwrap();

    simulation.receive_packet(set_health_packet(123, 1.));
    simulation.update();
    assert_eq!(*simulation.entity_component::<Health>(entity), 1.);
    assert!(!simulation.entity_has_component::<Dead>(entity));

    simulation.receive_packet(set_health_packet(123, 0.));
    simulation.update();
    assert_eq!(*simulation.entity_component::<Health>(entity), 0.);
    assert!(simulation.entity_has_component::<Dead>(entity));

    // entity should no longer be dead if its health goes back up
    simulation.receive_packet(set_health_packet(123, 0.1));
    simulation.update();
    assert_eq!(*simulation.entity_component::<Health>(entity), 0.1);
    assert!(!simulation.entity_has_component::<Dead>(entity));
}
