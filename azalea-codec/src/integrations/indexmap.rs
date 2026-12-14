use std::hash::Hash;

use indexmap::{IndexMap, IndexSet};

use crate::{impl_codec_for_list, impl_codec_from, impl_mapcodec_from, rust::UnorderedMap};
impl<K, V> From<IndexMap<K, V>> for UnorderedMap<K, V> {
    fn from(m: IndexMap<K, V>) -> Self {
        UnorderedMap(m.into_iter().collect())
    }
}
impl<K: Hash + Eq, V> From<UnorderedMap<K, V>> for IndexMap<K, V> {
    fn from(m: UnorderedMap<K, V>) -> Self {
        m.0.into_iter().collect()
    }
}
impl_codec_from!(<K: Eq + Hash + Clone, V: Clone> IndexMap<K, V>, UnorderedMap<K, V>, struct IncompleteIndexMap);
impl_mapcodec_from!(<K: Eq + Hash + Clone, V: Clone> IndexMap<K, V>, UnorderedMap<K, V>);

impl_codec_for_list!(<T: Hash + Eq> IndexSet<T>);
