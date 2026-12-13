use azalea_buf::AzBuf;
use azalea_protocol_macros::{ClientboundConfigPacket, ClientboundGamePacket};

#[derive(AzBuf, ClientboundConfigPacket, ClientboundGamePacket, Clone, Debug, PartialEq)]
pub struct ClientboundKeepAlive {
    pub id: u64,
}
