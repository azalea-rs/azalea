use std::{any, collections::VecDeque, fmt::Debug, sync::Arc};

use azalea_auth::game_profile::GameProfile;
use azalea_block::BlockState;
use azalea_buf::AzBuf;
use azalea_codec::Codec;
use azalea_core::{
    delta::LpVec3,
    entity_id::MinecraftEntityId,
    game_type::{GameMode, OptionalGameType},
    identifier::Identifier,
    position::{BlockPos, ChunkPos, Vec3},
    tick::GameTick,
};
use azalea_entity::{indexing::EntityIdIndex, metadata::PlayerMetadataBundle};
use azalea_protocol::{
    common::{client_information::ClientInformation, player_spawn_info::CommonPlayerSpawnInfo},
    packets::{
        ConnectionProtocol, Packet, ProtocolPacket,
        config::{
            ClientboundConfigPacket, ClientboundFinishConfiguration, ClientboundRegistryData,
        },
        game::{
            ClientboundAddEntity, ClientboundGamePacket, ClientboundLevelChunkWithLight,
            ClientboundLogin, ClientboundPing, ClientboundRespawn, ServerboundGamePacket,
            c_level_chunk_with_light::ClientboundLevelChunkPacketData,
            c_light_update::ClientboundLightUpdatePacketData,
        },
    },
};
use azalea_registry::{
    builtin::EntityKind,
    data::DimensionKind,
    holder::{Registries, dimension_type::DimensionKindElement},
};
use azalea_world::{Chunk, Section, World, biome_id::BiomeId, palette::PalettedContainer};
use bevy_app::App;
use bevy_ecs::{
    component::Mutable,
    prelude::*,
    query::{QueryData, QueryItem},
    schedule::SingleThreadedExecutor,
};
use parking_lot::{Mutex, RwLock};
use simdnbt::owned::NbtCompound;
use uuid::Uuid;

use crate::{
    InConfigState, LocalPlayerBundle, connection::RawConnection, disconnect::DisconnectEvent,
    loading::DefaultClientLoadedTicks, local_player::WorldHolder,
    packet::game::SendGamePacketEvent, player::GameProfileComponent,
};

/// A way to simulate a client in a server, used for some internal tests.
pub struct Simulation {
    pub app: App,
    pub entity: Entity,

    // the runtime needs to be kept around for the tasks to be considered alive
    pub rt: tokio::runtime::Runtime,
}

impl Simulation {
    pub fn new(conn_protocol: ConnectionProtocol) -> Self {
        let mut app = create_simulation_app();

        let mut entity = app.world_mut().spawn_empty();
        let (player, rt) =
            create_local_player_bundle(entity.id(), ConnectionProtocol::Configuration);
        entity.insert((player, ClientInformation::default()));

        let entity = entity.id();

        tick_app(&mut app);

        // start in the config state
        app.world_mut().entity_mut(entity).insert((
            InConfigState,
            GameProfileComponent(GameProfile::new(Uuid::from_u128(1234), "azalea".to_owned())),
            // easier to test this way
            DefaultClientLoadedTicks(0),
        ));
        tick_app(&mut app);

        let mut simulation = Self { app, entity, rt };

        #[allow(clippy::single_match)]
        match conn_protocol {
            ConnectionProtocol::Configuration => {}
            ConnectionProtocol::Game => {
                receive_default_registries(&mut simulation);
                simulation.receive_packet(ClientboundFinishConfiguration);
                simulation.tick();
            }
            _ => unimplemented!("unsupported ConnectionProtocol {conn_protocol:?}"),
        }

        simulation
    }

    pub fn receive_packet<P: ProtocolPacket + Debug>(&mut self, packet: impl Packet<P>) {
        let buf = self.with_registries(|registries| {
            azalea_protocol::write::serialize_packet(registries.into(), &packet.into_variant())
                .unwrap()
        });
        self.receive_packet_bytes(buf);
    }
    pub fn receive_packet_bytes(&mut self, buf: Box<[u8]>) {
        self.with_component_mut::<RawConnection>(|raw_conn| {
            raw_conn.injected_clientbound_packets.push(buf);
        });
    }
    pub fn receive_game_ping_packet(&mut self, id: u32) {
        self.receive_packet::<ClientboundGamePacket>(ClientboundPing { id });
    }
    pub fn receive_config_ping_packet(&mut self, id: u32) {
        self.receive_packet::<ClientboundConfigPacket>(ClientboundPing { id });
    }

    pub fn write_message(&mut self, message: impl Message) {
        self.app.world_mut().write_message(message);
    }
    pub fn trigger<'a>(&mut self, event: impl Event<Trigger<'a>: Default>) {
        self.app.world_mut().trigger(event);
    }

    pub fn tick(&mut self) {
        tick_app(&mut self.app);
    }
    pub fn update(&mut self) {
        self.app.update();
    }

    pub fn minecraft_entity_id(&self) -> MinecraftEntityId {
        self.component::<MinecraftEntityId>()
    }

    pub fn component<T: Component + Clone>(&self) -> T {
        self.get_component().unwrap()
    }
    pub fn get_component<T: Component + Clone>(&self) -> Option<T> {
        self.get_entity_component(self.entity)
    }
    pub fn has_component<T: Component>(&self) -> bool {
        self.app.world().get::<T>(self.entity).is_some()
    }
    pub fn with_component<T: Component>(&self, f: impl FnOnce(&T)) {
        f(self.app.world().entity(self.entity).get::<T>().unwrap());
    }

    pub fn entity_component<T: Component + Clone>(&self, entity: Entity) -> T {
        self.get_entity_component(entity).unwrap()
    }
    pub fn get_entity_component<T: Component + Clone>(&self, entity: Entity) -> Option<T> {
        self.app.world().get::<T>(entity).cloned()
    }
    pub fn entity_has_component<T: Component + Clone>(&self, entity: Entity) -> bool {
        self.app.world().get::<T>(entity).is_some()
    }

    pub fn query_self<D: QueryData, R>(&mut self, f: impl FnOnce(QueryItem<D>) -> R) -> R {
        let ecs = self.app.world_mut();
        let mut qs = ecs.query::<D>();
        let res = qs.get_mut(ecs, self.entity).unwrap_or_else(|_| {
            panic!(
                "Our client is missing a required component {:?}",
                any::type_name::<D>()
            )
        });
        f(res)
    }

    pub fn entity_id_by_minecraft_id(&mut self, id: MinecraftEntityId) -> Option<Entity> {
        self.query_self::<&EntityIdIndex, _>(|entity_id_index| {
            entity_id_index.get_by_minecraft_entity(id)
        })
    }

    pub fn with_component_mut<T: Component<Mutability = Mutable>>(
        &mut self,
        f: impl FnOnce(&mut T),
    ) {
        f(&mut self
            .app
            .world_mut()
            .entity_mut(self.entity)
            .get_mut::<T>()
            .unwrap());
    }
    pub fn resource<T: Resource + Clone>(&self) -> T {
        self.app.world().get_resource::<T>().unwrap().clone()
    }
    pub fn with_resource<T: Resource>(&self, f: impl FnOnce(&T)) {
        f(self.app.world().get_resource::<T>().unwrap());
    }
    pub fn with_resource_mut<T: Resource<Mutability = Mutable>>(&mut self, f: impl FnOnce(Mut<T>)) {
        f(self.app.world_mut().get_resource_mut::<T>().unwrap());
    }

    pub fn chunk(&self, chunk_pos: ChunkPos) -> Option<Arc<RwLock<Chunk>>> {
        self.component::<WorldHolder>()
            .shared
            .read()
            .chunks
            .get(&chunk_pos)
    }
    pub fn get_block_state(&self, pos: BlockPos) -> Option<BlockState> {
        self.component::<WorldHolder>()
            .shared
            .read()
            .get_block_state(pos)
    }

    pub fn world(&self) -> Arc<RwLock<World>> {
        let world_holder = self.component::<WorldHolder>();
        world_holder.shared.clone()
    }
    pub fn with_registries<R>(&self, f: impl FnOnce(&Registries) -> R) -> R {
        let world = self.world();
        let registries = &world.read().registries;
        f(registries)
    }

    pub fn disconnect(&mut self) {
        // send DisconnectEvent
        self.app.world_mut().write_message(DisconnectEvent {
            entity: self.entity,
            reason: None,
        });
    }
}

#[derive(Clone)]
pub struct SentPackets {
    pub list: Arc<Mutex<VecDeque<ServerboundGamePacket>>>,
}
impl SentPackets {
    pub fn new(simulation: &mut Simulation) -> Self {
        let sent_packets = SentPackets {
            list: Default::default(),
        };

        let simulation_entity = simulation.entity;
        let sent_packets_clone = sent_packets.clone();
        simulation
            .app
            .add_observer(move |send_game_packet: On<SendGamePacketEvent>| {
                if send_game_packet.sent_by == simulation_entity {
                    sent_packets_clone
                        .list
                        .lock()
                        .push_back(send_game_packet.packet.clone())
                }
            });

        sent_packets
    }

    pub fn clear(&self) {
        self.list.lock().clear();
    }

    pub fn expect_tick_end(&self) {
        self.expect("TickEnd", |p| {
            matches!(p, ServerboundGamePacket::ClientTickEnd(_))
        });
    }
    pub fn expect_pong(&self, id: u32) {
        self.expect(
            &format!("Ping {{ id: {id} }}"),
            |p| matches!(p, ServerboundGamePacket::Pong(pong) if pong.id == id),
        );
    }
    pub fn expect_empty(&self) {
        let sent_packet = self.next();
        if sent_packet.is_some() {
            panic!("Expected no packet, got {sent_packet:?}");
        }
    }
    pub fn expect(
        &self,
        expected_formatted: &str,
        check: impl FnOnce(&ServerboundGamePacket) -> bool,
    ) {
        let sent_packet = self.next();
        if let Some(sent_packet) = sent_packet {
            if !check(&sent_packet) {
                panic!("Expected {expected_formatted}, got {sent_packet:?}");
            }
        } else {
            panic!("Expected {expected_formatted}, got nothing");
        }
    }

    pub fn maybe_expect(&self, check: impl FnOnce(&ServerboundGamePacket) -> bool) {
        let sent_packet = self.peek();
        if let Some(sent_packet) = sent_packet
            && check(&sent_packet)
        {
            self.next();
        }
    }

    pub fn next(&self) -> Option<ServerboundGamePacket> {
        self.list.lock().pop_front()
    }
    pub fn peek(&self) -> Option<ServerboundGamePacket> {
        self.list.lock().front().cloned()
    }
}

#[allow(clippy::type_complexity)]
fn create_local_player_bundle(
    entity: Entity,
    connection_protocol: ConnectionProtocol,
) -> (LocalPlayerBundle, tokio::runtime::Runtime) {
    // unused since we'll trigger ticks ourselves

    let rt = tokio::runtime::Runtime::new().unwrap();

    let raw_connection = RawConnection::new_networkless(connection_protocol);

    let world = World::default();
    let world_holder = WorldHolder::new(entity, Arc::new(RwLock::new(world)));

    let local_player_bundle = LocalPlayerBundle {
        raw_connection,
        world_holder,
        metadata: PlayerMetadataBundle::default(),
    };

    (local_player_bundle, rt)
}

fn create_simulation_app() -> App {
    let mut app = App::new();

    let mut plugins = bevy_app::PluginGroup::build(crate::DefaultPlugins);
    #[cfg(feature = "log")]
    {
        use crate::logging::LogPlugin;

        plugins = plugins.disable::<LogPlugin>();
    }

    app.add_plugins(plugins);

    app.edit_schedule(bevy_app::Main, |schedule| {
        // makes test results more reproducible
        schedule.set_executor(SingleThreadedExecutor::new());
    });
    app
}

fn tick_app(app: &mut App) {
    app.update();
    app.world_mut().run_schedule(GameTick);
}

pub fn default_login_packet() -> ClientboundLogin {
    make_basic_login_packet(
        DimensionKind::Overworld,
        Identifier::new("minecraft:overworld"),
    )
}

pub fn make_basic_login_packet(
    dimension_type: DimensionKind,
    dimension: Identifier,
) -> ClientboundLogin {
    ClientboundLogin {
        entity_id: MinecraftEntityId(0),
        hardcore: false,
        levels: vec![],
        max_players: 20,
        chunk_radius: 8,
        simulation_distance: 8,
        reduced_debug_info: false,
        show_death_screen: true,
        do_limited_crafting: false,
        common: CommonPlayerSpawnInfo {
            dimension_type,
            dimension,
            game_type: GameMode::Survival,
            previous_game_type: OptionalGameType(None),
            is_flat: false,
            last_death_location: None,
            portal_cooldown: 0,
            sea_level: 63,
        },
        enforces_secure_chat: false,
        online_mode: false,
    }
}

pub fn make_basic_respawn_packet(
    dimension_type: DimensionKind,
    dimension: Identifier,
) -> ClientboundRespawn {
    ClientboundRespawn {
        common: CommonPlayerSpawnInfo {
            dimension_type,
            dimension,
            game_type: GameMode::Survival,
            previous_game_type: OptionalGameType(None),
            is_flat: false,
            last_death_location: None,
            portal_cooldown: 0,
            sea_level: 63,
        },
        data_to_keep: 0,
    }
}

pub fn make_basic_empty_chunk(
    pos: ChunkPos,
    section_count: usize,
) -> ClientboundLevelChunkWithLight {
    let mut chunk_bytes = Vec::new();
    let mut sections = Vec::new();
    for _ in 0..section_count {
        sections.push(Section {
            block_count: 0,
            fluid_count: 0,
            states: PalettedContainer::<BlockState>::new(),
            biomes: PalettedContainer::<BiomeId>::new(),
        });
    }
    sections
        .azalea_write(Default::default(), &mut chunk_bytes)
        .unwrap();

    ClientboundLevelChunkWithLight {
        x: pos.x,
        z: pos.z,
        chunk_data: ClientboundLevelChunkPacketData {
            heightmaps: Default::default(),
            buffer: Arc::new(chunk_bytes.into()),
            block_entities: vec![],
        },
        light_data: ClientboundLightUpdatePacketData::default(),
    }
}

pub fn make_basic_add_entity(
    entity_type: EntityKind,
    id: i32,
    position: impl Into<Vec3>,
) -> ClientboundAddEntity {
    ClientboundAddEntity {
        id: id.into(),
        uuid: Uuid::from_u128(1234),
        entity_type,
        position: position.into(),
        x_rot: 0,
        y_rot: 0,
        y_head_rot: 0,
        data: 0,
        movement: LpVec3::Zero,
    }
}

pub fn receive_default_registries(simulation: &mut Simulation) {
    receive_default_registries_with_dimensions(
        simulation,
        vec![
            (
                // put this one here to ensure that we aren't hardcoding
                // dimension id 0 anywhere
                "azalea:fake_dimension",
                DimensionKindElement {
                    min_y: 123,
                    height: 456,
                    ..Default::default()
                },
            ),
            (
                "overworld",
                DimensionKindElement {
                    min_y: -64,
                    height: 384,
                    ..Default::default()
                },
            ),
            (
                "the_nether",
                DimensionKindElement {
                    min_y: 0,
                    height: 256,
                    ..Default::default()
                },
            ),
        ],
    )
}

pub fn receive_default_registries_with_dimensions(
    simulation: &mut Simulation,
    dimensions: Vec<(&'static str, DimensionKindElement)>,
) {
    simulation.receive_packet(ClientboundRegistryData {
        registry_id: "world_clock".into(),
        entries: vec![("overworld".into(), Some(NbtCompound::default().into()))]
            .into_iter()
            .collect(),
    });
    simulation.update();

    let mut dimension_entries = Vec::new();
    for (name, element) in dimensions {
        let tag = element.codec_write().unwrap();
        dimension_entries.push((name.into(), Some(tag)));
    }
    simulation.receive_packet(ClientboundRegistryData {
        registry_id: Identifier::new("dimension_type"),
        entries: dimension_entries,
    });
    simulation.update();
}
