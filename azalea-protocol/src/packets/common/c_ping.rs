use azalea_buf::AzBuf;
use azalea_protocol_macros::{ClientboundConfigPacket, ClientboundGamePacket};

#[derive(AzBuf, ClientboundGamePacket, ClientboundConfigPacket, Clone, Debug, PartialEq)]
pub struct ClientboundPing {
    pub id: u32,
}
