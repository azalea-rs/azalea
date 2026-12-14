use std::io::{self, Cursor, Write};

use azalea_buf::{AzBuf, BufReadError};
use azalea_codec::Codec;
use azalea_core::identifier::Identifier;
use indexmap::{IndexMap, IndexSet};
use tracing::warn;

use crate::holder::Registries;

#[derive(Clone, Debug, Default, PartialEq, Codec)]
#[codec(transparent)]
pub struct TagContents {
    pub registry_map: IndexMap<Identifier, Tags>,
}
#[derive(Clone, Debug, Default, PartialEq, Codec)]
#[codec(transparent)]
pub struct Tags {
    pub tag_map: IndexMap<TagKey, TagElements>,
}
#[derive(Clone, Debug, PartialEq, Codec)]
#[codec(transparent)]
pub struct TagElements {
    pub idents: IndexSet<Identifier>,
}

impl TagContents {
    pub fn extend(&mut self, other: &TagContents) {
        for (k, v) in &other.registry_map {
            self.registry_map
                .entry(k.clone())
                .and_modify(|t| t.extend(v))
                .or_insert_with(|| v.clone());
        }
    }
}
impl Tags {
    pub fn extend(&mut self, other: &Tags) {
        for (k, v) in &other.tag_map {
            self.tag_map
                .entry(k.clone())
                .and_modify(|t| t.idents.extend(v.idents.clone()))
                .or_insert_with(|| v.clone());
        }
    }
}

impl AzBuf for TagContents {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let unresolved = TagContentsUnresolved::azalea_read(ctx, buf)?;
        let mut resolved = TagContents::default();

        let registries = <&Registries>::from(ctx);

        for (registry, registry_tags_unres) in unresolved.registry_map {
            let mut registry_tags = Tags::default();

            for (tag_key, element_ids) in registry_tags_unres.tag_map {
                let mut elements = IndexSet::new();
                let mut invalid_ids = Vec::new();
                for id in element_ids.ids {
                    let element = registries.contents.protocol_id_to_identifier(&registry, id);
                    let Some(element) = element else {
                        invalid_ids.push(id);
                        continue;
                    };
                    elements.insert(element);
                }
                if !invalid_ids.is_empty() {
                    warn!("got TagElements with invalid element ids {invalid_ids:?}");
                }

                registry_tags
                    .tag_map
                    .insert(tag_key, TagElements { idents: elements });
            }

            resolved.registry_map.insert(registry, registry_tags);
        }

        Ok(resolved)
    }

    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        let mut unresolved = TagContentsUnresolved::default();

        let registries = <&Registries>::from(ctx);

        for (registry, registry_tags) in &self.registry_map {
            let mut registry_tags_unres = TagsUnresolved::default();

            for (tag_key, elements) in &registry_tags.tag_map {
                let mut ids = IndexSet::new();
                let mut invalid_els = Vec::new();
                for element in &elements.idents {
                    let id = registries
                        .contents
                        .identifier_to_protocol_id(&registry, &element);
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
#[derive(Clone, Debug, PartialEq, AzBuf, Eq, Hash)]
pub struct TagKey(pub Identifier);

impl Codec for TagKey {
    fn codec_read<O: azalea_codec::Ops>(ops: &O) -> azalea_codec::error::ReadResult<Self> {
        let s = String::codec_read(ops)?;
        let Some(s) = s.strip_prefix('#') else {
            return Err(azalea_codec::error::ReadError::custom(
                "tag ke does not start with #",
            ));
        };
        Ok(Self(Identifier::new(s)))
    }
    fn codec_write<O: azalea_codec::Ops>(&self) -> azalea_codec::error::WriteResult<O> {
        format!("#{}", self.0.to_string()).codec_write()
    }
}
