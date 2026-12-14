use std::{marker::PhantomData, mem, ops::Deref};

use azalea_block::BlockStates;
use azalea_codec::impl_codec_from;
use azalea_core::identifier::Identifier;
use azalea_registry_builtin::builtin::BlockKind;

use crate::{Registry, holder::tags::UnknownRegistry};

/// A set of registry items.
#[derive(Clone, Debug, PartialEq)]
#[repr(C)]
pub struct TagElements<R: Registry = UnknownRegistry> {
    entries: Vec<Identifier>,
    _phantom: PhantomData<R>,
}
impl<R: Registry> TagElements<R> {
    /// The `Identifier`s must be valid for this registry, and the vec must be
    /// sorted.
    fn new_unchecked(entries: Vec<Identifier>) -> Self {
        // must be sorted for binary search
        debug_assert!(entries.is_sorted());
        Self {
            entries,
            _phantom: PhantomData,
        }
    }
}
impl<R: Registry> TagElements<R> {
    /// Returns whether the given item is contained in this registry.
    pub fn contains(&self, value: &R) -> bool {
        self.find(value).is_some()
    }

    pub fn remove(&mut self, value: &R) -> Option<R> {
        self.find(value)
            .map(|index| self.entries.remove(index))
            // this unwrap is fine because we just got this value from a resolved reference to it
            .map(|i| R::try_from(i).unwrap())
    }
    pub fn extend(&mut self, other: TagElements<R>) {
        self.entries.extend(other.entries);
        self.entries.dedup();
    }
    fn find(&self, value: &R) -> Option<usize> {
        // TODO: tune this number; when does binary search actually start making
        // a difference?
        if self.entries.len() > 64 {
            self.binary_search_find(value)
        } else {
            self.linear_search_find(value)
        }
    }
    fn linear_search_find(&self, value: &R) -> Option<usize> {
        let value = &value.clone().into();
        self.entries.iter().position(|e| e == value)
    }
    fn binary_search_find(&self, value: &R) -> Option<usize> {
        let value = &value.clone().into();
        self.entries.binary_search(value).ok()
    }

    pub fn into_identifiers(self) -> impl IntoIterator<Item = Identifier> {
        self.entries.into_iter()
    }
}
impl<R: Registry> IntoIterator for &TagElements<R> {
    type Item = R;
    type IntoIter = std::vec::IntoIter<Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries
            .iter()
            // this unwrap is fine because it should be impossible to construct a
            // TagElements with invalid items
            .map(|i| R::try_from(i.clone()).unwrap())
            .collect::<Vec<R>>()
            .into_iter()
    }
}

impl<R: Registry> Deref for TagElements<R> {
    type Target = [Identifier];

    fn deref(&self) -> &Self::Target {
        &self.entries
    }
}

impl<R: Registry> FromIterator<R> for TagElements<R> {
    fn from_iter<T: IntoIterator<Item = R>>(iter: T) -> Self {
        let mut entries = iter.into_iter().map(|i| i.into()).collect::<Vec<_>>();
        entries.sort();
        entries.dedup();
        Self::new_unchecked(entries)
    }
}
impl<R: Registry> TryFrom<Vec<Identifier>> for TagElements<R> {
    type Error = &'static str;

    fn try_from(entries: Vec<Identifier>) -> Result<Self, Self::Error> {
        for i in &entries {
            if R::try_from(i.clone()).is_err() {
                return Err("at least one entry is invalid for this registry");
            }
        }
        Ok(Self {
            entries,
            _phantom: PhantomData,
        })
    }
}
impl<R: Registry> From<TagElements<R>> for Vec<Identifier> {
    fn from(i: TagElements<R>) -> Self {
        i.entries
    }
}

impl_codec_from!(TagElements<UnknownRegistry>, Vec<Identifier>, struct IncompleteTagElements);

impl TagElements<UnknownRegistry> {
    pub fn resolve<R: Registry>(&self) -> Option<&TagElements<R>> {
        for element in self.iter() {
            if R::try_from(element.clone()).is_err() {
                return None;
            }
        }
        // SAFETY: we're transmuting to another TagElements with (maybe)
        // different generics. it's marked with #[repr(C)] to ensure the
        // layouts are well-defined, just in case.
        Some(unsafe { mem::transmute::<&TagElements<UnknownRegistry>, &TagElements<R>>(self) })
    }
}

impl<R: Registry> Default for TagElements<R> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            _phantom: PhantomData,
        }
    }
}
impl<R: Registry> Default for &TagElements<R> {
    fn default() -> Self {
        static REF: &TagElements<UnknownRegistry> = &TagElements {
            entries: Vec::new(),
            _phantom: PhantomData,
        };
        REF.resolve().unwrap()
    }
}

impl From<TagElements<BlockKind>> for BlockStates {
    fn from(value: TagElements<BlockKind>) -> Self {
        BlockStates::from_iter(&value)
    }
}
