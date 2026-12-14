use std::sync::LazyLock;

use azalea_codec::Codec;
use azalea_core::identifier::Identifier;
use indexmap::{IndexMap, IndexSet};

use crate::holder::{
    Registries, RegistryContents,
    tags::{TagContents, TagElements, TagKey, Tags},
};

fn uncached_read_default_registries() -> RegistryContents {
    let data = include_str!("registries.json");
    let mut data = data.to_owned().into_bytes();

    // serde_json instead of simd_json because of https://github.com/simd-lite/simd-json/issues/378
    let json = serde_json::from_slice::<serde_json::Value>(&mut data).unwrap();

    RegistryContents::codec_read(&json).unwrap()
}

fn uncached_read_default_tags() -> TagContents {
    let data = include_str!("tags.json");
    let mut data = data.to_owned().into_bytes();
    let json = serde_json::from_slice::<serde_json::Value>(&mut data).unwrap();
    let builder = TagBuilders::codec_read(&json).unwrap();

    let mut contents = TagContents::default();

    for (registry, builder_tags) in builder.0 {
        let mut tag_map = IndexMap::new();

        for builder_tag in builder_tags.0.keys().cloned() {
            // do this to make sure that tags that reference other tags work
            // correctly
            let elements = builder_tags.resolve(&builder_tag);
            tag_map.insert(builder_tag, elements);
        }

        contents.registry_map.insert(registry, Tags { tag_map });
    }

    contents
}

pub static DEFAULT_VANILLA_SERVER_REGISTRY_CONTENTS: LazyLock<RegistryContents> =
    LazyLock::new(uncached_read_default_registries);
pub static DEFAULT_VANILLA_SERVER_TAGS: LazyLock<TagContents> =
    LazyLock::new(uncached_read_default_tags);

pub static DEFAULT_VANILLA_SERVER_REGISTRIES: LazyLock<Registries> = LazyLock::new(|| Registries {
    contents: DEFAULT_VANILLA_SERVER_REGISTRY_CONTENTS.clone(),
    tags: DEFAULT_VANILLA_SERVER_TAGS.clone(),
});

#[derive(Codec)]
struct TagBuilders(IndexMap<Identifier, TagBuilder>);
#[derive(Codec, Clone)]
struct TagBuilder(IndexMap<TagKey, Vec<TagBuilderEntry>>);
#[derive(Codec, Clone)]
enum TagBuilderEntry {
    TagKey(TagKey),
    Element(Identifier),
}

// this exists because tags are allowed to reference each other
impl TagBuilder {
    fn resolve(&self, key: &TagKey) -> TagElements {
        let mut idents = IndexSet::new();

        for entry in self
            .0
            .get(key)
            .unwrap_or_else(|| panic!("unknown key {key:?}"))
        {
            match entry {
                TagBuilderEntry::TagKey(inner_key) => {
                    // if we have two tags referencing each other than yeah,
                    // this will stack overflow. we only use this for trusted
                    // data tho, so it's fine!
                    idents.extend(self.resolve(inner_key).idents);
                }
                TagBuilderEntry::Element(ident) => {
                    idents.insert(ident.clone());
                }
            }
        }

        TagElements { idents }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_codecs_from_server_registries() {
        let _ = &*DEFAULT_VANILLA_SERVER_REGISTRIES;
    }
}
