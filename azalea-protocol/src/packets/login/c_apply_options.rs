use azalea_buf::{AzBuf, impl_azbuf_bitset};
use azalea_core::bitset::FixedBitSet;
use azalea_crypto::key_exchange::{IvPair, SessionKeys};
use azalea_protocol_macros::ClientboundLoginPacket;

use crate::packets::login::c_key::KeyExchangeData;

#[derive(Clone, Debug, AzBuf, PartialEq, ClientboundLoginPacket)]
pub struct ClientboundApplyOptions {
    pub options: ConnectionOpts,
}

#[derive(Default, Clone)]
pub struct PendingConnectionOpts {
    encryption: Option<Box<(SessionKeys, IvPair)>>,
    compression_threshold: Option<u32>,
}

impl PendingConnectionOpts {
    pub fn set_encryption(&mut self, data: KeyExchangeData) {
        self.encryption = Some(Box::new((data.session_keys, data.iv_seeds)));
    }
    pub fn encryption(&self) -> Option<&(SessionKeys, IvPair)> {
        self.encryption.as_deref()
    }

    /// 0 means every packet will be compressed, less than 0 means compression
    /// is disabled.
    pub fn set_compression_threshold(&mut self, threshold: i32) {
        if threshold >= 0 {
            self.compression_threshold = Some(threshold as u32);
        } else {
            self.compression_threshold = None;
        }
    }
    pub fn compression_threshold(&self) -> Option<u32> {
        self.compression_threshold
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct ConnectionOpts {
    pub encryption: bool,
    pub compression: bool,
}
impl_azbuf_bitset! {
    ConnectionOpts as FixedBitSet<2>,
    encryption = 0,
    compression = 1,
}
