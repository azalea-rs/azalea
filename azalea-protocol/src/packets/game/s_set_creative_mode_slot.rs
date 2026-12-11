use std::io::{self, Cursor, Write};

use azalea_buf::{AzBuf, AzBufVar, BufReadError};
use azalea_protocol_macros::ServerboundGamePacket;
use azalea_registry::{
    builtin::ItemKind,
    item::{ItemStackData, components::patch::DataComponentPatch},
};

#[derive(AzBuf, Clone, Debug, PartialEq, ServerboundGamePacket)]
pub struct ServerboundSetCreativeModeSlot {
    pub slot_num: u16,
    pub item_stack: UntrustedItemStack,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum UntrustedItemStack {
    #[default]
    Empty,
    Present(ItemStackData),
}

impl AzBuf for UntrustedItemStack {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let count = i32::azalea_read_var(ctx, buf)?;
        if count <= 0 {
            Ok(Self::Empty)
        } else {
            let kind = ItemKind::azalea_read(ctx, buf)?;

            let inner = Vec::<u8>::azalea_read(ctx, buf)?;
            let component_patch =
                DataComponentPatch::azalea_read(ctx, &mut Cursor::new(&inner[..]))?;

            Ok(Self::Present(ItemStackData {
                count,
                kind,
                component_patch,
            }))
        }
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        match self {
            Self::Empty => 0_i32.azalea_write_var(ctx, buf)?,
            Self::Present(i) => {
                i.count.azalea_write_var(ctx, buf)?;
                i.kind.azalea_write(ctx, buf)?;

                let mut component_buf = Vec::new();
                i.component_patch.azalea_write(ctx, &mut component_buf)?;
                component_buf.azalea_write(ctx, buf)?;
            }
        };
        Ok(())
    }
}
