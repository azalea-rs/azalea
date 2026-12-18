use std::marker::PhantomData;

use azalea_block::BlockStates;
use azalea_core::identifier::Identifier;
use azalea_registry_builtin::builtin::BlockKind;

use crate::{Registry, holder::tags::untyped::elements::UntypedTagElements};

/// A set of registry items.
#[derive(Clone, Debug, Default, PartialEq)]
#[repr(C)]
pub struct TagElements<R: Registry> {
    /// The internal representation of tag elements. We store it like this so
    /// converting between [`TagElements`] and [`UntypedTagElements`] is free.
    inner: UntypedTagElements,
    _phantom: PhantomData<R>,
}
impl<R: Registry> TagElements<R> {
    fn new(entries: Vec<R>) -> Self {
        Self {
            inner: UntypedTagElements::new_from_typed::<R>(entries),
            _phantom: PhantomData,
        }
    }

    /// Returns whether the given item is contained in this registry.
    pub fn contains(&self, value: &R) -> bool {
        self.inner.find(value.to_untyped_registry_ref()).is_some()
    }

    pub fn remove(&mut self, value: &R) {
        self.inner.remove(value.to_untyped_registry_ref());
    }

    pub fn into_identifiers(self) -> impl Iterator<Item = Identifier> {
        self.into_iter().map(|r| r.into())
    }
    pub fn from_identifiers(idents: Vec<Identifier>) -> Option<TagElements<R>> {
        Some(TagElements {
            inner: UntypedTagElements::new::<R>(idents)?,
            _phantom: PhantomData,
        })
    }

    pub fn extend(&mut self, other: TagElements<R>) {
        self.inner.extend(other.inner);
    }
}

impl<R: Registry> IntoIterator for TagElements<R> {
    type Item = R;
    type IntoIter = std::vec::IntoIter<R>;

    fn into_iter(self) -> Self::IntoIter {
        self.inner.resolve().into_iter()
    }
}
impl<R: Registry> IntoIterator for &TagElements<R> {
    type Item = R;
    type IntoIter = std::vec::IntoIter<R>;
    fn into_iter(self) -> Self::IntoIter {
        self.inner.resolve_cloned().into_iter()
    }
}

impl<R: Registry> FromIterator<R> for TagElements<R> {
    fn from_iter<T: IntoIterator<Item = R>>(iter: T) -> Self {
        Self::new(iter.into_iter().collect())
    }
}
impl<R: Registry> TryFrom<Vec<Identifier>> for TagElements<R> {
    type Error = &'static str;

    fn try_from(idents: Vec<Identifier>) -> Result<Self, Self::Error> {
        Ok(Self {
            inner: UntypedTagElements::new::<R>(idents)
                .ok_or("at least one entry is invalid for this registry")?,
            _phantom: PhantomData,
        })
    }
}
impl<R: Registry> From<TagElements<R>> for Vec<Identifier> {
    fn from(i: TagElements<R>) -> Self {
        i.into_identifiers().collect()
    }
}

impl From<TagElements<BlockKind>> for BlockStates {
    fn from(value: TagElements<BlockKind>) -> Self {
        BlockStates::from_iter(value)
    }
}

impl<R: Registry> Default for &TagElements<R> {
    fn default() -> Self {
        <&UntypedTagElements>::default().to_typed()
    }
}
