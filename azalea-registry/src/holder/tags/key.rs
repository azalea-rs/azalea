use std::{
    fmt::{self, Debug, Display},
    marker::PhantomData,
    mem,
    str::FromStr,
};

use azalea_buf::AzBuf;
use azalea_codec::Codec;
use azalea_core::identifier::Identifier;

use crate::Registry;

/// A reference to a tag, like `minecraft:planks`.
///
/// The inner identifier does not have a leading `#`, although the [`Codec`]
/// string representation does prefixed it with a leading `#`.
#[derive(Clone, PartialEq, AzBuf, Eq, Hash, Ord, PartialOrd)]
#[repr(C)]
pub struct TagKey<R = unknown_registry::UnknownRegistry>(
    // To ensure safety, we do not allow constructing arbitrary typed `TagKey`s
    // from user code. This is because `UntypedTagElements` relies on typed
    // `TagKey`s always corresponding to a valid registry. If the user wants
    // typed tags, they gotta use the tags we provide at `crate::tags`.
    Identifier,
    PhantomData<R>,
);

impl TagKey {
    /// Construct a new untyped tag key from the given string, which will be
    /// passed to [`Identifier::new`].
    ///
    /// Also see [`Self::from_ident`].
    pub fn new(s: impl Into<String>) -> Self {
        Self::from_ident(Identifier::new(s))
    }
    /// Construct a new [`TagKey`] for the given identifier.
    ///
    /// The identifier doesn't necessarily need to correspond to a vanilla tag,
    /// but it will be quite useless if not, since you won't be able to resolve
    /// it into a typed [`TagKey`].
    pub fn from_ident(ident: Identifier) -> Self {
        Self(ident, PhantomData)
    }

    /// Resolve this untyped tag key into a typed one, if it's valid for the
    /// requested registry.
    pub fn try_to_typed<R: Registry>(self) -> Option<TagKey<R>> {
        if !crate::tags::tag_exists(&R::NAME, &self) {
            return None;
        }
        Some(TagKey(self.0, PhantomData))
    }
}
impl<R> TagKey<R> {
    pub(crate) const fn const_new(s: &'static str) -> Self {
        Self(Identifier::const_new(s), PhantomData)
    }

    pub fn ident(&self) -> &Identifier {
        &self.0
    }
}

impl<R: Registry> TagKey<R> {
    pub fn erase_type(&self) -> &TagKey {
        // SAFETY: we're transmuting to another TagKey with (maybe) different
        // generics. it's marked with #[repr(C)] to ensure the layouts are
        // well-defined, just in case.
        unsafe { mem::transmute::<&TagKey<R>, &TagKey>(self) }
    }

    #[deprecated = "replaced with `VANILLA_TAGS[key].contains(...)`."]
    pub fn contains(&self, _: !) -> ! {
        unimplemented!()
    }

    pub fn new_checked(s: impl Into<String>) -> Option<Self> {
        Self::from_ident_checked(Identifier::new(s))
    }
    /// Try to construct a typed `TagKey` based on the given identifier.
    ///
    /// This will return `None` if the key is not a valid vanilla tag for the
    /// requested registry.
    pub fn from_ident_checked(ident: Identifier) -> Option<Self> {
        <TagKey>::from_ident(ident).try_to_typed()
    }
}

impl Codec for TagKey {
    fn codec_read<O: azalea_codec::Ops>(ops: &O) -> azalea_codec::error::ReadResult<Self> {
        let s = String::codec_read(ops)?;
        Ok(Self::from_str(&s)?)
    }
    fn codec_write<O: azalea_codec::Ops>(&self) -> azalea_codec::error::WriteResult<O> {
        self.to_string().codec_write()
    }
}
impl<R: Registry> Codec for TagKey<R> {
    fn codec_read<O: azalea_codec::Ops>(ops: &O) -> azalea_codec::error::ReadResult<Self> {
        let s = String::codec_read(ops)?;
        Ok(Self::from_str(&s)?)
    }
    fn codec_write<O: azalea_codec::Ops>(&self) -> azalea_codec::error::WriteResult<O> {
        self.to_string().codec_write()
    }
}
impl<R> Debug for TagKey<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TagKey").field(&self.0).finish()
    }
}

impl<R> Display for TagKey<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}
impl FromStr for TagKey {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.strip_prefix('#').ok_or("tag key does not start with #")?;
        Ok(Self::new(s))
    }
}
impl<R: Registry> FromStr for TagKey<R> {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        <TagKey>::from_str(s)?
            .try_to_typed()
            .ok_or("tag key is not valid for the requested registry")
    }
}

// this gets rust to not complain about UnknownRegistry being private, while
// still not allowing anything to be implemented for it :)
mod unknown_registry {
    #[derive(Clone, Default, Copy, Eq, PartialEq, Hash, Ord, PartialOrd)]
    pub struct UnknownRegistry;
}
