use std::mem;

use azalea_core::identifier::Identifier;

use crate::{
    Registry,
    holder::tags::{
        elements::TagElements,
        untyped::registry::{UntypedRegistry, UntypedRegistryEnumRef},
    },
};

// calling PartialEq on this is a bit silly (because it's technically possible
// to return true when comparing differing registries, but whatever)
#[derive(Clone, PartialEq, Debug, Default)]
#[repr(C)]
pub struct UntypedTagElements {
    entries: Vec<UntypedRegistry>,
}

impl UntypedTagElements {
    pub fn new<R: Registry>(idents: Vec<Identifier>) -> Option<Self> {
        Some(Self::new_from_typed::<R>(
            idents
                .into_iter()
                .map(|i| R::try_from(i).ok())
                .collect::<Option<_>>()?,
        ))
    }
    /// Create a new [`UntypedTagElements`] from the given registry name and
    /// identifiers.
    ///
    /// If the tag key is not a vanilla tag, or if any of the identifiers are
    /// invalid for this registry, `None` will be returned.
    pub fn new_from_registry(registry: &Identifier, idents: Vec<Identifier>) -> Option<Self> {
        crate::tags::untyped_elements_from_registry(registry, idents)
    }
    pub fn new_from_typed<R: Registry>(t: Vec<R>) -> Self {
        let mut entries = t
            .into_iter()
            .map(|r| r.into_untyped_registry())
            .collect::<Vec<UntypedRegistry>>();
        // must be sorted for binary search to work
        entries.sort();
        Self { entries }
    }

    pub fn resolve<R: Registry>(self) -> Vec<R> {
        self.entries.into_iter().map(|r| r.resolve::<R>()).collect()
    }
    pub fn resolve_cloned<R: Registry>(&self) -> Vec<R> {
        self.entries
            .iter()
            .map(|r| r.clone().resolve::<R>())
            .collect()
    }
    /// Resolve this registry set into a list of identifiers.
    ///
    /// Returns `None` if the tag key does not correspond to a vanilla registry,
    /// or if it's invalid for this [`UntypedTagElements`].
    pub fn into_identifiers_from_registry_name(
        self,
        registry: &Identifier,
    ) -> Option<Vec<Identifier>> {
        crate::tags::untyped_elements_into_idents(registry, self)
    }
    pub fn into_identifiers<R: Registry>(self) -> Vec<Identifier> {
        self.resolve::<R>().into_iter().map(Into::into).collect()
    }

    // we better hope this other UntypedTagElements is the same registry,
    // because otherwise we'll end up in an invalid state (tho it'll probably
    // just panic instead of being UB)
    pub fn extend(&mut self, other: UntypedTagElements) {
        self.entries.extend(other.entries);
        self.entries.sort();
        self.entries.dedup();
    }

    pub(crate) fn find(&self, value: UntypedRegistryEnumRef<'_>) -> Option<usize> {
        // TODO: tune this number; when does binary search actually start making
        // a difference?
        if self.entries.len() > 64 {
            self.binary_search_find(value)
        } else {
            self.linear_search_find(value)
        }
    }
    pub fn remove(&mut self, value: UntypedRegistryEnumRef<'_>) -> Option<UntypedRegistry> {
        self.entries
            .iter()
            .position(|i| i == &value)
            .map(|index| self.entries.remove(index))
    }

    fn linear_search_find(&self, value: UntypedRegistryEnumRef<'_>) -> Option<usize> {
        self.entries.iter().position(|e| e == &value)
    }
    fn binary_search_find(&self, value: UntypedRegistryEnumRef<'_>) -> Option<usize> {
        self.entries
            // we have to use the PartialOrd implementation because while Rust allows
            // PartialOrd<Other>, it does not allow Ord<Other>.
            .binary_search_by(|r| r.cmp_ref(&value))
            .ok()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Remove all elements from the tag.
    pub fn clear(&mut self) {
        // i think in vanilla this implies that we should be using the tags from
        // the known registries
        self.entries.clear();
    }

    fn assert_valid_for_registry<R: Registry>(&self) {
        for r in &self.entries {
            if let UntypedRegistryEnumRef::Other(_) = r.as_enum() {
                // skip these because identifiers are always valid and we don't
                // want to waste time on them
                continue;
            }
            let _ = r.clone().resolve::<R>();
        }
    }

    /// Converts this untyped registry list to one with a type attached.
    ///
    /// If called with the wrong registry, this will either return incorrect
    /// data or panic. So, don't do that!
    pub fn to_typed<R: Registry>(&self) -> &TagElements<R> {
        self.assert_valid_for_registry::<R>();

        unsafe { self.to_typed_unchecked() }
    }
    /// Converts this untyped registry list to one with a type attached.
    ///
    /// # Safety
    ///
    /// This [`UntypedTagElements`] must've been created with the same registry
    /// that is given to this function.
    pub unsafe fn to_typed_unchecked<R: Registry>(&self) -> &TagElements<R> {
        #[cfg(debug_assertions)]
        self.assert_valid_for_registry::<R>();

        // SAFETY: UntypedTagElements and TagElements always have the same
        // layout (as guaranteed by #[repr(C)] and the fact that TagElements is
        // just a wrapper for UntypedTagElements).
        unsafe { mem::transmute::<&Self, &TagElements<R>>(self) }
    }
}

impl Default for &UntypedTagElements {
    fn default() -> Self {
        static REF: UntypedTagElements = UntypedTagElements {
            entries: Vec::new(),
        };
        &REF
    }
}
