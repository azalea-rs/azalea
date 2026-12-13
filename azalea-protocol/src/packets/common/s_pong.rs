use azalea_buf::AzBuf;
use azalea_protocol_macros::{ServerboundConfigPacket, ServerboundGamePacket};

#[derive(AzBuf, Clone, Debug, PartialEq, ServerboundConfigPacket, ServerboundGamePacket)]
pub struct ServerboundPong {
    pub id: u32,
}
