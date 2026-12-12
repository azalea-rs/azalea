use hmac_sha256::HMAC;
use x25519_dalek::EphemeralSecret;
pub use x25519_dalek::PublicKey;

use crate::java::{JavaRandom, java_hash_array};

const SALT: [u8; 24] = [
    44, 87, 211, 17, 217, 218, 242, 135, 115, 56, 47, 137, 44, 10, 72, 252, 94, 74, 195, 85, 83,
    60, 154, 144,
];

pub struct SessionKeyExchange {
    pub common_info: SessionCommonInfo,
    pub side: Side,
    pub own_name: String,
    pub own_secret: EphemeralSecret,
}
impl SessionKeyExchange {
    // SessionKeyExchange.createClientSide
    pub fn new_client_side(
        username: &str,
        protocol_version: i32,
        salt: u64,
        authentication_requested: bool,
    ) -> Self {
        let common_info = SessionCommonInfo {
            protocol_version,
            salt: salt.to_be_bytes(),
            authentication_requested,
        };
        SessionKeyExchange {
            common_info,
            side: Side::Client,
            own_name: username.to_owned(),
            own_secret: EphemeralSecret::random(),
        }
    }

    pub fn create_session_keys(self, peer_info: PublicPeerInfo) -> SessionKeys {
        let own_info = PublicPeerInfo {
            public_key: PublicKey::from(&self.own_secret),
            name: self.own_name.to_owned(),
        };

        let peer_server = self.side.pick_server(&own_info, &peer_info);
        let peer_client = self.side.pick_client(&own_info, &peer_info);

        let connection_params = self.connection_params(peer_server, peer_client);
        let auth_params = self.auth_params(peer_server, peer_client);

        let shared_secret = self.own_secret.diffie_hellman(&peer_info.public_key);

        let kdf_extract = hmac_sha256::HKDF::extract(
            &self.common_info.salt,
            [&shared_secret.to_bytes()[..], &SALT].concat(),
        );

        let mut server_to_client = [0; 16];
        hmac_sha256::HKDF::expand(
            &mut server_to_client,
            kdf_extract,
            format!("a_to_b;{connection_params}"),
        );
        let mut client_to_server = [0; 16];
        hmac_sha256::HKDF::expand(
            &mut client_to_server,
            kdf_extract,
            format!("b_to_a;{connection_params}"),
        );
        let mut auth_signature_key = [0; 32];
        hmac_sha256::HKDF::expand(
            &mut auth_signature_key,
            kdf_extract,
            format!("authenticate;{auth_params}"),
        );
        let mut integrity_signature_key = [0; 32];
        hmac_sha256::HKDF::expand(
            &mut integrity_signature_key,
            kdf_extract,
            format!("verify;{auth_params}"),
        );

        SessionKeys {
            common_info: self.common_info,
            peer_server: peer_server.clone(),
            peer_client: peer_client.clone(),
            server_to_client,
            client_to_server,
            auth_signature_key,
            integrity_signature_key,
        }
    }

    fn connection_params(&self, peer_a: &PublicPeerInfo, peer_b: &PublicPeerInfo) -> String {
        format!(
            "a={};b={};protocol={}",
            peer_a.name, peer_b.name, self.common_info.protocol_version
        )
    }
    fn auth_params(&self, peer_a: &PublicPeerInfo, peer_b: &PublicPeerInfo) -> String {
        format!("a={};b={}", peer_a.name, peer_b.name)
    }
}

#[derive(Clone)]
pub struct PublicPeerInfo {
    pub public_key: PublicKey,
    pub name: String,
}
impl PublicPeerInfo {
    fn add_to_digest(&self, mac: &mut HMAC) {
        mac.update(self.name.as_bytes());
        mac.update([43]);
        mac.update(self.public_key.as_bytes());
    }
}

#[derive(Clone)]
pub struct SessionKeys {
    pub common_info: SessionCommonInfo,
    // a
    pub peer_server: PublicPeerInfo,
    // b
    pub peer_client: PublicPeerInfo,
    // a_to_b
    pub server_to_client: [u8; 16],
    // b_to_a
    pub client_to_server: [u8; 16],
    pub auth_signature_key: [u8; 32],
    pub integrity_signature_key: [u8; 32],
}
impl SessionKeys {
    pub fn integrity_digest(&self) -> [u8; 32] {
        let mut mac = hmac_sha256::HMAC::new(&self.integrity_signature_key);

        self.common_info.add_to_digest(&mut mac);
        mac.update([43]);
        self.peer_server.add_to_digest(&mut mac);
        mac.update([43]);
        self.peer_client.add_to_digest(&mut mac);

        mac.finalize()
    }
    pub fn keys_auth_digest(&self) -> String {
        let mut mac = hmac_sha256::HMAC::new(&self.auth_signature_key);

        mac.update(self.peer_server.public_key.as_bytes());
        mac.update([43]);
        mac.update(self.peer_client.public_key.as_bytes());

        let digest = mac.finalize();

        base32::encode(
            base32::Alphabet::Rfc4648Hex { padding: true },
            &digest[..25],
        )
    }
}

#[derive(Clone)]
pub struct SessionCommonInfo {
    pub protocol_version: i32,
    pub salt: [u8; 8],
    pub authentication_requested: bool,
}
impl SessionCommonInfo {
    fn add_to_digest(&self, mac: &mut HMAC) {
        mac.update(self.protocol_version.to_be_bytes());
        mac.update([43]);
        mac.update(self.salt);
        mac.update([43]);
        mac.update([if self.authentication_requested { 1 } else { 2 }]);
    }
}

pub enum Side {
    Server, // A
    Client, // B
}
impl Side {
    fn pick_server<T>(&self, own: T, peer: T) -> T {
        match self {
            Side::Server => own,
            Side::Client => peer,
        }
    }
    fn pick_client<T>(&self, own: T, peer: T) -> T {
        match self {
            Side::Server => peer,
            Side::Client => own,
        }
    }
}

pub struct IvGenerator {
    rand: JavaRandom,
}
impl IvGenerator {
    pub fn new(seed: &[u8]) -> Self {
        Self {
            rand: JavaRandom::new(java_hash_array(seed)),
        }
    }
    pub fn generate(&mut self) -> [u8; 16] {
        let mut out = [0; 16];
        self.rand.next_bytes(&mut out);
        out
    }
    pub fn generate_pair(&mut self) -> IvPair {
        IvPair {
            server_to_client: self.generate(),
            client_to_server: self.generate(),
        }
    }
}

#[derive(Clone)]
pub struct IvPair {
    pub server_to_client: [u8; 16],
    pub client_to_server: [u8; 16],
}
