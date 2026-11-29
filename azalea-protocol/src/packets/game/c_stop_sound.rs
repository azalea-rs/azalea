use std::io::{self, Cursor, Write};

use azalea_buf::{AzBuf, BufReadError, impl_azbuf_bitset};
use azalea_core::{bitset::FixedBitSet, identifier::Identifier};
use azalea_protocol_macros::ClientboundGamePacket;

use super::c_sound::SoundSource;

#[derive(ClientboundGamePacket, Clone, Debug, PartialEq)]
pub struct ClientboundStopSound {
    pub source: Option<SoundSource>,
    pub name: Option<Identifier>,
}

struct StopSoundFlags {
    source: bool,
    name: bool,
}
impl_azbuf_bitset! {
    StopSoundFlags as FixedBitSet<2>,
    source = 0,
    name = 1,
}

impl AzBuf for ClientboundStopSound {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let set = StopSoundFlags::azalea_read(ctx, buf)?;

        let source = if set.source {
            Some(SoundSource::azalea_read(ctx, buf)?)
        } else {
            None
        };
        let name = if set.name {
            Some(Identifier::azalea_read(ctx, buf)?)
        } else {
            None
        };

        Ok(Self { source, name })
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        StopSoundFlags {
            source: self.source.is_some(),
            name: self.name.is_some(),
        }
        .azalea_write(ctx, buf)?;

        if let Some(source) = &self.source {
            source.azalea_write(ctx, buf)?;
        }
        if let Some(name) = &self.name {
            name.azalea_write(ctx, buf)?;
        }
        Ok(())
    }
}
