use std::{
    any::type_name,
    cmp,
    fmt::{self, Debug},
    mem::ManuallyDrop,
};

use azalea_core::identifier::Identifier;

use crate::Registry;

// we cannot just derive partialeq/clone/etc on this because that u64 might be a
// pointer
pub struct UntypedRegistry {
    // either an ID with the top bit set, or a pointer to an Identifier
    inner: u64,
}

#[derive(Clone, Debug)]
pub enum UntypedRegistryEnum {
    /// For data registries, this will be an internal enum variant ID.
    Id(u32),
    /// This should only be used when we don't have the identifier as an
    /// existing variant in our enum. For vanilla servers (without datapacks),
    /// this should never be constructed.
    Other(Box<Identifier>),
}
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub enum UntypedRegistryEnumRef<'a> {
    Id(u32),
    Other(&'a Identifier),
}

impl UntypedRegistry {
    unsafe fn from_id_unchecked(inner: u64) -> Self {
        Self { inner }
    }
    pub fn to_enum(self) -> UntypedRegistryEnum {
        // we don't want to drop it at the end since we want the pointer to the
        // Identifier to stay valid
        let s = ManuallyDrop::new(self);

        if s.inner >> 63 == 1 {
            UntypedRegistryEnum::Id(s.inner as u32)
        } else {
            UntypedRegistryEnum::Other(unsafe {
                // convert to usize to handle 32 bit systems, if someone ever
                // wants that for some reason
                Box::from_raw(s.inner as usize as *mut Identifier)
            })
        }
    }
    pub fn as_enum(&self) -> UntypedRegistryEnumRef<'_> {
        if self.inner >> 63 == 1 {
            UntypedRegistryEnumRef::Id(self.inner as u32)
        } else {
            let ident_ptr = &self.inner as *const u64 as *const usize as *const Box<Identifier>;
            let ident_ref = unsafe { &**ident_ptr.as_ref_unchecked() };
            UntypedRegistryEnumRef::Other(ident_ref)
        }
    }

    pub fn id(&self) -> Option<u32> {
        match self.as_enum() {
            UntypedRegistryEnumRef::Id(id) => Some(id),
            _ => None,
        }
    }

    /// Map this untyped registry into a typed one.
    ///
    /// If you use the wrong registry, this will either return incorrect data or
    /// panic.
    pub fn resolve<R: Registry>(self) -> R {
        R::try_from_untyped_registry_enum(self.to_enum()).unwrap_or_else(|| {
            panic!(
                "failed to resolve an untyped registry entry to {}",
                type_name::<R>()
            )
        })
    }

    // Rust doesn't let us implement Ord<Other>, so we just provide this here.
    // we *could* use PartialOrd<Other>, but this would be slightly messier in
    // some places (like when we're binary searching registries).
    pub(crate) fn cmp_ref(&self, other: &UntypedRegistryEnumRef<'_>) -> cmp::Ordering {
        self.as_enum().cmp(other)
    }
}

impl From<UntypedRegistryEnum> for UntypedRegistry {
    fn from(r: UntypedRegistryEnum) -> Self {
        let inner = match r {
            UntypedRegistryEnum::Id(id) => (id as u64) | (1 << 63),
            UntypedRegistryEnum::Other(ident) => Box::into_raw(ident) as usize as u64,
        };
        Self { inner }
    }
}
impl UntypedRegistryEnumRef<'_> {
    pub fn to_owned(&self) -> UntypedRegistryEnum {
        match self {
            Self::Id(id) => UntypedRegistryEnum::Id(*id),
            Self::Other(ident) => UntypedRegistryEnum::Other(Box::new((*ident).clone())),
        }
    }
}

impl Drop for UntypedRegistry {
    fn drop(&mut self) {
        let as_enum = unsafe { UntypedRegistry::from_id_unchecked(self.inner) }.to_enum();
        drop(as_enum)
    }
}

impl Clone for UntypedRegistry {
    fn clone(&self) -> Self {
        self.as_enum().to_owned().into()
    }
}
impl PartialEq for UntypedRegistry {
    fn eq(&self, other: &Self) -> bool {
        self.as_enum() == other.as_enum()
    }
}
impl<'a> PartialEq<UntypedRegistryEnumRef<'a>> for UntypedRegistry {
    fn eq(&self, other: &UntypedRegistryEnumRef<'a>) -> bool {
        &self.as_enum() == other
    }
}
impl Eq for UntypedRegistry {}
impl Ord for UntypedRegistry {
    fn cmp(&self, other: &Self) -> cmp::Ordering {
        self.as_enum().cmp(&other.as_enum())
    }
}
impl PartialOrd for UntypedRegistry {
    fn partial_cmp(&self, other: &Self) -> Option<cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Debug for UntypedRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.as_enum() {
            UntypedRegistryEnumRef::Id(id) => f.debug_tuple("UntypedRegistry").field(&id).finish(),
            UntypedRegistryEnumRef::Other(ident) => f
                .debug_tuple("UntypedRegistry")
                .field(&ident.to_string())
                .finish(),
        }
    }
}
