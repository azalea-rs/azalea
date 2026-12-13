use azalea_buf::AzBuf;
use azalea_protocol_macros::{ClientboundConfigPacket, ClientboundGamePacket};

use crate::common::tags::TagMap;

#[derive(AzBuf, ClientboundGamePacket, ClientboundConfigPacket, Clone, Debug, PartialEq)]
pub struct ClientboundUpdateTags {
    pub tags: TagMap,
}
