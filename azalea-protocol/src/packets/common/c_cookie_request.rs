use azalea_buf::AzBuf;
use azalea_core::identifier::Identifier;
use azalea_protocol_macros::{
    ClientboundConfigPacket, ClientboundGamePacket, ClientboundLoginPacket,
};

#[derive(
    AzBuf,
    ClientboundLoginPacket,
    ClientboundConfigPacket,
    ClientboundGamePacket,
    Clone,
    Debug,
    PartialEq,
)]
pub struct ClientboundCookieRequest {
    pub key: Identifier,
}
