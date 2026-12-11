use std::{
    io::{self, Cursor, Write},
    num::NonZeroU8,
};

use azalea_buf::AzBuf;
use azalea_chat::FormattedText;
use azalea_protocol_macros::ClientboundGamePacket;
use azalea_registry::builtin::MapDecorationKind;

#[derive(AzBuf, ClientboundGamePacket, Clone, Debug, PartialEq)]
pub struct ClientboundMapItemData {
    #[var]
    pub map_id: u32,
    pub scale: u8,
    pub locked: bool,
    pub decorations: Option<Vec<MapDecoration>>,
    pub color_patch: OptionalMapPatch,
}

#[derive(AzBuf, Clone, Debug, PartialEq)]
pub struct MapDecoration {
    pub kind: MapDecorationKind,
    pub x: i8,
    pub y: i8,
    /// Minecraft does `& 15` on this value and azalea-protocol doesn't. I don't
    /// think it matters.
    pub rot: i8,
    pub name: Option<FormattedText>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OptionalMapPatch(pub Option<MapPatch>);

impl AzBuf for OptionalMapPatch {
    fn azalea_read(
        ctx: azalea_buf::Ctx,
        buf: &mut Cursor<&[u8]>,
    ) -> Result<Self, azalea_buf::BufReadError> {
        let pos = buf.position();
        Ok(Self(if u8::azalea_read(ctx, buf)? == 0 {
            None
        } else {
            buf.set_position(pos);
            Some(MapPatch::azalea_read(ctx, buf)?)
        }))
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        match &self.0 {
            None => 0u8.azalea_write(ctx, buf),
            Some(m) => m.azalea_write(ctx, buf),
        }
    }
}

#[derive(AzBuf, Clone, Debug, PartialEq)]
pub struct MapPatch {
    pub width: NonZeroU8,
    pub height: u8,
    pub start_x: u8,
    pub start_y: u8,
    pub map_colors: Vec<u8>,
}
impl Default for MapPatch {
    fn default() -> Self {
        Self {
            width: 1.try_into().unwrap(),
            height: 1,
            start_x: 0,
            start_y: 0,
            map_colors: vec![],
        }
    }
}
