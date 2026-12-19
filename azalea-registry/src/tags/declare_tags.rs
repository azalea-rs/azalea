use std::sync::LazyLock;

use azalea_core::identifier::Identifier;

pub(crate) struct RegistryToTagSet {
    sorted: Vec<(Identifier, Vec<TagKey>)>,
}
impl RegistryToTagSet {
    pub fn get() -> &'static Self {
        static REF: LazyLock<RegistryToTagSet> = LazyLock::new(|| {
            let unsorted = super::uncached_tags_for_registries();
            let mut sorted = unsorted
                .into_iter()
                .map(|(k, v)| {
                    let mut v = v.into_iter().map(TagKey::new).collect::<Vec<_>>();
                    v.sort();
                    (k, v)
                })
                .collect::<Vec<_>>();
            sorted.sort_by(|(a, _), (b, _)| a.cmp(b));
            RegistryToTagSet { sorted }
        });
        &REF
    }
    pub fn exists(registry: &Identifier, tag: &TagKey) -> bool {
        let r = RegistryToTagSet::get();
        let Ok(tags_idx) = r.sorted.binary_search_by(|(k, _)| k.cmp(registry)) else {
            return false;
        };
        let tags = &r.sorted[tags_idx].1;
        tags.binary_search(tag).is_ok()
    }
}

macro_rules! declare_tags {
    ($($mod:ident : $registry:ty {
        $($tag_ident:ident : $tag_name:literal,)*
    },)*) => {
        use azalea_core::identifier::Identifier;
        use crate::tags::declare_tags::RegistryToTagSet;
        use crate::registry_holder::tags::untyped::elements::UntypedTagElements;

        pub(crate) fn uncached_tags_for_registries() -> Box<[(Identifier, Box<[&'static str]>)]> {
            Box::from([
                $((
                    <$registry as crate::Registry>::NAME,
                    (&[ $($tag_name),* ]).iter().copied().collect()
                )),*
            ])
        }

        pub(crate) fn tag_exists(registry: &Identifier, key: &crate::TagKey) -> bool {
            RegistryToTagSet::exists(registry, key)
        }

        // used for UntypedTagElements::new_from_tag_key
        pub(crate) fn untyped_elements_from_key(
            registry: &Identifier,
            key: &crate::TagKey,
            idents: Vec<Identifier>,
        ) -> Option<UntypedTagElements> {
            if !tag_exists(registry, key) {
                return None;
            }
            // yea this is suboptimal but none of these functions should be hot paths anyways?
            $(
            if registry == &<$registry as crate::Registry>::NAME {
                return UntypedTagElements::new::<$registry>(idents);
            }
            )*
            None
        }
        pub(crate) fn untyped_elements_into_idents(
            registry: &Identifier,
            key: &crate::TagKey,
            elements: UntypedTagElements,
        ) -> Option<Vec<Identifier>> {
            if !tag_exists(registry, key) {
                return None;
            }
            $(
            if registry == &<$registry as crate::Registry>::NAME {
                return Some(elements.into_identifiers::<$registry>());
            }
            )*
            None
        }

        $(
            pub mod $mod {
                use crate::holder::tags::key::TagKey;
                use $registry as R;
                $(
                    pub static $tag_ident: &TagKey<R> = &TagKey::const_new($tag_name);
                )*
            }
        )*
    };
}
pub(crate) use declare_tags;

use crate::holder::tags::key::TagKey;
