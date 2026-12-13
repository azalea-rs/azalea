use azalea_buf::AzBuf;
use azalea_protocol_macros::{ServerboundConfigPacket, ServerboundGamePacket};

use crate::common::client_information::ClientInformation;

#[derive(AzBuf, Clone, Debug, Eq, PartialEq, ServerboundConfigPacket, ServerboundGamePacket)]
pub struct ServerboundClientInformation {
    pub information: ClientInformation,
}
