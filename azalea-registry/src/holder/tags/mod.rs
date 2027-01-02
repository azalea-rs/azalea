pub mod elements;
pub mod key;
pub mod untyped;

use std::{
    fmt::Debug,
    io::{self, Cursor, Write},
    mem,
    ops::Index,
    sync::Arc,
};

use azalea_buf::{AzBuf, BufReadError};
use azalea_codec::{Codec, impl_codec_from};
use azalea_core::identifier::Identifier;
use indexmap::IndexMap;
use rustc_hash::FxBuildHasher;
use tracing::warn;

use crate::{
    Registry,
    holder::{
        Registries,
        tags::{elements::TagElements, key::TagKey, untyped::elements::UntypedTagElements},
    },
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

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TagContents {
    // this one is faster as a linear search, while Tags is faster as a hashmap
    registry_map_sorted: Arc<Vec<(Identifier, Tags)>>,
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Tags {
    tag_map: IndexMap<TagKey, UntypedTagElements, FxBuildHasher>,
}

impl TagContents {
    pub fn new(mut map: Vec<(Identifier, Tags)>) -> Self {
        map.sort_by(|(a, _), (b, _)| a.cmp(b));
        Self {
            registry_map_sorted: Arc::new(map),
        }
    }

    pub fn extend(&mut self, other: TagContents) {
        let mut concatenated = Vec::new();
        concatenated.extend((*self.registry_map_sorted).clone());
        concatenated.extend((*other.registry_map_sorted).clone());
        concatenated.sort_by(|(a, _), (b, _)| a.cmp(b));

        let mut new = Vec::<(Identifier, Tags)>::new();
        for (k, v) in concatenated {
            if let Some((last_k, last_v)) = new.last_mut()
                && &k == last_k
            {
                last_v.extend(v);
                continue;
            }
            new.push((k, v))
        }

        *self = Self::new(new);
    }

    pub fn get_untyped(&self, registry: &Identifier, tag: &TagKey) -> Option<&UntypedTagElements> {
        self.registry_map_sorted
            .iter()
            .find(|(k, _)| k == registry)?
            .1
            .get(tag)
    }
    pub fn get<R: Registry>(&self, tag: &TagKey<R>) -> Option<&TagElements<R>> {
        self.get_untyped(&R::NAME, tag.erase_type())
            // SAFETY: we ensure that invalid typed `TagKey`s are impossible to construct, so the
            // Registry can safely be assumed to be correct here
            .map(|r| unsafe { r.to_typed_unchecked::<R>() })
    }

    pub fn iter(&self) -> std::slice::Iter<'_, (Identifier, Tags)> {
        self.registry_map_sorted.iter()
    }
}
impl Tags {
    pub fn new(map: Vec<(TagKey, UntypedTagElements)>) -> Self {
        Self {
            tag_map: map.into_iter().collect(),
        }
    }
    pub fn extend(&mut self, other: Tags) {
        let mut concatenated = Vec::new();
        concatenated.extend(mem::take(&mut self.tag_map));
        concatenated.extend(other.tag_map);
        concatenated.sort_by(|(a, _), (b, _)| a.cmp(b));

        let mut new = Vec::<(TagKey, UntypedTagElements)>::new();
        for (k, v) in concatenated {
            if let Some((last_k, last_v)) = new.last_mut()
                && &k == last_k
            {
                last_v.extend(v);
                continue;
            }
            new.push((k, v))
        }

        *self = Self::new(new);
    }
    pub fn get(&self, key: &TagKey) -> Option<&UntypedTagElements> {
        self.tag_map.get(key)
    }

    /// Empty the elements of every tag in this map.
    ///
    /// This is used when sending tags for a synchronized registry over the
    /// network.
    pub fn empty_elements(mut self) -> Self {
        for (_, v) in &mut self.tag_map {
            v.clear();
        }
        self
    }
}

impl<R: Registry> Index<&TagKey<R>> for TagContents {
    type Output = TagElements<R>;

    /// Returns the contents of a tag.
    ///
    /// If the tag does not exist, an empty [`TagElements`] will be returned.
    fn index(&self, idx: &TagKey<R>) -> &Self::Output {
        self.get(idx)
            // this will happen if we just weren't sent the tag
            .unwrap_or_default()
    }
}

impl AzBuf for TagContents {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let unresolved = TagContentsUnresolved::azalea_read(ctx, buf)?;
        let mut resolved = Vec::new();

        let registries = <&Registries>::from(ctx);

        for (registry, registry_tags_unres) in unresolved.registry_map {
            let mut registry_tags = Vec::new();

            for (tag_key, element_ids) in registry_tags_unres.tag_map {
                let mut idents = Vec::new();

                let mut invalid_ids = Vec::new();
                for id in element_ids.ids {
                    let ident = registries.contents.protocol_id_to_identifier(&registry, id);
                    let Some(element) = ident else {
                        invalid_ids.push(id);
                        continue;
                    };
                    idents.push(element);
                }

                if !invalid_ids.is_empty() {
                    warn!(
                        "got TagElements with invalid element IDs on registry {registry}: {invalid_ids:?}"
                    );
                }
                let Some(elements) = UntypedTagElements::new_from_registry(&registry, idents)
                else {
                    warn!("got TagElements with invalid registry or identifiers: {registry:?}");
                    continue;
                };

                registry_tags.push((tag_key, elements));
            }

            resolved.push((registry, Tags::new(registry_tags)));
        }

        Ok(TagContents::new(resolved))
    }

    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        let mut unresolved = TagContentsUnresolved::default();

        let registries = <&Registries>::from(ctx);

        for (registry, registry_tags) in self.registry_map_sorted.iter() {
            let mut registry_tags_unres = AzBufTags::default();

            for (tag_key, elements) in &registry_tags.tag_map {
                let mut ids = Vec::new();
                // this could probably be optimized to make it not have to be
                // converted for Identifiers most of the time but like it's
                // probably fine and this makes the code simpler anyways
                let Some(idents) = elements
                    .clone()
                    .into_identifiers_from_registry_name(registry)
                else {
                    warn!("writing TagElements with invalid elements for registry {registry}");
                    continue;
                };
                for ident in idents {
                    let id = registries
                        .contents
                        .identifier_to_protocol_id(registry, &ident);
                    let Some(id) = id else {
                        // this is probably actually just unreachable because
                        // the check above should catch these
                        warn!(
                            "writing TagElements for registry {registry} with invalid element {ident}"
                        );
                        continue;
                    };
                    ids.push(id);
                }
                registry_tags_unres
                    .tag_map
                    .insert(tag_key.clone(), AzBufTagElements { ids });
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
    registry_map: IndexMap<Identifier, AzBufTags>,
}
#[derive(Clone, Debug, Default, PartialEq, AzBuf)]
struct AzBufTags {
    tag_map: IndexMap<TagKey, AzBufTagElements>,
}
#[derive(Clone, Debug, PartialEq, AzBuf)]
struct AzBufTagElements {
    #[var]
    ids: Vec<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Codec)]
#[codec(transparent)]
struct TagContentsCodec {
    registry_map: IndexMap<Identifier, TagsCodec>,
}
#[derive(Clone, Debug, Default, PartialEq, Codec)]
#[codec(transparent)]
struct TagsCodec {
    tag_map: IndexMap<TagKey, Vec<Identifier>>,
}
impl_codec_from!(TagContents, TagContentsCodec, struct IncompleteTags);
impl TryFrom<TagContentsCodec> for TagContents {
    type Error = String;
    fn try_from(t: TagContentsCodec) -> Result<Self, Self::Error> {
        let mut registry_map = Vec::new();
        for (registry, tags) in t.registry_map {
            let mut tag_map = Vec::new();
            for (key, idents) in tags.tag_map {
                let value = UntypedTagElements::new_from_registry(&registry, idents)
                    .ok_or("encountered invalid TagKey while decoding Tags")?;
                tag_map.push((key, value));
            }
            registry_map.push((registry, Tags::new(tag_map)));
        }
        Ok(TagContents::new(registry_map))
    }
}
impl From<TagContents> for TagContentsCodec {
    fn from(t: TagContents) -> Self {
        let mut registry_map = IndexMap::new();
        for (registry, tags) in t.registry_map_sorted.iter() {
            let mut tag_map = IndexMap::new();
            for (key, elements) in &tags.tag_map {
                let (key, elements) = (key.clone(), elements.clone());
                if let Some(idents) = elements.into_identifiers_from_registry_name(registry) {
                    tag_map.insert(key, idents);
                } else {
                    warn!("encountered invalid TagKey while encoding Tags")
                }
            }
            registry_map.insert(registry.clone(), TagsCodec { tag_map });
        }
        TagContentsCodec { registry_map }
    }
}
