use std::io::{self, Cursor, Write};

use azalea_buf::{AzBuf, BufReadError, BufReadErrorRepr};
use simdnbt::owned::{NbtCompound, NbtTag};

// TODO: this should be moved into simdnbt
#[derive(Clone, Debug, PartialEq)]
pub struct OptionalNbtCompound(pub Option<NbtCompound>);

impl AzBuf for OptionalNbtCompound {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let tag = OptionalNbtTag::azalea_read(ctx, buf)?;
        let Some(tag) = tag.0 else {
            return Ok(Self(None));
        };
        if let NbtTag::Compound(c) = tag {
            Ok(Self(Some(c)))
        } else {
            Err(BufReadErrorRepr::UnexpectedEnumVariant {
                id: tag.id().into(),
            }
            .into())
        }
    }

    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        if let Some(compound) = &self.0 {
            compound.azalea_write(ctx, buf)?;
        } else {
            0u8.azalea_write(ctx, buf)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OptionalNbtTag(pub Option<NbtTag>);

impl AzBuf for OptionalNbtTag {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let pos = buf.position();
        let tag_type = u8::azalea_read(ctx, buf)?;
        if tag_type == 0 {
            return Ok(Self(None));
        }
        buf.set_position(pos);
        Ok(Self(Some(
            simdnbt::owned::read_tag(buf).map_err(simdnbt::Error::from)?,
        )))
    }

    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        if let Some(tag) = &self.0 {
            tag.azalea_write(ctx, buf)?;
        } else {
            0u8.azalea_write(ctx, buf)?;
        }
        Ok(())
    }
}
