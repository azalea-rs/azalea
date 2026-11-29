use std::io::{self, Cursor, Write};

use azalea_buf::{AzBuf, BufReadError, impl_azbuf_bitset};
use azalea_codec::Codec;
use azalea_core::bitset::FixedBitSet;

#[derive(Clone, Debug, Eq, Codec, PartialEq)]
pub struct MinMaxBounds<T> {
    #[codec(optional)]
    pub min: Option<T>,
    #[codec(optional)]
    pub max: Option<T>,
}
struct MinMaxBoundsFlags {
    min: bool,
    max: bool,
}
impl_azbuf_bitset! {
    MinMaxBoundsFlags as FixedBitSet<2>,
    min = 0,
    max = 1,
}
impl<T: AzBuf> AzBuf for MinMaxBounds<T> {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let flags = MinMaxBoundsFlags::azalea_read(ctx, buf)?;
        let min = if flags.min {
            Some(T::azalea_read(ctx, buf)?)
        } else {
            None
        };
        let max = if flags.max {
            Some(T::azalea_read(ctx, buf)?)
        } else {
            None
        };
        Ok(MinMaxBounds { min, max })
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        MinMaxBoundsFlags {
            min: self.min.is_some(),
            max: self.max.is_some(),
        }
        .azalea_write(ctx, buf)?;

        if let Some(min) = &self.min {
            min.azalea_write(ctx, buf)?;
        }
        if let Some(max) = &self.max {
            max.azalea_write(ctx, buf)?;
        }
        Ok(())
    }
}
