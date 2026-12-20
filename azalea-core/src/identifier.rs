//! An arbitrary identifier or resource location.

use core::str;
use std::{
    borrow::Cow,
    cmp,
    fmt::{self, Debug, Display},
    hash::{Hash, Hasher},
    io::{self, Cursor, Write},
    mem::ManuallyDrop,
    num::NonZeroUsize,
    ptr,
    str::FromStr,
    sync::Arc,
};

use azalea_buf::{AzBuf, BufReadError};
use azalea_codec::{Codec, error::ReadError};
use tracing::warn;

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
pub struct Identifier {
    /// Identifiers are represented as a tagged fat pointer. It's either a
    /// `&'static str`, or an `Arc<str>`.
    ///
    /// Metadata layout:
    ///
    /// - *bit 63*: variant. 0 = static, 1 = owned
    /// - *bits 16..=31*: colon index (15 bits total). 0 = not present
    /// - *bits 0..=14*: length (15 bits total)
    metadata: u64,
    /// Either a pointer to a static string, or the pointer from
    /// `Arc::into_inner`.
    ptr: *const u8,
}
const _: () = assert!(size_of::<Identifier>() == 16);

const MAX_LEN: usize = 32767;

#[derive(Clone)]
enum IdentifierEnum {
    Static {
        colon_idx: Option<NonZeroUsize>,
        inner: &'static str,
    },
    Owned {
        // empty namespaces aren't allowed, so NonZero is fine
        colon_idx: Option<NonZeroUsize>,
        inner: Arc<str>,
    },
}

impl Default for IdentifierEnum {
    fn default() -> Self {
        Self::Static {
            colon_idx: None,
            inner: "",
        }
    }
}
impl Default for Identifier {
    fn default() -> Self {
        Self::from_enum(IdentifierEnum::default()).unwrap()
    }
}

static DEFAULT_NAMESPACE: &str = "minecraft";

impl Identifier {
    /// Create a new identifier from the given string.
    ///
    /// ```
    /// # use azalea_core::identifier::Identifier;
    /// assert_eq!(
    ///     Identifier::new("example"),
    ///     Identifier::new("minecraft:example")
    /// );
    /// assert_ne!(
    ///     Identifier::new("azalea:example"),
    ///     Identifier::new("minecraft:example")
    /// );
    /// ```
    pub fn new(s: impl Into<String>) -> Self {
        let s = s.into();
        let (colon_idx, s) = find_colon_index(&s);
        let inner = Arc::<str>::from(s);
        let i = Self::from_enum(IdentifierEnum::Owned {
            colon_idx,
            inner: inner.clone(),
        });
        if let Some(i) = i {
            i
        } else {
            warn!("got invalid identifier {inner:?}");
            Identifier::default()
        }
    }
    /// Create a new identifier from the given static string.
    ///
    /// This should generally be preferred to [`Self::new`] if you're making an
    /// [`Identifier`] statically.
    ///
    /// This will fail to compile if the identifier is invalid.
    pub const fn const_new(s: &'static str) -> Self {
        assert!(s.is_ascii());
        let inner = maybe_strip_default_namespace(s);

        let (colon_idx, inner) = find_colon_index(inner);
        if !Self::validate(inner.len(), colon_idx) {
            panic!("invalid identifier");
        }

        unsafe { Self::from_raw_parts(false, colon_idx, inner.len(), inner.as_ptr()) }
    }

    #[inline]
    const fn colon_index(&self) -> Option<NonZeroUsize> {
        let colon_index = ((self.metadata >> 16) & 0xffff) as usize;
        NonZeroUsize::new(colon_index)
    }
    #[inline]
    const fn inner_len(&self) -> usize {
        (self.metadata & 0xffff) as usize
    }
    #[inline]
    const fn inner_as_slice(&self) -> &str {
        // SAFETY: the pointer was originally created in `Self::from_raw_parts`,
        // where we store the length alongside the pointer.
        unsafe { self.inner_as_ptr().as_ref_unchecked() }
    }
    #[inline]
    const fn inner_as_ptr(&self) -> *const str {
        // this pointer was created in `Self::from_raw_parts`.
        let len = self.inner_len();
        ptr::slice_from_raw_parts(self.ptr, len) as *const str
    }

    /// If this returns true then we're using the owned (`Arc<str>`)
    /// representation, otherwise it's the `&'static str` one.
    fn is_owned(&self) -> bool {
        (self.metadata >> 63) & 1 != 0
    }

    /// Like [`Self::clone_to_enum`], but without the cloning part.
    ///
    /// # Safety
    ///
    /// This function will not increment the reference count on the `Arc`, which
    /// could lead to a double free if we drop `self`.
    unsafe fn ref_into_enum(&self) -> IdentifierEnum {
        let colon_idx = self.colon_index();
        let ptr = self.inner_as_ptr();

        // surely this is safe :clueless:
        if !self.is_owned() {
            let inner = unsafe { ptr.as_ref_unchecked() };
            IdentifierEnum::Static { colon_idx, inner }
        } else {
            // SAFETY: So, the way Arc::from_raw works, is that the Arc metadata
            // is stored right before the pointer in memory. When we call
            // from_raw, it just moves the pointer back to get the Arc metadata.
            // We must've created this pointer originally in `Self::from_enum`
            // or `Self::clone_to_enum` through `Arc::into_raw`. Using
            // `Arc::into_raw` ensures that the pointer is pointing to the data,
            // and that behind it is the metadata.
            let inner = unsafe { Arc::from_raw(ptr) };
            IdentifierEnum::Owned { colon_idx, inner }
        }
    }

    fn clone_to_enum(&self) -> IdentifierEnum {
        // Since we're cloning *and* keeping a reference to the original `Arc`
        // around, we want to make sure that we increment the reference
        // count by 1. If we didn't use a ManuallyDrop, then we wouldn't
        // really be able to increment the reference count and the clone
        // call wouldn't accomplish anything.
        ManuallyDrop::into_inner(ManuallyDrop::new(unsafe { self.ref_into_enum() }).clone())
    }

    fn from_enum(e: IdentifierEnum) -> Option<Self> {
        Some(match e {
            IdentifierEnum::Static { colon_idx, inner } => {
                let len = inner.len();
                if !Self::validate(inner.len(), colon_idx) {
                    return None;
                }

                let ptr = inner.as_ptr();
                unsafe { Self::from_raw_parts(false, colon_idx, len, ptr) }
            }
            IdentifierEnum::Owned { colon_idx, inner } => {
                let len = inner.len();
                if !Self::validate(inner.len(), colon_idx) {
                    return None;
                }

                let str_ptr = Arc::into_raw(inner);
                // don't store it as a fat pointer since we already store the
                // length in the metadata
                let ptr = str_ptr as *const u8;
                unsafe { Self::from_raw_parts(true, colon_idx, len, ptr) }
            }
        })
    }

    const fn validate(len: usize, colon_idx: Option<NonZeroUsize>) -> bool {
        if len > MAX_LEN {
            return false;
        }
        let colon_idx = if let Some(idx) = colon_idx {
            NonZeroUsize::get(idx)
        } else {
            0
        };

        colon_idx <= len
    }

    /// Create a new `Identifier` from the given raw parts.
    ///
    /// # Safety
    ///
    /// The pointer and length must correspond to a valid UTF-8 string.
    #[inline]
    const unsafe fn from_raw_parts(
        is_owned: bool,
        colon_idx: Option<NonZeroUsize>,
        len: usize,
        ptr: *const u8,
    ) -> Self {
        let colon_idx = if let Some(idx) = colon_idx {
            NonZeroUsize::get(idx)
        } else {
            0
        };

        let mut metadata = 0;
        metadata |= (is_owned as u64) << 63;
        metadata |= (colon_idx as u64) << 16;
        metadata |= len as u64;
        Self { metadata, ptr }
    }

    /// Returns whether the `Identifier` contains only allowed characters.
    ///
    /// Note that since this is typically not checked on creation of an
    /// identifier (other than when parsing, in certain cases), it is possible
    /// for invalid identifiers to exist.
    ///
    /// Also see [`Self::checked_new`].
    pub fn is_valid(&self) -> bool {
        self.inner_as_slice().is_ascii()
            && is_valid_namespace(self.namespace())
            && is_valid_path(self.path())
    }
    /// Create a new identifier, or `None` if it's invalid.
    pub fn checked_new(i: impl Into<String>) -> Option<Self> {
        let i = i.into();
        if i.len() > MAX_LEN {
            return None;
        }
        let i = Self::new(i);
        if i.is_valid() { Some(i) } else { None }
    }

    pub fn new_from_parts(namespace: &str, path: &str) -> Self {
        Self::new(format!("{namespace}:{path}"))
    }

    pub const fn namespace(&self) -> &str {
        let (colon_idx, inner) = self.as_ref();
        if let Some(colon_idx) = colon_idx {
            inner.split_at(colon_idx.get()).0
        } else {
            DEFAULT_NAMESPACE
        }
    }
    pub const fn path(&self) -> &str {
        let (colon_idx, inner) = self.as_ref();
        if let Some(colon_idx) = colon_idx {
            inner.split_at(colon_idx.get() + 1).1
        } else {
            inner
        }
    }
    /// Returns the location of the colon if present, and the identifier as its
    /// internal string representation.
    pub const fn as_ref(&self) -> (Option<NonZeroUsize>, &str) {
        let colon_idx = self.colon_index();
        let inner = self.inner_as_slice();
        (colon_idx, inner)
    }

    /// Returns a fully-qualified identifier string with both namespace and
    /// path.
    pub fn to_cow<'a>(&'a self) -> Cow<'a, str> {
        let (colon_idx, inner) = self.as_ref();
        if colon_idx.is_some() {
            Cow::Borrowed(inner)
        } else {
            Cow::Owned(format!("{DEFAULT_NAMESPACE}:{inner}"))
        }
    }
}

const fn find_colon_index(s: &str) -> (Option<NonZeroUsize>, &str) {
    let bytes = s.as_bytes();
    let mut idx = 0;
    while idx < bytes.len() {
        if bytes[idx] == b':' {
            if idx == 0 {
                return (None, s.split_at(1).1);
            }
            return (NonZeroUsize::new(idx), s);
        }
        idx += 1;
    }
    (None, s)
}

/// Remove the `minecraft:` prefix if present, which allows us for slightly more
/// efficient operations with our [`Identifier`]s.
const fn maybe_strip_default_namespace(s: &str) -> &str {
    let bytes = s.as_bytes();
    let default_prefix = b"minecraft:";
    if bytes.len() < default_prefix.len() {
        return s;
    }

    let mut idx = 0;
    let mut is_default_namespace = true;
    while idx < default_prefix.len() {
        if bytes[idx] != default_prefix[idx] {
            is_default_namespace = false;
        }
        idx += 1;
    }

    if is_default_namespace {
        s.split_at(default_prefix.len()).1
    } else {
        s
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
        // check path first so if the compiler cares about ordering (which may
        // or may not be the case) then it'll exit earlier on the part that's
        // more likely to mismatch
        self.path() == other.path() && self.namespace() == other.namespace()
    }
}
impl Eq for Identifier {}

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
        write!(f, "{}:{}", self.namespace(), self.path())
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
impl Clone for Identifier {
    fn clone(&self) -> Self {
        Self::from_enum(self.clone_to_enum().clone()).unwrap()
    }
}
impl Drop for Identifier {
    fn drop(&mut self) {
        // SAFETY: we're not going to keep using self so this is fine
        let as_enum = unsafe { self.ref_into_enum() };
        drop(as_enum);
    }
}

// SAFETY: it contains either an Arc<str> or &'static str, which are both
// Send+Sync
unsafe impl Send for Identifier {}
unsafe impl Sync for Identifier {}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! test_ident {
        ($inner:expr, $namespace:expr, $path:expr) => {
            let a = Identifier::new($inner);
            assert_eq!(a.namespace(), $namespace);
            assert_eq!(a.path(), $path);
            // make sure new and const_new are identical
            let b = Identifier::const_new($inner);
            assert_eq!(b.namespace(), $namespace);
            assert_eq!(b.path(), $path);
            assert_eq!(a, b);
        };
    }

    #[test]
    fn basic_ident() {
        test_ident!("abcdef:ghijkl", "abcdef", "ghijkl");
    }
    #[test]
    fn no_namespace() {
        test_ident!("azalea", "minecraft", "azalea");
    }
    #[test]
    fn colon_start() {
        test_ident!(":azalea", "minecraft", "azalea");
    }
    #[test]
    fn colon_end() {
        test_ident!("azalea:", "azalea", "");
    }
    #[test]
    fn empty() {
        test_ident!("", "minecraft", "");
    }
    #[test]
    fn max_len() {
        let inner = "a".repeat(MAX_LEN);
        let string = inner.clone();
        let inner = String::leak(inner);

        {
            let a = Identifier::new(string);
            assert_eq!(a.namespace(), "minecraft");
            assert_eq!(a.path(), inner);
            // this is largely to keep miri happy
            let static_ref = ptr::slice_from_raw_parts(inner.as_ptr(), inner.len());
            let static_ref = unsafe { (static_ref as *const str).as_ref_unchecked() };
            let b = Identifier::const_new(static_ref);
            assert_eq!(b.namespace(), "minecraft");
            assert_eq!(b.path(), inner);
            assert_eq!(a, b);
        }

        // deallocate it now :>
        let _ = unsafe { String::from_raw_parts(inner.as_mut_ptr(), inner.len(), inner.len()) };
    }
    #[test]
    fn more_than_max_len() {
        let inner = "a".repeat(MAX_LEN + 1);
        // our implementation is unspecified past this, just make sure it
        // doesn't panic
        let a = Identifier::new(inner);
        let _ = (a.path(), a.namespace());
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
    #[test]
    fn new_static_identifier() {
        assert_eq!(
            Identifier::const_new("minecraft:test"),
            Identifier::const_new("test")
        );
        assert_eq!(
            Identifier::const_new("minecraft:test").as_ref(),
            (None, "test")
        );
        assert_ne!(
            Identifier::const_new("azalea:test"),
            Identifier::const_new("test")
        );
    }
}
