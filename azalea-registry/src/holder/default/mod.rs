use std::sync::LazyLock;

use azalea_codec::Codec;
use azalea_core::identifier::Identifier;
use indexmap::IndexMap;

use crate::holder::{
    Registries, RegistryContents,
    tags::{TagContents, Tags, key::TagKey, untyped::elements::UntypedTagElements},
};

/// The default client and server-side registries and tags on an unmodded
/// Minecraft server without datapacks.
///
/// For convenience, [`VANILLA_REGISTRY_CONTENTS`] and [`VANILLA_TAGS`] also
/// exist.
pub static VANILLA_REGISTRIES: LazyLock<Registries> = LazyLock::new(|| Registries {
    contents: VANILLA_REGISTRY_CONTENTS.clone(),
    tags: VANILLA_TAGS.clone(),
});
/// The default registries and tags that are sent to a client on an unmodded
/// Minecraft server without datapacks.
///
/// This is useful for developing servers.
pub static VANILLA_SYNCHRONIZED_REGISTRIES: LazyLock<Registries> = LazyLock::new(|| Registries {
    contents: VANILLA_SYNCHRONIZED_REGISTRY_CONTENTS.clone(),
    tags: VANILLA_SYNCHRONIZED_TAGS.clone(),
});

/// The default synchronized registry contents on a vanilla Minecraft server.
///
/// These are the registries that are sent to a client on join.
///
/// Also see [`VANILLA_REGISTRIES`].
pub static VANILLA_SYNCHRONIZED_REGISTRY_CONTENTS: LazyLock<RegistryContents> =
    LazyLock::new(uncached_read_synchronized_registries);

/// All vanilla registries, including unsynchronized ones.
///
/// Also see [`VANILLA_SYNCHRONIZED_REGISTRY_CONTENTS`].
pub static VANILLA_REGISTRY_CONTENTS: LazyLock<RegistryContents> = LazyLock::new(|| {
    let mut r = VANILLA_SYNCHRONIZED_REGISTRY_CONTENTS.clone();
    r.extend(uncached_read_unsynchronized_registries());
    r
});

/// The default synchronized tags on a vanilla Minecraft server.
///
/// Also see [`VANILLA_REGISTRIES`].
pub static VANILLA_SYNCHRONIZED_TAGS: LazyLock<TagContents> =
    LazyLock::new(uncached_read_synchronized_tags);
/// All vanilla tags, including unsynchronized ones.
///
/// Also see [`VANILLA_SYNCHRONIZED_TAGS`].
pub static VANILLA_TAGS: LazyLock<TagContents> = LazyLock::new(|| {
    let mut r = VANILLA_SYNCHRONIZED_TAGS.clone();
    r.extend(uncached_read_unsynchronized_tags());
    r
});

fn read_registry_contents(data: &str) -> RegistryContents {
    let json = serde_json::from_str::<serde_json::Value>(data).unwrap();
    RegistryContents::codec_read(&json).unwrap()
}
fn uncached_read_synchronized_registries() -> RegistryContents {
    read_registry_contents(include_str!("synchronized_registries.json"))
}
fn uncached_read_unsynchronized_registries() -> RegistryContents {
    read_registry_contents(include_str!("unsynchronized_registries.json"))
}

fn uncached_read_tags(data: &str) -> TagContents {
    let json = serde_json::from_str::<serde_json::Value>(data).unwrap();
    let builder = TagBuilders::codec_read(&json).unwrap();
    let mut registry_map = Vec::default();
    for (registry, builder_tags) in builder.0 {
        let mut tag_map = Vec::new();
        for key in builder_tags.0.keys() {
            // we have to have this separate struct that we call resolve on to
            // make sure that tags that reference other tags work correctly
            let elements = builder_tags.resolve(key);
            tag_map.push((
                key.clone(),
                UntypedTagElements::new_from_registry(&registry, elements).unwrap_or_else(|| {
                    panic!("tags for {registry} ({key}) could not be resolved from identifiers")
                }),
            ));
        }
        registry_map.push((registry, Tags::new(tag_map)));
    }
    TagContents::new(registry_map)
}
fn uncached_read_synchronized_tags() -> TagContents {
    uncached_read_tags(include_str!("synchronized_tags.json"))
}
fn uncached_read_unsynchronized_tags() -> TagContents {
    uncached_read_tags(include_str!("unsynchronized_tags.json"))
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
    fn resolve(&self, key: &TagKey) -> Vec<Identifier> {
        let mut elements = Vec::<Identifier>::default();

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
                    elements.extend(self.resolve(inner_key));
                }
                TagBuilderEntry::Element(element) => {
                    elements.push(element.clone());
                }
            }
        }

        elements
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
