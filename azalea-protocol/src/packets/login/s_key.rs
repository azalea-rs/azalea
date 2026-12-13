use azalea_buf::AzBuf;
use azalea_crypto::key_exchange::X509XdhPublicKey;
use azalea_protocol_macros::ServerboundLoginPacket;

#[derive(AzBuf, Clone, Debug, PartialEq, ServerboundLoginPacket)]
pub struct ServerboundKey {
    pub client_key: X509XdhPublicKey,
    pub signature: [u8; 32],
}
