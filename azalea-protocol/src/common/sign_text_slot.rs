use azalea_buf::AzBuf;

#[derive(AzBuf, Clone, Copy, Debug, PartialEq)]
pub enum SignTextSlot {
    Back = 0,
    Front = 1,
}
