use std::{
    fmt::Debug,
    io::{self, Cursor, Write},
    sync::{Arc, LazyLock},
};

use azalea_buf::{AzBuf, AzBufVar, BufReadError};
use azalea_codec::{Codec, MapLike};
use azalea_core::identifier::Identifier;
use indexmap::IndexMap;

use crate::{
    builtin::DataComponentKind,
    item::components::{self, DataComponent},
};

/// An update to an item's data components.
///
/// This is represented as a map of data component kinds to value of that
/// component.
///
/// This type is backed internally by an `Arc` so it can be cheaply cloned, but
/// mutating the component patch will replace the `Arc` with a new one so old
/// references are unaffected.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct DataComponentPatch(Arc<IndexMap<DataComponentKind, Option<DataComponent>>>);

pub static EMPTY_DATA_COMPONENT_PATCH: LazyLock<DataComponentPatch> =
    LazyLock::new(DataComponentPatch::default);

impl DataComponentPatch {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns the value of the component in the generic argument for this
    /// item.
    ///
    /// ```
    /// # use azalea_registry::{
    /// #     builtin::ItemKind,
    /// #     item::{ItemStackData, components, components::patch::DataComponentPatch},
    /// # };
    /// # fn example(item: &ItemStackData) -> Option<()> {
    /// let item_nutrition = item.component_patch.get::<components::Food>()?.nutrition;
    /// # Some(())
    /// # }
    /// ```
    pub fn get<T: components::DataComponentTrait>(&self) -> Option<&T> {
        let component = self.get_kind(T::KIND)?;
        Some(T::try_from_data_component(component).expect("mismatching component kind"))
    }

    pub fn get_kind(&self, kind: DataComponentKind) -> Option<&DataComponent> {
        if let Some(Some(r)) = self.0.get(&kind) {
            assert_eq!(r.kind(), kind);
            Some(r)
        } else {
            None
        }
    }
    /// Returns whether the component in the generic argument is present for
    /// this item.
    ///
    /// ```
    /// # use azalea_registry::{
    /// #     builtin::ItemKind,
    /// #     item::{ItemStackData, components, components::patch::DataComponentPatch},
    /// # };
    /// # let item = ItemStackData::from(ItemKind::Stone);
    /// let is_edible = item.component_patch.has::<components::Food>();
    /// # assert!(!is_edible);
    /// ```
    pub fn has<T: components::DataComponentTrait>(&self) -> bool {
        self.has_kind(T::KIND)
    }

    pub fn has_kind(&self, kind: DataComponentKind) -> bool {
        self.get_kind(kind).is_some()
    }

    pub fn iter<'a>(
        &'a self,
    ) -> impl Iterator<Item = (&'a DataComponentKind, &'a Option<DataComponent>)> + 'a {
        self.0.iter()
    }
    /// Insert a new component into this patch, or mark a component as removed.
    ///
    /// # Panics
    ///
    /// The [`DataComponent`] must be of the correct kind.
    pub fn insert_component(&mut self, kind: DataComponentKind, value: Option<DataComponent>) {
        if let Some(value) = &value {
            assert_eq!(kind, value.kind());
        }
        // this is relatively cheap because DataComponent variants are also Arc
        let mut new = self.0.as_ref().clone();
        new.insert(kind, value);
        self.0 = Arc::new(new);
    }
}

impl AzBuf for DataComponentPatch {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let num_with_data = u32::azalea_read_var(ctx, buf)?;
        let num_without_data = u32::azalea_read_var(ctx, buf)?;

        let mut c = DataComponentPatch::new();
        for _ in 0..num_with_data {
            let k = DataComponentKind::azalea_read(ctx, buf)?;
            let v = DataComponent::azalea_read_as(k, ctx, buf)?;
            c.insert_component(k, Some(v));
        }

        for _ in 0..num_without_data {
            let k = DataComponentKind::azalea_read(ctx, buf)?;
            c.insert_component(k, None);
        }

        Ok(c)
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        let mut num_with_data: u32 = 0;
        let mut num_without_data: u32 = 0;
        for c in self.0.values() {
            if c.is_some() {
                num_with_data += 1;
            } else {
                num_without_data += 1;
            }
        }
        num_with_data.azalea_write_var(ctx, buf)?;
        num_without_data.azalea_write_var(ctx, buf)?;

        let mut component_buf = Vec::new();
        for (&k, component) in self.0.iter() {
            if let Some(v) = component {
                assert_eq!(v.kind(), k);

                k.azalea_write(ctx, buf)?;
                component_buf.clear();
                v.azalea_write_value(ctx, &mut component_buf)?;
                buf.write_all(&component_buf)?;
            }
        }

        for (k, v) in self.0.iter() {
            if v.is_none() {
                k.azalea_write(ctx, buf)?;
            }
        }

        Ok(())
    }
}

impl Codec for DataComponentPatch {
    fn codec_read<O: azalea_codec::Ops>(ops: &O) -> azalea_codec::error::ReadResult<Self> {
        let map = ops.get_map()?;
        let mut patch = DataComponentPatch::new();

        for (k, v) in map.to_values() {
            let k = InvertibleDataComponentKind::codec_read(&k)?;
            match k {
                InvertibleDataComponentKind::Present(kind) => {
                    let value = DataComponent::codec_read_as(kind, &v)
                        .map_err(|e| e.while_reading_key(kind.to_str()))?;
                    patch.insert_component(kind, Some(value));
                }
                InvertibleDataComponentKind::Removed(kind) => patch.insert_component(kind, None),
            }
        }

        Ok(patch)
    }
    fn codec_write<O: azalea_codec::Ops>(&self) -> azalea_codec::error::WriteResult<O> {
        let mut entries = Vec::<(O, O)>::with_capacity(self.0.len());
        for (&kind, component) in self.0.iter() {
            if let Some(component) = component {
                assert_eq!(component.kind(), kind);
                let k = InvertibleDataComponentKind::Present(kind).codec_write()?;
                let v = component.codec_write_value::<O>()?;
                entries.push((k, v));
            } else {
                let k = InvertibleDataComponentKind::Removed(kind).codec_write()?;
                let v = ().codec_write()?;
                entries.push((k, v))
            }
        }
        O::create_map(&entries)
    }
}
azalea_codec::impl_defaultable!(DataComponentPatch, self, self.0.is_empty());

enum InvertibleDataComponentKind {
    Present(DataComponentKind),
    Removed(DataComponentKind),
}
impl Codec for InvertibleDataComponentKind {
    fn codec_read<O: azalea_codec::Ops>(ops: &O) -> azalea_codec::error::ReadResult<Self> {
        let ident = Identifier::codec_read(ops)?;
        if ident.namespace().starts_with('!') {
            let ident = Identifier::new(&ident.to_string()[1..]);
            DataComponentKind::try_from(&ident)
                .map_err(|_| azalea_codec::error::ReadError::custom("not a DataComponentKind"))
                .map(Self::Removed)
        } else {
            DataComponentKind::codec_read(ops).map(Self::Present)
        }
    }
    fn codec_write<O: azalea_codec::Ops>(&self) -> azalea_codec::error::WriteResult<O> {
        match self {
            InvertibleDataComponentKind::Present(k) => k.codec_write(),
            InvertibleDataComponentKind::Removed(k) => format!("!{k}").codec_write(),
        }
    }
}

/// A set of data components, all with data.
///
/// Also see [`DataComponentPatch`].
#[derive(Default, Clone, Debug, PartialEq)]
pub struct DataComponents(Arc<IndexMap<DataComponentKind, DataComponent>>);
impl From<Box<[DataComponent]>> for DataComponents {
    fn from(list: Box<[DataComponent]>) -> Self {
        let mut map = IndexMap::new();
        for c in list.into_iter() {
            map.insert(c.kind(), c);
        }
        Self(Arc::new(map))
    }
}
impl From<&DataComponents> for Box<[DataComponent]> {
    fn from(c: &DataComponents) -> Self {
        c.0.values().cloned().collect::<Box<_>>()
    }
}
impl AzBuf for DataComponents {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let list = Box::<[DataComponent]>::azalea_read(ctx, buf)?;
        Ok(list.into())
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        Box::<[DataComponent]>::from(self).azalea_write(ctx, buf)
    }
}
impl Codec for DataComponents {
    fn codec_read<O: azalea_codec::Ops>(ops: &O) -> azalea_codec::error::ReadResult<Self> {
        let p = DataComponentPatch::codec_read(ops)?;
        let mut map = IndexMap::new();
        for (k, v) in p.0.iter() {
            let Some(v) = v else {
                return Err(azalea_codec::error::ReadError::custom(
                    "data components are required to have data",
                ));
            };
            map.insert(*k, v.clone());
        }

        Ok(Self(Arc::new(map)))
    }
    fn codec_write<O: azalea_codec::Ops>(&self) -> azalea_codec::error::WriteResult<O> {
        let mut map = IndexMap::new();
        for (&k, v) in self.0.iter() {
            map.insert(k, Some(v.clone()));
        }
        DataComponentPatch(Arc::new(map)).codec_write()
    }
}
azalea_codec::impl_defaultable!(DataComponents);

#[cfg(test)]
mod tests {
    use azalea_registry_builtin::builtin::ItemKind;

    use crate::item::{ItemComponentsExt, ItemStack, components::MapId};

    #[test]
    fn test_get_component() {
        let item = ItemStack::from(ItemKind::Map).with_component(MapId { id: 1 });
        let map_id = item.get_component::<MapId>().unwrap();
        assert_eq!(map_id.id, 1);
    }
}
