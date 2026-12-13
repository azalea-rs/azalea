use azalea_buf::AzBuf;
use azalea_core::identifier::Identifier;
use azalea_protocol_macros::{
    ServerboundConfigPacket, ServerboundGamePacket, ServerboundLoginPacket,
};

#[derive(
    AzBuf,
    Clone,
    Debug,
    PartialEq,
    ServerboundConfigPacket,
    ServerboundGamePacket,
    ServerboundLoginPacket,
)]
pub struct ServerboundCookieResponse {
    pub key: Identifier,
    pub payload: Option<Vec<u8>>,
}
