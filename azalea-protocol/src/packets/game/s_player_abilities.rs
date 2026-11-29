use azalea_buf::{AzBuf, impl_azbuf_bitset};
use azalea_core::bitset::FixedBitSet;
use azalea_protocol_macros::ServerboundGamePacket;

#[derive(Clone, Debug, PartialEq, ServerboundGamePacket)]
pub struct ServerboundPlayerAbilities {
    pub is_flying: bool,
}
impl_azbuf_bitset! {
    ServerboundPlayerAbilities as FixedBitSet<2>,
    // 0 is skipped
    is_flying = 1,
}
