use azalea_auth::game_profile::GameProfile;
use azalea_buf::AzBuf;
use azalea_protocol_macros::ClientboundLoginPacket;
use uuid::Uuid;

use crate::packets::login::c_apply_options::ConnectionOpts;

#[derive(AzBuf, ClientboundLoginPacket, Clone, Debug, PartialEq)]
pub struct ClientboundLoginFinished {
    pub game_profile: GameProfile,
    pub session_id: Uuid,
    pub options: ConnectionOpts,
}

impl ClientboundLoginFinished {
    /// Return a new identical [`ClientboundLoginFinished`], except with the
    /// [`Self::options`] (compression/encryption) set to the default.
    ///
    /// This is useful for proxies.
    pub fn without_opts(&self) -> Self {
        let mut new = self.clone();
        new.options = Default::default();
        new
    }
}
