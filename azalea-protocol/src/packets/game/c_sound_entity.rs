use azalea_buf::AzBuf;
use azalea_core::entity_id::MinecraftEntityId;
use azalea_protocol_macros::ClientboundGamePacket;
use azalea_registry::holder::sound::SoundEvent;

use super::c_sound::SoundSource;

#[derive(AzBuf, ClientboundGamePacket, Clone, Debug, PartialEq)]
pub struct ClientboundSoundEntity {
    pub sound: SoundEvent,
    pub source: SoundSource,
    #[var]
    pub id: MinecraftEntityId,
    pub volume: f32,
    pub pitch: f32,
    pub seed: u64,
}
