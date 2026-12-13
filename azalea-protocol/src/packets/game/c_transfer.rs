use azalea_buf::AzBuf;
use azalea_protocol_macros::ClientboundGamePacket;
use indexmap::IndexMap;

#[derive(AzBuf, ClientboundGamePacket, Clone, Debug, PartialEq)]
pub struct ClientboundTransfer {
    pub host: String,
    #[var]
    pub port: u32,
    pub properties: IndexMap<String, String>,
}
