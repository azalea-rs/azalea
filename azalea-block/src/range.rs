use std::{
    collections::{HashSet, hash_set},
    ops::{Add, RangeInclusive},
};

use azalea_registry_builtin::builtin::BlockKind;

use crate::{BlockState, block_state::BlockStateIntegerRepr};

#[derive(Clone, Debug)]
pub struct BlockStates {
    pub set: HashSet<BlockState>,
}

impl BlockStates {
    pub fn new(iter: impl IntoIterator<Item = BlockKind>) -> Self {
        Self::from_iter(iter)
    }
}

impl From<RangeInclusive<BlockStateIntegerRepr>> for BlockStates {
    fn from(range: RangeInclusive<BlockStateIntegerRepr>) -> Self {
        let mut set = HashSet::with_capacity(range.len());
        for id in range {
            set.insert(BlockState::try_from(id).unwrap_or_default());
        }
        Self { set }
    }
}

impl IntoIterator for BlockStates {
    type Item = BlockState;
    type IntoIter = hash_set::IntoIter<BlockState>;

    fn into_iter(self) -> Self::IntoIter {
        self.set.into_iter()
    }
}

impl BlockStates {
    pub fn contains(&self, state: &BlockState) -> bool {
        self.set.contains(state)
    }
}

impl Add for BlockStates {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self {
            set: self.set.union(&rhs.set).copied().collect(),
        }
    }
}

impl FromIterator<BlockKind> for BlockStates {
    fn from_iter<I: IntoIterator<Item = BlockKind>>(iter: I) -> Self {
        let iter = iter.into_iter();
        let mut block_states = HashSet::with_capacity(iter.size_hint().0);
        for block in iter {
            block_states.extend(BlockStates::from(block));
        }
        Self { set: block_states }
    }
}
impl<'a> FromIterator<&'a BlockKind> for BlockStates {
    fn from_iter<I: IntoIterator<Item = &'a BlockKind>>(iter: I) -> Self {
        let iter = iter.into_iter();
        let mut block_states = HashSet::with_capacity(iter.size_hint().0);
        for &block in iter {
            block_states.extend(BlockStates::from(block));
        }
        Self { set: block_states }
    }
}
