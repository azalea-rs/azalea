use std::sync::LazyLock;

use azalea_codec::Codec;
use azalea_core::identifier::Identifier;
use indexmap::IndexMap;

use crate::holder::{
    Registries, RegistryContents,
    tags::{TagContents, TagKey, Tags, UnknownRegistry, elements::TagElements},
};

/// The default registries and tags on an unmodded Minecraft server without
/// datapacks.
///
/// For convenience, [`VANILLA_REGISTRY_CONTENTS`] and [`VANILLA_TAGS`] also
/// exist.
pub static VANILLA_REGISTRIES: LazyLock<Registries> = LazyLock::new(|| Registries {
    contents: VANILLA_REGISTRY_CONTENTS.clone(),
    tags: VANILLA_TAGS.clone(),
});

/// The default registry contents on a vanilla Minecraft server.
///
/// Also see [`VANILLA_REGISTRIES`].
pub static VANILLA_REGISTRY_CONTENTS: LazyLock<RegistryContents> =
    LazyLock::new(uncached_read_default_registries);
/// The default tags on a vanilla Minecraft server.
///
/// Also see [`VANILLA_REGISTRIES`].
pub static VANILLA_TAGS: LazyLock<TagContents> = LazyLock::new(uncached_read_default_tags);

fn uncached_read_default_registries() -> RegistryContents {
    let data = include_str!("registries.json");

    // serde_json instead of simd_json because of https://github.com/simd-lite/simd-json/issues/378
    let json = serde_json::from_str::<serde_json::Value>(data).unwrap();

    RegistryContents::codec_read(&json).unwrap()
}

fn uncached_read_default_tags() -> TagContents {
    let data = include_str!("tags.json");
    let json = serde_json::from_str::<serde_json::Value>(data).unwrap();
    let builder = TagBuilders::codec_read(&json).unwrap();

    let mut registry_map = IndexMap::default();

    for (registry, builder_tags) in builder.0 {
        let mut tag_map = IndexMap::new();

        for builder_tag in builder_tags.0.keys().cloned() {
            // do this to make sure that tags that reference other tags work
            // correctly
            let elements = builder_tags.resolve(&builder_tag);
            tag_map.insert(builder_tag, elements);
        }

        registry_map.insert(registry, Tags { tag_map });
    }

    TagContents::new(registry_map)
}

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
        let mut elements = Vec::<UnknownRegistry>::new();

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
                    elements.extend(&self.resolve(inner_key));
                }
                TagBuilderEntry::Element(element) => {
                    elements.push(element.clone().into());
                }
            }
        }

        TagElements::from_iter(elements)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_codecs_from_server_registries() {
        let _ = &*VANILLA_REGISTRIES;
    }
}
