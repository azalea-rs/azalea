use azalea_buf::AzBuf;
use azalea_crypto::key_exchange::{
    IvGenerator, IvPair, PublicPeerInfo, SessionKeyExchange, SessionKeys,
};
use azalea_protocol_macros::ClientboundLoginPacket;

use crate::packets::{PROTOCOL_VERSION, login::ServerboundKey};

#[derive(Clone, Debug, AzBuf, PartialEq, ClientboundLoginPacket)]
pub struct ClientboundKey {
    pub salt: u64,
    #[limit(20)]
    pub server_id: String,
    pub server_key: azalea_crypto::key_exchange::X509XdhPublicKey,
    pub should_authenticate: bool,
}

impl ClientboundKey {
    pub fn process_key(&self, username: &str) -> KeyExchangeData {
        let session_key_exchange = SessionKeyExchange::new_client_side(
            username,
            PROTOCOL_VERSION,
            self.salt,
            self.should_authenticate,
        );
        let session_keys = session_key_exchange.create_session_keys(PublicPeerInfo {
            public_key: self.server_key.clone(),
            name: self.server_id.clone(),
        });
        let signature = session_keys.integrity_digest();
        let pending_iv_seeds = IvGenerator::new(&signature).generate_pair();

        KeyExchangeData {
            session_keys,
            iv_seeds: pending_iv_seeds,
            signature,
        }
    }
}

pub struct KeyExchangeData {
    pub session_keys: SessionKeys,
    pub iv_seeds: IvPair,
    pub signature: [u8; 32],
}
impl KeyExchangeData {
    pub fn to_serverbound_key(&self) -> ServerboundKey {
        ServerboundKey {
            client_key: self.session_keys.peer_client.public_key.clone(),
            signature: self.signature,
        }
    }
}
