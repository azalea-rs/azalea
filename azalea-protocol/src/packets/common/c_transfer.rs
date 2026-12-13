use azalea_buf::AzBuf;
use azalea_protocol_macros::{ClientboundConfigPacket, ClientboundGamePacket};
use indexmap::IndexMap;

#[derive(AzBuf, ClientboundGamePacket, ClientboundConfigPacket, Clone, Debug, PartialEq)]
pub struct ClientboundTransfer {
    pub host: String,
    #[var]
    pub port: u32,
    pub properties: IndexMap<String, String>,
}
