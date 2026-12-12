use std::io::{self, Cursor, Write};

use azalea_buf::{AzBuf, AzBufLimited, BufReadError};
use azalea_protocol_macros::ClientboundLoginPacket;
use spki::{
    AlgorithmIdentifierRef, ObjectIdentifier, SubjectPublicKeyInfoRef,
    der::{Encode, asn1::BitStringRef},
};

#[derive(Clone, Debug, AzBuf, PartialEq, ClientboundLoginPacket)]
pub struct ClientboundKey {
    pub salt: u64,
    #[limit(20)]
    pub server_id: String,
    pub server_key: X509XdhPublicKey,
    pub should_authenticate: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct X509XdhPublicKey {
    pub bytes: [u8; 32],
}
static X25519_OID: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.101.110");
impl AzBuf for X509XdhPublicKey {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let data = Vec::<u8>::azalea_read_limited(ctx, buf, 384)?;
        let spki = SubjectPublicKeyInfoRef::try_from(&data[..])
            .map_err(|_| BufReadError::custom("not a valid SubjectPublicKeyInfo"))?;

        // make sure it's actually x25519
        if spki.algorithm.oid != X25519_OID {
            return Err(BufReadError::custom(format!(
                "key has wrong algorithm oid {}",
                spki.algorithm.oid
            )));
        }

        let Some(bytes) = spki.subject_public_key.as_bytes() else {
            return Err(BufReadError::custom("key has unused bits"));
        };
        let bytes = <[u8; 32]>::try_from(bytes)
            .map_err(|_| BufReadError::custom("key has wrong length"))?;

        Ok(Self { bytes })
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        let spki = SubjectPublicKeyInfoRef {
            algorithm: AlgorithmIdentifierRef {
                oid: X25519_OID,
                parameters: None,
            },
            subject_public_key: BitStringRef::from_bytes(&self.bytes[..])
                .map_err(io::Error::other)?,
        };
        let der = spki.to_der().map_err(io::Error::other)?;
        der.azalea_write(ctx, buf)
    }
}
