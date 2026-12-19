use std::hash::Hash;

use azalea_buf::AzBuf;
use azalea_protocol_macros::ServerboundHandshakePacket;

use crate::packets::ClientIntention;

#[derive(AzBuf, Clone, Debug, Hash, PartialEq, ServerboundHandshakePacket)]
pub struct ServerboundIntention {
    #[var]
    pub protocol_version: i32,
    /// The host that we're connecting to.
    ///
    /// Note that as of 26.4-snapshot-1, if we followed a SRV record, this
    /// should be formatted as `<redirected domain>?_o=<original
    /// domain>:<original port>`.
    ///
    /// See <https://www.minecraft.net/en-us/article/minecraft-26-4-snapshot-1>.
    #[limit(1024)]
    pub hostname: String,
    pub port: u16,
    pub intention: ClientIntention,
}
