use azalea_buf::AzBuf;
use azalea_core::identifier::Identifier;
use azalea_protocol_macros::{ClientboundConfigPacket, ClientboundGamePacket};

#[derive(Clone, Debug, AzBuf, PartialEq, ClientboundConfigPacket, ClientboundGamePacket)]
pub struct ClientboundPostEffects {
    pub post_effects: Vec<Identifier>,
}
