use azalea_auth::game_profile::GameProfile;
use azalea_buf::AzBuf;
use azalea_protocol_macros::ClientboundLoginPacket;
use uuid::Uuid;

use crate::packets::login::c_apply_options::ConnectionOptions;

#[derive(AzBuf, ClientboundLoginPacket, Clone, Debug, PartialEq)]
pub struct ClientboundLoginFinished {
    pub game_profile: GameProfile,
    pub session_id: Uuid,
    pub options: ConnectionOptions,
}
