use azalea_buf::{AzBuf, impl_azbuf_bitset};
use azalea_core::bitset::FixedBitSet;
use azalea_protocol_macros::ServerboundGamePacket;

#[derive(Clone, Debug, Default, Eq, PartialEq, ServerboundGamePacket)]
pub struct ServerboundPlayerInput {
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub shift: bool,
    pub sprint: bool,
}
impl_azbuf_bitset! {
    ServerboundPlayerInput as FixedBitSet<7>,
    forward = 0,
    backward = 1,
    left = 2,
    right = 3,
    jump = 4,
    shift = 5,
    sprint = 6,
}
