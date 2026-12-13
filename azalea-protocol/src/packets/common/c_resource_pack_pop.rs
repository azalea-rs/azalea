use azalea_buf::AzBuf;
use azalea_protocol_macros::{ClientboundConfigPacket, ClientboundGamePacket};
use uuid::Uuid;

#[derive(AzBuf, ClientboundConfigPacket, ClientboundGamePacket, Clone, Debug, PartialEq)]
pub struct ClientboundResourcePackPop {
    pub id: Option<Uuid>,
}
