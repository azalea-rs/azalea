#![doc = include_str!("../README.md")]

pub(crate) mod java;
pub mod key_exchange;
pub mod offline;
#[cfg(feature = "signing")]
pub mod signing;

use aes::{
    Aes128,
    cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit, inout::InOutBuf},
};
use rand::{TryRng, rngs::SysRng};
use sha1::{Digest, Sha1};

use crate::key_exchange::{IvPair, SessionKeys};

#[cfg(feature = "signing")]
#[doc(hidden)]
#[deprecated = "moved to `signing::MessageSignature`."]
pub type MessageSignature = signing::MessageSignature;

#[cfg(feature = "signing")]
#[doc(hidden)]
#[deprecated = "moved to `signing::SignChatMessageOptions`."]
pub type SignChatMessageOptions = signing::SignChatMessageOptions;

#[cfg(feature = "signing")]
#[doc(hidden)]
#[deprecated = "moved to `signing::make_salt`."]
pub fn make_salt() -> u64 {
    signing::make_salt()
}

fn generate_secret_key() -> [u8; 16] {
    let mut key = [0u8; 16];
    SysRng.try_fill_bytes(&mut key).unwrap();
    key
}

pub fn digest_data(server_id: &[u8], public_key: &[u8], private_key: &[u8]) -> Vec<u8> {
    let mut digest = Sha1::new();
    digest.update(server_id);
    digest.update(private_key);
    digest.update(public_key);
    digest.finalize().to_vec()
}

pub fn hex_digest(digest: &[u8]) -> String {
    // Note that the Sha1.hexdigest() method used by minecraft is non standard.
    // It doesn't match the digest method found in most programming languages
    // and libraries. It works by treating the sha1 output bytes as one large
    // integer in two's complement and then printing the integer in base 16,
    // placing a minus sign if the interpreted number is negative.

    num_bigint::BigInt::from_signed_bytes_be(digest).to_str_radix(16)
}

#[derive(Debug)]
pub struct EncryptResult {
    pub secret_key: [u8; 16],
    pub encrypted_public_key: Vec<u8>,
    pub encrypted_challenge: Vec<u8>,
}

pub fn encrypt(public_key: &[u8], challenge: &[u8]) -> Result<EncryptResult, String> {
    // On receipt of a Encryption Request from the server, the client will
    // generate a random 16-byte shared secret, to be used with the AES/CFB8
    // stream cipher.
    let secret_key = generate_secret_key();

    let encrypted_public_key = rsa_public_encrypt_pkcs1::encrypt(public_key, &secret_key)?;
    let encrypted_challenge = rsa_public_encrypt_pkcs1::encrypt(public_key, challenge)?;

    Ok(EncryptResult {
        secret_key,
        encrypted_public_key,
        encrypted_challenge,
    })
}

pub type Aes128CfbEnc = cfb8::Encryptor<Aes128>;
pub type Aes128CfbDec = cfb8::Decryptor<Aes128>;

pub fn new_inbound_keys(session_keys: &SessionKeys, iv_seeds: &IvPair) -> Aes128CfbDec {
    let secret_key = &session_keys.server_to_client;
    let iv = &iv_seeds.server_to_client;

    Aes128CfbDec::new_from_slices(secret_key, iv).unwrap()
}
pub fn new_outbound_keys(session_keys: &SessionKeys, iv_seeds: &IvPair) -> Aes128CfbEnc {
    let secret_key = &session_keys.client_to_server;
    let iv = &iv_seeds.client_to_server;

    Aes128CfbEnc::new_from_slices(secret_key, iv).unwrap()
}

pub fn encrypt_packet(cipher: &mut Aes128CfbEnc, packet: &mut [u8]) {
    let (chunks, rest) = InOutBuf::from(packet).into_chunks();
    assert!(rest.is_empty());
    cipher.encrypt_blocks_inout(chunks);
}
pub fn decrypt_packet(cipher: &mut Aes128CfbDec, packet: &mut [u8]) {
    let (chunks, rest) = InOutBuf::from(packet).into_chunks();
    assert!(rest.is_empty());
    cipher.decrypt_blocks_inout(chunks);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_secret_key() {
        let key = generate_secret_key();
        assert_eq!(key.len(), 16);
    }

    #[test]
    fn test_hex_digest() {
        let digest = hex_digest(&digest_data(b"Notch", &[], &[]));
        assert_eq!(digest, "4ed1f46bbe04bc756bcb17c0c7ce3e4632f06a48");

        let digest = hex_digest(&digest_data(b"jeb_", &[], &[]));
        assert_eq!(digest, "-7c9d5b0044c130109a5d7b5fb5c317c02b4e28c1");

        let digest = hex_digest(&digest_data(b"simon", &[], &[]));
        assert_eq!(digest, "88e16a1019277b15d58faf0541e11910eb756f6");
    }
}
