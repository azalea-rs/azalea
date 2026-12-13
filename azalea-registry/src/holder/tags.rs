use azalea_buf::AzBuf;
use azalea_core::identifier::Identifier;
use indexmap::{IndexMap, IndexSet};

#[derive(Clone, Debug, Default, PartialEq, AzBuf)]
pub struct TagContents {
    pub registry_map: IndexMap<Identifier, Tags>,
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

#[derive(Clone, Debug, Default, PartialEq, AzBuf)]
pub struct Tags {
    pub tag_map: IndexMap<Identifier, TagElements>,
}
impl Tags {
    pub fn extend(&mut self, other: &Tags) {
        for (k, v) in &other.tag_map {
            self.tag_map
                .entry(k.clone())
                .and_modify(|t| t.elements.extend(v.elements.clone()))
                .or_insert_with(|| v.clone());
        }
    }
}

#[derive(Clone, Debug, PartialEq, AzBuf)]
pub struct TagElements {
    #[var]
    pub elements: IndexSet<i32>,
}
