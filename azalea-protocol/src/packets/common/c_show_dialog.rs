use azalea_buf::AzBuf;
use azalea_protocol_macros::{ClientboundConfigPacket, ClientboundGamePacket};
use azalea_registry::{Holder, data::Dialog};
use simdnbt::owned::Nbt;

#[derive(AzBuf, ClientboundConfigPacket, ClientboundGamePacket, Clone, Debug, PartialEq)]
pub struct ClientboundShowDialog {
    pub dialog: Holder<Dialog, Nbt>,
}
