use azalea_buf::AzBuf;
use azalea_chat::FormattedText;
use azalea_protocol_macros::{ClientboundConfigPacket, ClientboundGamePacket};
use uuid::Uuid;

#[derive(AzBuf, ClientboundConfigPacket, ClientboundGamePacket, Clone, Debug, PartialEq)]
pub struct ClientboundResourcePackPush {
    pub id: Uuid,
    pub url: String,
    pub hash: String,
    pub required: bool,
    pub prompt: Option<FormattedText>,
}
