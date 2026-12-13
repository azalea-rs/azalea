use azalea_buf::AzBuf;
use azalea_protocol_macros::{ServerboundConfigPacket, ServerboundGamePacket};

#[derive(AzBuf, Clone, Debug, PartialEq, ServerboundConfigPacket, ServerboundGamePacket)]
pub struct ServerboundKeepAlive {
    pub id: u64,
}
