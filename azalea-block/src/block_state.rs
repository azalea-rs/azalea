use std::{
    fmt::{self, Debug},
    hint::assert_unchecked,
    io::{self, Cursor, Write},
    ops::Deref,
};

use azalea_buf::{AzBuf, AzBufVar, BufReadError, BufReadErrorRepr};
use azalea_registry_builtin::builtin::BlockKind;

use crate::BlockTrait;

/// The type that's used internally to represent a block state ID.
///
/// This should be either `u16` or `u32`. If you choose to modify it, you must
/// also change it in `azalea-block-macros/src/lib.rs`.
///
/// This does not affect protocol serialization, it just allows you to make the
/// internal type smaller if you want.
pub type BlockStateIntegerRepr = u16;

/// A representation of a state a block can be in.
///
/// For example, a stone block only has one state but each possible stair
/// rotation is a different state.
///
/// Note that this type is internally either a `u16` or `u32`, depending on
/// [`BlockStateIntegerRepr`].
#[derive(Clone, Copy, Default, Eq, Hash, PartialEq)]
pub struct BlockState {
    id: BlockStateIntegerRepr,
}

impl BlockState {
    /// A shortcut for getting air, since it always has an ID of `0`.
    ///
    /// # Note
    ///
    /// This does not include the other types of air like cave air.
    pub const AIR: BlockState = BlockState { id: 0 };

    #[deprecated = "renamed to `MAX_ID`"]
    #[doc(hidden)]
    pub const MAX_STATE: BlockStateIntegerRepr = Self::MAX_ID;

    // pub const MAX_

    /// Create a new [`BlockState`]
    ///
    /// # Panics
    ///
    /// Panics if the block is not a valid state.
    ///
    /// You should probably use [`BlockState::try_from`] instead.
    #[inline]
    pub(crate) const fn new_const(id: BlockStateIntegerRepr) -> Self {
        assert!(Self::is_valid_state(id));
        Self { id }
    }

    /// Convert the [`BlockState`] into a `&'static dyn BlockTrait`.
    #[inline]
    #[must_use]
    pub const fn to_trait(self) -> &'static dyn BlockTrait {
        crate::generated::blocks::BLOCK_STATE_TABLE[self.id() as usize]
    }

    /// Whether the block state is possible to exist in vanilla Minecraft.
    ///
    /// It's equivalent to checking that the state ID is not greater than
    /// [`Self::MAX_ID`].
    #[inline]
    pub const fn is_valid_state(state_id: BlockStateIntegerRepr) -> bool {
        state_id <= Self::MAX_ID
    }

    /// Returns true if the block is air.
    ///
    /// This only checks for normal air, not other types like cave air.
    #[inline]
    pub const fn is_air(&self) -> bool {
        self.id == Self::AIR.id
    }

    /// Returns the protocol ID for the block state.
    ///
    /// These IDs may change across Minecraft versions, so you shouldn't
    /// hard-code them or store them in databases.
    #[inline]
    pub const fn id(&self) -> BlockStateIntegerRepr {
        // this unsafe assert allows us to skip bounds checks if the array has
        // at least MAX_ID items.
        // SAFETY: BlockState::id is private and is always checked with
        // is_valid_state before being constructed.
        unsafe { assert_unchecked(Self::is_valid_state(self.id)) };

        self.id
    }

    /// Return the number of unique possible state combinations for this block
    /// kind.
    pub const fn count_states(b: BlockKind) -> usize {
        crate::generated::blocks::STATE_COUNT_TABLE[b as usize] as usize
    }
    pub fn from_block_kind(b: BlockKind) -> impl Iterator<Item = Self> {
        let num_states = Self::count_states(b) as BlockStateIntegerRepr;
        let min_id = BlockState::from(b).id;
        let max_id = min_id + num_states - 1;

        (min_id..=max_id).map(BlockState::new_const)
    }
}

impl Deref for BlockState {
    type Target = dyn BlockTrait;

    #[inline]
    fn deref(&self) -> &Self::Target {
        self.to_trait()
    }
}

impl TryFrom<u32> for BlockState {
    type Error = ();

    /// Safely converts a u32 state ID to a block state.
    fn try_from(state_id: u32) -> Result<Self, Self::Error> {
        let state_id = state_id as BlockStateIntegerRepr;
        if Self::is_valid_state(state_id) {
            Ok(BlockState { id: state_id })
        } else {
            Err(())
        }
    }
}
impl TryFrom<i32> for BlockState {
    type Error = ();

    fn try_from(state_id: i32) -> Result<Self, Self::Error> {
        Self::try_from(state_id as u32)
    }
}

impl TryFrom<u16> for BlockState {
    type Error = ();

    /// Safely converts a u16 state ID to a block state.
    fn try_from(id: u16) -> Result<Self, Self::Error> {
        let id = id as BlockStateIntegerRepr;
        if !Self::is_valid_state(id) {
            return Err(());
        }
        Ok(BlockState { id })
    }
}
impl From<BlockState> for u32 {
    /// See [`BlockState::id`].
    fn from(value: BlockState) -> Self {
        value.id as u32
    }
}

impl AzBuf for BlockState {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let state_id = u32::azalea_read_var(ctx, buf)?;
        Self::try_from(state_id).map_err(|_| {
            BufReadErrorRepr::UnexpectedEnumVariant {
                id: state_id as i32,
            }
            .into()
        })
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        u32::azalea_write_var(&(self.id as u32), ctx, buf)
    }
}

impl Debug for BlockState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BlockState(id: {}, {:?})", self.id, self.to_trait())
    }
}

impl From<BlockState> for BlockKind {
    fn from(block_state: BlockState) -> Self {
        block_state.as_block_kind()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_u32() {
        assert_eq!(
            BlockState::try_from(0 as BlockStateIntegerRepr).unwrap(),
            BlockState::AIR
        );

        assert!(BlockState::try_from(BlockState::MAX_ID).is_ok());
        assert!(BlockState::try_from(BlockState::MAX_ID + 1).is_err());
    }

    #[test]
    fn test_from_blockstate() {
        let block = BlockState::AIR.to_trait();
        assert_eq!(block.id(), "air");

        let block = BlockState::from(BlockKind::FloweringAzalea).to_trait();
        assert_eq!(block.id(), "flowering_azalea");
    }

    #[test]
    fn test_debug_blockstate() {
        let formatted = format!("{:?}", BlockState::from(BlockKind::FloweringAzalea));
        assert!(formatted.ends_with(", FloweringAzalea)"), "{}", formatted);

        let formatted = format!("{:?}", BlockState::from(BlockKind::BigDripleafStem));
        assert!(
            formatted.ends_with(", BigDripleafStem { facing: North, waterlogged: false })"),
            "{}",
            formatted
        );
    }
}
