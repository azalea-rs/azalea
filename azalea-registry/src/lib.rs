#![doc = include_str!("../README.md")]
// used by default_for_item in components
#![feature(min_specialization)]
// used by the `registry!` macro
#![feature(const_trait_impl, const_cmp)]
// used for the deprecated Key aliases
#![feature(macro_metavar_expr_concat)]

pub use azalea_registry_builtin::*;
pub mod data;
pub mod holder;
pub mod item;
pub mod tags;

#[doc(hidden)]
#[deprecated = "renamed to `holder`."]
pub mod registry_holder {
    pub use crate::holder::*;
}
#[doc(hidden)]
pub mod data_registry {
    #[deprecated = "moved to `data::resolving`."]
    pub trait DeserializableDataRegistry:
        crate::data::resolving::DeserializableDataRegistry
    {
    }
}

use std::{
    fmt::{self, Debug},
    hash::Hash,
    io::{self, Cursor, Write},
};

use azalea_buf::{AzBuf, AzBufVar, BufReadError, BufReadErrorRepr};
use azalea_codec::{Codec, types::CompactListCodec};
use azalea_core::identifier::Identifier;
pub use azalea_registry_macros as macros;

use crate::holder::tags::{
    TagContents,
    key::TagKey,
    untyped::registry::{UntypedRegistry, UntypedRegistryEnum, UntypedRegistryEnumRef},
};

pub trait Registry:
    AzBuf + Ord + Clone + Hash + Debug + Into<Identifier> + TryFrom<Identifier, Error: Debug> + 'static
where
    Self: Sized,
{
    /// The name of this registry, mostly used as a key in various places.
    const NAME: Identifier;

    fn from_id(ctx: azalea_buf::Ctx, id: u32) -> Result<Self, BufReadError>;
    fn to_id(&self, ctx: azalea_buf::Ctx) -> io::Result<u32>;

    fn into_untyped_registry(self) -> UntypedRegistry {
        self.into_untyped_registry_enum().into()
    }
    fn into_untyped_registry_enum(self) -> UntypedRegistryEnum;
    fn to_untyped_registry_ref<'a>(&'a self) -> UntypedRegistryEnumRef<'a>;

    /// Create this registry from untyped registry data.
    ///
    /// If the untyped registry corresponds to the wrong registry, then this
    /// function will return incorrect data (or just `None` if the ID is out of
    /// bounds).
    fn try_from_untyped_registry_enum(r: UntypedRegistryEnum) -> Option<Self>;
}

impl<R: BuiltinRegistry> Registry for R {
    const NAME: Identifier = R::NAME;
    fn from_id(_ctx: azalea_buf::Ctx, id: u32) -> Result<Self, BufReadError> {
        R::builtin_from_id(id)
            .ok_or_else(|| BufReadErrorRepr::UnexpectedEnumVariant { id: id as i32 }.into())
    }
    fn to_id(&self, _ctx: azalea_buf::Ctx) -> io::Result<u32> {
        Ok(self.builtin_into_id())
    }

    fn into_untyped_registry_enum(self) -> UntypedRegistryEnum {
        UntypedRegistryEnum::Id(self.builtin_into_id())
    }
    fn to_untyped_registry_ref(&self) -> UntypedRegistryEnumRef<'_> {
        UntypedRegistryEnumRef::Id(self.builtin_into_id())
    }
    fn try_from_untyped_registry_enum(r: UntypedRegistryEnum) -> Option<Self> {
        match r {
            UntypedRegistryEnum::Id(id) => R::builtin_from_id(id),
            _ => None,
        }
    }
}

#[doc(hidden)]
#[deprecated = "merged into `Registry`."]
pub trait DataRegistry: Registry {}
#[doc(hidden)]
#[deprecated = "merged into `Registry`."]
pub trait DataRegistryKey: Registry {}

/// A registry that might not be present.
///
/// This is transmitted as a single varint in the protocol.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct OptionalRegistry<T: Registry>(pub Option<T>);

impl<T: Registry> AzBuf for OptionalRegistry<T> {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        Ok(OptionalRegistry(match u32::azalea_read_var(ctx, buf)? {
            0 => None,
            value => Some(T::from_id(ctx, value - 1)?),
        }))
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        match &self.0 {
            None => 0u32.azalea_write_var(ctx, buf),
            Some(value) => (value.to_id(ctx)? + 1).azalea_write_var(ctx, buf),
        }
    }
}

/// A registry that will either take an ID or a resource location.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum CustomRegistry<D: Registry, C: AzBuf> {
    Direct(D),
    Custom(C),
}

impl<D: Registry, C: AzBuf> AzBuf for CustomRegistry<D, C> {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let direct_registry = OptionalRegistry::<D>::azalea_read(ctx, buf)?;
        if let Some(direct_registry) = direct_registry.0 {
            return Ok(CustomRegistry::Direct(direct_registry));
        }
        Ok(CustomRegistry::Custom(C::azalea_read(ctx, buf)?))
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        match self {
            CustomRegistry::Direct(direct_registry) => {
                // write the id + 1
                (direct_registry.to_id(ctx)? + 1).azalea_write_var(ctx, buf)
            }
            CustomRegistry::Custom(custom_registry) => {
                // write 0, then the custom registry
                0u32.azalea_write_var(ctx, buf)?;
                custom_registry.azalea_write(ctx, buf)
            }
        }
    }
}

/// A set of registry items.
#[derive(Clone, PartialEq, Codec)]
pub enum HolderSet<R: Registry, E: Clone + 'static = R> {
    /// A reference to a registry tag, where the actual contents of this set are
    /// held.
    Named(TagKey<R>),
    #[codec(transparent)]
    Direct {
        #[codec(with = CompactListCodec::<_>)]
        contents: Vec<E>,
    },
}
impl<R: Registry> AzBuf for HolderSet<R> {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let size = i32::azalea_read_var(ctx, buf)?.wrapping_sub(1);
        if size == -1 {
            let key = TagKey::azalea_read(ctx, buf)?;
            return Ok(Self::Named(key));
        }
        let mut contents = Vec::new();
        for _ in 0..size {
            contents.push(R::azalea_read(ctx, buf)?);
        }
        Ok(Self::Direct { contents })
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        match self {
            Self::Direct { contents } => {
                (contents.len() as i32 + 1).azalea_write_var(ctx, buf)?;
                for item in contents {
                    item.azalea_write(ctx, buf)?;
                }
            }
            Self::Named(key) => {
                0i32.azalea_write_var(ctx, buf)?;
                key.azalea_write(ctx, buf)?;
            }
        }
        Ok(())
    }
}
impl<R: Registry, E: Clone + Debug + 'static> Debug for HolderSet<R, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Direct { contents } => f.debug_list().entries(contents).finish(),
            Self::Named(key) => f.debug_tuple("Named").field(key).finish(),
        }
    }
}
impl<R: Registry, E: Clone + 'static> From<Vec<E>> for HolderSet<R, E> {
    fn from(contents: Vec<E>) -> Self {
        Self::Direct { contents }
    }
}
impl<R: Registry> From<&TagKey<R>> for HolderSet<R> {
    fn from(key: &TagKey<R>) -> Self {
        Self::Named(key.clone())
    }
}
impl<R: Registry> From<R> for HolderSet<R> {
    fn from(item: R) -> Self {
        Self::Direct {
            contents: vec![item],
        }
    }
}
impl<R: Registry> FromIterator<R> for HolderSet<R> {
    fn from_iter<I: IntoIterator<Item = R>>(iter: I) -> Self {
        Self::Direct {
            contents: iter.into_iter().collect(),
        }
    }
}

impl<R: Registry, E: Clone + 'static> Default for HolderSet<R, E> {
    fn default() -> Self {
        Self::Direct {
            contents: Default::default(),
        }
    }
}

impl<R: Registry + Codec> azalea_codec::Defaultable for HolderSet<R> {
    fn is_default(&self) -> bool {
        match self {
            Self::Direct { contents } => contents.is_empty(),
            _ => false,
        }
    }
}

impl<R: Registry> HolderSet<R> {
    pub fn contains(&self, value: R, tags: &TagContents) -> bool {
        match self {
            Self::Named(key) => tags[key].contains(&value),
            Self::Direct { contents } => contents.contains(&value),
        }
    }
    /// Iterate over the contents of this set, given the tags in our registry.
    pub fn into_iter(self, tags: &TagContents) -> impl Iterator<Item = R> {
        match self {
            Self::Named(key) => (&tags[&key]).into_iter(),
            Self::Direct { contents } => contents.into_iter(),
        }
    }
}

/// A reference to either a registry or a custom value (usually something with
/// an `Identifier`).
#[derive(Codec)]
pub enum Holder<R: Registry, Direct: AzBuf> {
    Reference(R),
    Direct(Direct),
}
impl<R: Registry, Direct: AzBuf> AzBuf for Holder<R, Direct> {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let id = u32::azalea_read_var(ctx, buf)?;
        if id == 0 {
            Ok(Self::Direct(Direct::azalea_read(ctx, buf)?))
        } else {
            let id = id - 1;
            let value = Registry::from_id(ctx, id)?;
            Ok(Self::Reference(value))
        }
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        match self {
            Self::Reference(value) => (value.to_id(ctx)? + 1).azalea_write_var(ctx, buf),
            Self::Direct(value) => {
                0u32.azalea_write_var(ctx, buf)?;
                value.azalea_write(ctx, buf)
            }
        }
    }
}
impl<R: Registry + Debug, Direct: AzBuf + Debug> Debug for Holder<R, Direct> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reference(value) => f.debug_tuple("Reference").field(value).finish(),
            Self::Direct(value) => f.debug_tuple("Direct").field(value).finish(),
        }
    }
}
impl<R: Registry + Clone, Direct: AzBuf + Clone> Clone for Holder<R, Direct> {
    fn clone(&self) -> Self {
        match self {
            Self::Reference(value) => Self::Reference(value.clone()),
            Self::Direct(value) => Self::Direct(value.clone()),
        }
    }
}
impl<R: Registry + PartialEq, Direct: AzBuf + PartialEq> PartialEq for Holder<R, Direct> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Reference(a), Self::Reference(b)) => a == b,
            (Self::Direct(a), Self::Direct(b)) => a == b,
            _ => false,
        }
    }
}
impl<R: Registry + Default, Direct: AzBuf> Default for Holder<R, Direct> {
    fn default() -> Self {
        Self::Reference(R::default())
    }
}
