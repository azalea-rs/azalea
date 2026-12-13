use azalea_buf::AzBuf;
use azalea_protocol_macros::ClientboundLoginPacket;

#[derive(Clone, Debug, AzBuf, PartialEq, ClientboundLoginPacket)]
pub struct ClientboundKey {
    pub salt: u64,
    #[limit(20)]
    pub server_id: String,
    pub server_key: azalea_crypto::key_exchange::X509XdhPublicKey,
    pub should_authenticate: bool,
}
