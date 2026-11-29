use azalea_buf::AzBuf;
use azalea_core::position::BlockPos;
use azalea_protocol_macros::ServerboundGamePacket;

#[derive(AzBuf, Clone, Debug, PartialEq, ServerboundGamePacket)]
pub struct ServerboundSignUpdate {
    pub pos: BlockPos,
    pub lines: [String; 4],
    pub slot: SignTextSlot,
}

#[derive(AzBuf, Clone, Copy, Debug, PartialEq)]
pub enum SignTextSlot {
    Back = 0,
    Front = 1,
}
