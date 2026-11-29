use azalea_buf::{AzBuf, impl_azbuf_bitset};
use azalea_core::{bitset::FixedBitSet, position::BlockPos};
use azalea_protocol_macros::ServerboundGamePacket;

#[derive(Clone, Debug, PartialEq, AzBuf, ServerboundGamePacket)]
pub struct ServerboundSetCommandBlock {
    pub pos: BlockPos,
    pub command: String,
    pub mode: Mode,
    pub flags: Flags,
}

#[derive(AzBuf, Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Sequence = 0,
    Auto = 1,
    Redstone = 2,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Flags {
    pub track_output: bool,
    pub conditional: bool,
    pub automatic: bool,
}
impl_azbuf_bitset! {
    Flags as FixedBitSet<3>,
    track_output = 0,
    conditional = 1,
    automatic = 2,
}
