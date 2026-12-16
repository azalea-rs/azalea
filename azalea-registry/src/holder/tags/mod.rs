pub mod elements;

use std::{
    fmt::{self, Debug},
    io::{self, Cursor, Write},
    marker::PhantomData,
    mem,
    ops::Index,
    sync::Arc,
};

use azalea_buf::{AzBuf, BufReadError};
use azalea_codec::Codec;
use azalea_core::identifier::Identifier;
use indexmap::{IndexMap, IndexSet};
use tracing::warn;

use crate::{
    Registry,
    holder::{Registries, tags::elements::TagElements},
};

/// The registry tags that a server is using.
///
/// This is backed by an `Arc`, so it's cheap so clone.
///
/// ```
/// # use azalea_registry::{builtin::ItemKind, holder::default::VANILLA_TAGS, tags};
///
/// assert!(VANILLA_TAGS[tags::items::LOGS].contains(&ItemKind::OakLog))
/// ```

#[derive(Clone, Debug, Default, PartialEq, Codec)]
#[codec(transparent)]
pub struct TagContents {
    pub registry_map: Arc<IndexMap<Identifier, Tags>>,
}
#[derive(Clone, Debug, Default, PartialEq, Codec)]
#[codec(transparent)]
pub struct Tags {
    pub tag_map: IndexMap<TagKey, TagElements<UnknownRegistry>>,
}

impl TagContents {
    pub fn new(map: IndexMap<Identifier, Tags>) -> Self {
        Self {
            registry_map: Arc::new(map),
        }
    }

    pub fn extend(&mut self, other: &TagContents) {
        let mut new_map = (*self.registry_map).clone();

        for (k, v) in other.registry_map.iter() {
            new_map
                .entry(k.clone())
                .and_modify(|t| t.extend(v))
                .or_insert_with(|| v.clone());
        }

        *self = Self::new(new_map);
    }
    pub fn get_untyped(
        &self,
        registry: &Identifier,
        tag: &TagKey,
    ) -> Option<&TagElements<UnknownRegistry>> {
        self.registry_map.get(registry)?.tag_map.get(tag)
    }
}
impl Tags {
    pub fn extend(&mut self, other: &Tags) {
        for (k, v) in &other.tag_map {
            self.tag_map
                .entry(k.clone())
                .and_modify(|t| t.extend(v.clone()))
                .or_insert_with(|| v.clone());
        }
    }
}

impl<R: Registry> Index<&TagKey<R>> for TagContents {
    type Output = TagElements<R>;

    /// Returns the contents of a tag.
    ///
    /// If the tag does not exist, an empty [`TypedTagElements`] will be
    /// returned.
    fn index(&self, idx: &TagKey<R>) -> &Self::Output {
        self.get_untyped(&R::NAME, idx.erase_type())
            .and_then(|e| e.resolve())
            .unwrap_or_default()
    }
}

impl AzBuf for TagContents {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let unresolved = TagContentsUnresolved::azalea_read(ctx, buf)?;
        let mut resolved = IndexMap::new();

        let registries = <&Registries>::from(ctx);

        for (registry, registry_tags_unres) in unresolved.registry_map {
            let mut registry_tags = Tags::default();

            for (tag_key, element_ids) in registry_tags_unres.tag_map {
                let mut elements = Vec::new();
                let mut invalid_ids = Vec::new();
                for id in element_ids.ids {
                    let element = registries.contents.protocol_id_to_identifier(&registry, id);
                    let Some(element) = element else {
                        invalid_ids.push(id);
                        continue;
                    };
                    elements.push(element);
                }
                if !invalid_ids.is_empty() {
                    warn!("got TagElements with invalid element ids {invalid_ids:?}");
                }

                registry_tags
                    .tag_map
                    .insert(tag_key, TagElements::try_from(elements)?);
            }

            resolved.insert(registry, registry_tags);
        }

        Ok(TagContents::new(resolved))
    }

    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        let mut unresolved = TagContentsUnresolved::default();

        let registries = <&Registries>::from(ctx);

        for (registry, registry_tags) in self.registry_map.iter() {
            let mut registry_tags_unres = TagsUnresolved::default();

            for (tag_key, elements) in &registry_tags.tag_map {
                let mut ids = IndexSet::new();
                let mut invalid_els = Vec::new();
                for element in elements.iter() {
                    let id = registries
                        .contents
                        .identifier_to_protocol_id(registry, element);
                    let Some(id) = id else {
                        invalid_els.push(element);
                        continue;
                    };
                    ids.insert(id);
                }
                if !invalid_els.is_empty() {
                    warn!("writing TagElements with invalid elements {invalid_els:?}");
                }
                registry_tags_unres
                    .tag_map
                    .insert(tag_key.clone(), TagElementsUnresolved { ids });
            }

            unresolved
                .registry_map
                .insert(registry.clone(), registry_tags_unres);
        }

        unresolved.azalea_write(ctx, buf)
    }
}

#[derive(Clone, Debug, Default, PartialEq, AzBuf)]
struct TagContentsUnresolved {
    registry_map: IndexMap<Identifier, TagsUnresolved>,
}
#[derive(Clone, Debug, Default, PartialEq, AzBuf)]
struct TagsUnresolved {
    tag_map: IndexMap<TagKey, TagElementsUnresolved>,
}
#[derive(Clone, Debug, PartialEq, AzBuf)]
struct TagElementsUnresolved {
    #[var]
    ids: IndexSet<u32>,
}

/// A reference to a tag, like `minecraft:planks`.
///
/// The inner identifier does not have a leading `#`, although the [`Codec`]
/// string representation does prefixed it with a leading `#`.
#[derive(Clone, PartialEq, AzBuf, Eq, Hash)]
#[repr(C)]
pub struct TagKey<R = UnknownRegistry>(pub Identifier, PhantomData<R>);

impl<R: Registry> TagKey<R> {
    pub fn new(s: impl Into<String>) -> Self {
        Self(Identifier::new(s), PhantomData)
    }
    pub const fn const_new(s: &'static str) -> Self {
        Self(Identifier::const_new(s), PhantomData)
    }
    pub fn erase_type(&self) -> &TagKey {
        // SAFETY: we're transmuting to another TagKey with (maybe) different
        // generics. it's marked with #[repr(C)] to ensure the layouts are
        // well-defined, just in case.
        unsafe { mem::transmute::<&TagKey<R>, &TagKey<UnknownRegistry>>(self) }
    }

    #[deprecated = "replaced with `VANILLA_TAGS[key].contains(...)`."]
    pub fn contains(&self, _: !) -> ! {
        unimplemented!()
    }
}

impl<R: Registry> Codec for TagKey<R> {
    fn codec_read<O: azalea_codec::Ops>(ops: &O) -> azalea_codec::error::ReadResult<Self> {
        let s = String::codec_read(ops)?;
        let Some(s) = s.strip_prefix('#') else {
            return Err(azalea_codec::error::ReadError::custom(
                "tag ke does not start with #",
            ));
        };
        Ok(Self::new(s))
    }
    fn codec_write<O: azalea_codec::Ops>(&self) -> azalea_codec::error::WriteResult<O> {
        format!("#{}", self.0).codec_write()
    }
}
impl<R> Debug for TagKey<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TagKey").field(&self.0).finish()
    }
}

#[derive(AzBuf, PartialEq, Eq, PartialOrd, Ord, Clone, Hash, Debug)]
pub struct UnknownRegistry(Identifier);
impl Registry for UnknownRegistry {
    const NAME: Identifier = Identifier::const_new("azalea:unknown");
    fn from_id(_ctx: azalea_buf::Ctx, _id: u32) -> Result<Self, BufReadError> {
        unimplemented!()
    }
    fn to_id(&self, _ctx: azalea_buf::Ctx) -> io::Result<u32> {
        unimplemented!()
    }
}
impl From<Identifier> for UnknownRegistry {
    fn from(ident: Identifier) -> Self {
        Self(ident)
    }
}
impl From<UnknownRegistry> for Identifier {
    fn from(r: UnknownRegistry) -> Self {
        r.0
    }
}
