use std::io::{self, Cursor, Write};

use azalea_buf::{AzBuf, AzBufLimited, BufReadError};
use azalea_core::identifier::Identifier;
use azalea_protocol_macros::{ServerboundConfigPacket, ServerboundGamePacket};

use crate::common::optional_nbt_tag::OptionalNbtTag;

#[derive(Clone, Debug, PartialEq, ServerboundConfigPacket, ServerboundGamePacket)]
pub struct ServerboundCustomClickAction {
    pub id: Identifier,
    pub payload: OptionalNbtTag,
}

impl AzBuf for ServerboundCustomClickAction {
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        self.id.azalea_write(ctx, buf)?;

        let mut payload_bytes = Vec::new();
        self.payload.azalea_write(ctx, &mut payload_bytes)?;
        payload_bytes.azalea_write(ctx, buf)?;

        Ok(())
    }
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let id = Identifier::azalea_read(ctx, buf)?;

        let payload_bytes = Box::<[u8]>::azalea_read_limited(ctx, buf, 65536)?;
        let payload = OptionalNbtTag::azalea_read(ctx, &mut Cursor::new(&payload_bytes))?;

        Ok(Self { id, payload })
    }
}
