use azalea_buf::{AzBuf, impl_azbuf_bitset};
use azalea_core::bitset::FixedBitSet;
use azalea_protocol_macros::ClientboundLoginPacket;

#[derive(Clone, Debug, AzBuf, PartialEq, ClientboundLoginPacket)]
pub struct ClientboundApplyOptions {
    pub options: ConnectionOptions,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConnectionOptions {
    pub encryption: bool,
    pub compression: bool,
}
impl_azbuf_bitset! {
    ConnectionOptions as FixedBitSet<2>,
    encryption = 1,
    compression = 2,
}
