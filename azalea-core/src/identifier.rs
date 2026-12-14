//! An arbitrary identifier or resource location.

use std::{
    borrow::Cow,
    cmp,
    fmt::{self, Debug, Display},
    hash::{Hash, Hasher},
    io::{self, Cursor, Write},
    num::NonZeroUsize,
    str::FromStr,
    sync::Arc,
};

use azalea_buf::{AzBuf, BufReadError};
use azalea_codec::{Codec, error::ReadError};

/// An identifier, like `minecraft:stone` or `brigadier:number`.
///
/// This type can always be cheaply cloned, as it is represented internally
/// either by an `Arc<str>` or by a `&'static str` (depending on how it was
/// constructed).
///
/// Identifiers are often used by Minecraft for representing registry variants.
///
/// This was formerly called a `ResourceLocation`.
#[doc(alias = "ResourceLocation")]
#[derive(Clone, Eq)]
pub enum Identifier {
    Owned {
        // empty namespaces aren't allowed, so NonZero is fine
        colon_index: Option<NonZeroUsize>,
        inner: Arc<str>,
    },
    Static(StaticIdentifier),
}
const _: () = assert!(size_of::<Identifier>() == 24);

#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub struct StaticIdentifier(
    // this string is required to be include a namespace
    &'static str,
);

impl Default for Identifier {
    fn default() -> Self {
        Self::Static(Default::default())
    }
}
impl Default for StaticIdentifier {
    fn default() -> Self {
        Self("minecraft:")
    }
}

static DEFAULT_NAMESPACE: &str = "minecraft";
// static REALMS_NAMESPACE: &str = "realms";

impl Identifier {
    pub fn new(s: impl Into<String>) -> Self {
        let mut s = s.into();

        let colon_index = s.find(':');
        let colon_index = if let Some(colon_index) = colon_index {
            if colon_index == 0 {
                s = s.split_off(1);
            }
            NonZeroUsize::new(colon_index)
        } else {
            None
        };

        Self::Owned {
            colon_index,
            inner: s.into(),
        }
    }
    /// Returns whether the `Identifier` contains only allowed characters.
    ///
    /// Note that since this is typically not checked on creation of an
    /// identifier (other than when parsing, in certain cases), it is possible
    /// for invalid identifiers to exist.
    ///
    /// Also see [`Self::checked_new`].
    pub fn is_valid(&self) -> bool {
        is_valid_namespace(self.namespace()) && is_valid_path(self.path())
    }
    /// Create a new identifier, or `None` if it's invalid.
    pub fn checked_new(i: impl Into<String>) -> Option<Self> {
        let i = Self::new(i);
        if i.is_valid() { Some(i) } else { None }
    }

    pub fn new_from_parts(namespace: &str, path: &str) -> Self {
        Self::new(format!("{namespace}:{path}"))
    }
    pub const fn const_new(s: &'static str) -> Self {
        Self::Static(StaticIdentifier::new(s))
    }

    pub fn namespace(&self) -> &str {
        match self {
            Self::Owned { colon_index, inner } => {
                if let Some(colon_index) = colon_index {
                    &inner[..colon_index.get()]
                } else {
                    DEFAULT_NAMESPACE
                }
            }
            Self::Static(s) => s.namespace(),
        }
    }
    pub fn path(&self) -> &str {
        match self {
            Self::Owned { colon_index, inner } => {
                if let Some(colon_index) = colon_index {
                    &inner[(colon_index.get() + 1)..]
                } else {
                    inner
                }
            }
            Self::Static(s) => s.path(),
        }
    }

    /// Returns the identifier as it is stored, with a boolean indicating
    /// whether or not there's a namespace present.
    pub fn as_ref(&self) -> (bool, &str) {
        match self {
            Identifier::Owned { colon_index, inner } => (colon_index.is_some(), inner),
            Identifier::Static(s) => (true, s.0),
        }
    }
    /// Returns a fully-qualified identifier string with both namespace and
    /// path.
    pub fn to_cow<'a>(&'a self) -> Cow<'a, str> {
        match self {
            Identifier::Owned { colon_index, inner } => {
                if colon_index.is_some() {
                    Cow::Borrowed(inner)
                } else {
                    Cow::Owned(self.to_string())
                }
            }
            Identifier::Static(s) => Cow::Borrowed(s.0),
        }
    }
}
impl StaticIdentifier {
    pub const fn new(s: &'static str) -> Self {
        let s = Self(s);
        assert!(
            s.is_valid(),
            "static identifier contains invalid characters"
        );
        s
    }
    pub const fn namespace(self) -> &'static str {
        let Some(colon_idx) = self.colon_index() else {
            return DEFAULT_NAMESPACE;
        };
        if let Ok(r) = str::from_utf8(self.0.as_bytes().split_at(colon_idx).0) {
            r
        } else {
            panic!("invalid namespace utf8")
        }
    }
    pub const fn path(self) -> &'static str {
        let Some(colon_idx) = self.colon_index() else {
            return self.0;
        };
        if let Ok(r) = str::from_utf8(self.0.as_bytes().split_at(colon_idx + 1).1) {
            r
        } else {
            panic!("invalid path utf8")
        }
    }
    pub const fn colon_index(self) -> Option<usize> {
        let bytes = self.0.as_bytes();
        assert!(bytes.is_ascii(), "static identifiers must be valid ascii");

        // namespace isn't allowed to be the first character
        let mut idx = 1;
        while idx < bytes.len() {
            if bytes[idx] == b':' {
                return Some(idx);
            }
            idx += 1;
        }
        None
    }
    pub const fn is_valid(&self) -> bool {
        self.0.is_ascii() && is_valid_namespace(self.namespace()) && is_valid_path(self.path())
    }
}

const fn is_valid_namespace(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }

    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if !(c == b'_'
            || c == b'-'
            || c >= b'a' && c <= b'z'
            || c >= b'0' && c <= b'9'
            || c == b'.')
        {
            return false;
        }
        i += 1;
    }
    true
}
const fn is_valid_path(s: &str) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if !(c == b'_'
            || c == b'-'
            || c >= b'a' && c <= b'z'
            || c >= b'0' && c <= b'9'
            || c == b'/'
            || c == b'.')
        {
            return false;
        }
        i += 1;
    }
    true
}

impl PartialEq for Identifier {
    fn eq(&self, other: &Self) -> bool {
        self.namespace() == other.namespace() && self.path() == other.path()
    }
}
impl Hash for Identifier {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let namespace = self.namespace();
        if namespace != DEFAULT_NAMESPACE {
            namespace.hash(state);
        }
        self.path().hash(state);
    }
}

impl Display for Identifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Owned {
                colon_index: None,
                inner,
            } => {
                write!(f, "{DEFAULT_NAMESPACE}:{inner}")
            }
            Self::Owned { inner, .. } => {
                write!(f, "{inner}")
            }
            Self::Static(s) => Display::fmt(s, f),
        }
    }
}
impl Display for StaticIdentifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Display::fmt(self.0, f)
    }
}

impl Debug for Identifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}
impl FromStr for Identifier {
    type Err = &'static str;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Identifier::checked_new(s).ok_or("invalid identifier")
    }
}
impl From<&str> for Identifier {
    fn from(s: &str) -> Self {
        Identifier::new(s)
    }
}
impl From<String> for Identifier {
    fn from(s: String) -> Self {
        Identifier::new(s)
    }
}

impl AzBuf for Identifier {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let location_string = String::azalea_read(ctx, buf)?;
        Identifier::checked_new(&location_string)
            .ok_or_else(|| BufReadError::custom("invalid identifier"))
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        self.to_string().azalea_write(ctx, buf)
    }
}

impl Codec for Identifier {
    fn codec_read<O: azalea_codec::Ops>(ops: &O) -> azalea_codec::error::ReadResult<Self> {
        ops.get_string()?.parse().map_err(ReadError::custom)
    }
    fn codec_write<O: azalea_codec::Ops>(&self) -> azalea_codec::error::WriteResult<O> {
        self.to_string().codec_write()
    }
}
impl PartialOrd for Identifier {
    fn partial_cmp(&self, other: &Self) -> Option<cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Identifier {
    fn cmp(&self, other: &Self) -> cmp::Ordering {
        self.to_cow().cmp(&other.to_cow())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_identifier() {
        let r = Identifier::new("abcdef:ghijkl");
        assert_eq!(r.namespace(), "abcdef");
        assert_eq!(r.path(), "ghijkl");
    }
    #[test]
    fn no_namespace() {
        let r = Identifier::new("azalea");
        assert_eq!(r.namespace(), "minecraft");
        assert_eq!(r.path(), "azalea");
    }
    #[test]
    fn colon_start() {
        let r = Identifier::new(":azalea");
        assert_eq!(r.namespace(), "minecraft");
        assert_eq!(r.path(), "azalea");
    }
    #[test]
    fn colon_end() {
        let r = Identifier::new("azalea:");
        assert_eq!(r.namespace(), "azalea");
        assert_eq!(r.path(), "");
    }

    #[test]
    fn azbuf_identifier() {
        let ctx = Default::default();

        let mut buf = Vec::new();
        Identifier::new("minecraft:dirt")
            .azalea_write(ctx, &mut buf)
            .unwrap();

        let mut buf = Cursor::new(&buf[..]);

        assert_eq!(
            Identifier::azalea_read(Default::default(), &mut buf).unwrap(),
            Identifier::new("minecraft:dirt")
        );
    }
}
