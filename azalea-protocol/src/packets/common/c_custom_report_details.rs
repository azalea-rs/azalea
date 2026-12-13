use azalea_buf::AzBuf;
use azalea_protocol_macros::{ClientboundConfigPacket, ClientboundGamePacket};
use indexmap::IndexMap;

#[derive(AzBuf, ClientboundConfigPacket, ClientboundGamePacket, Clone, Debug, PartialEq)]
pub struct ClientboundCustomReportDetails {
    pub details: IndexMap<String, String>,
}
