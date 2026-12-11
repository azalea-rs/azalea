use std::{
    fmt::Debug,
    io::{self, Cursor, Write},
};

use azalea_block::BlockState;
use azalea_buf::{AzBuf, BufReadError};
use azalea_core::position::{ChunkSectionBiomePos, ChunkSectionBlockPos};
use azalea_registry::holder::Registries;
use tracing::{debug, warn};

use super::{Palette, PaletteKind};
use crate::{BitStorage, biome_id::BiomeId};

#[derive(Clone, Debug, PartialEq)]
pub struct PalettedContainer<S: PalletedContainerKind> {
    pub bits_per_entry: u8,
    /// This is usually a list of unique values that appear in the container so
    /// they can be indexed by the bit storage.
    ///
    /// Sometimes it doesn't contain anything if there's too many unique items
    /// in the bit storage, though.
    pub palette: Palette<S>,
    /// Compacted list of indices pointing to entry IDs in the Palette.
    pub storage: BitStorage,
}

pub trait PalletedContainerKind: Copy + Clone + Debug + Default + TryFrom<u32> + Into<u32> {
    type SectionPos: SectionPos;

    fn size_bits() -> usize;

    fn size() -> usize {
        1 << (Self::size_bits() * 3)
    }

    fn bits_per_entry_to_palette_kind(bits_per_entry: u8) -> PaletteKind;
    fn palette_kind_to_bits_per_entry(
        registries: &Registries,
        palette_kind: PaletteKind,
        bits_per_entry: u8,
    ) -> u8;
}
impl PalletedContainerKind for BlockState {
    type SectionPos = ChunkSectionBlockPos;

    fn size_bits() -> usize {
        4
    }

    fn bits_per_entry_to_palette_kind(bits_per_entry: u8) -> PaletteKind {
        match bits_per_entry {
            0 => PaletteKind::SingleValue,
            1..=4 => PaletteKind::Linear,
            5..=8 => PaletteKind::Hashmap,
            _ => PaletteKind::Global,
        }
    }
    fn palette_kind_to_bits_per_entry(
        _registries: &Registries,
        palette_kind: PaletteKind,
        bits_per_entry: u8,
    ) -> u8 {
        if let PaletteKind::Global = palette_kind {
            let count = Self::MAX_STATE;
            return (u32::BITS - (count as u32).leading_zeros()) as u8;
        }
        bits_per_entry
    }
}

impl PalletedContainerKind for BiomeId {
    type SectionPos = ChunkSectionBiomePos;
    fn size_bits() -> usize {
        2
    }
    fn bits_per_entry_to_palette_kind(bits_per_entry: u8) -> PaletteKind {
        match bits_per_entry {
            0 => PaletteKind::SingleValue,
            1..=3 => PaletteKind::Linear,
            _ => PaletteKind::Global,
        }
    }
    fn palette_kind_to_bits_per_entry(
        registries: &Registries,
        palette_kind: PaletteKind,
        bits_per_entry: u8,
    ) -> u8 {
        if let PaletteKind::Global = palette_kind {
            let count = registries.biome.map.len();
            return (u32::BITS - (count as u32).leading_zeros()) as u8;
        }
        bits_per_entry
    }
}

/// A trait for position types that are sometimes valid ways to index into a
/// chunk section.
pub trait SectionPos {
    fn coords(&self) -> (usize, usize, usize);
    fn new(x: usize, y: usize, z: usize) -> Self;
}
impl SectionPos for ChunkSectionBlockPos {
    fn coords(&self) -> (usize, usize, usize) {
        (self.x as usize, self.y as usize, self.z as usize)
    }

    fn new(x: usize, y: usize, z: usize) -> Self {
        ChunkSectionBlockPos {
            x: x as u8,
            y: y as u8,
            z: z as u8,
        }
    }
}
impl SectionPos for ChunkSectionBiomePos {
    fn coords(&self) -> (usize, usize, usize) {
        (self.x as usize, self.y as usize, self.z as usize)
    }

    fn new(x: usize, y: usize, z: usize) -> Self {
        ChunkSectionBiomePos {
            x: x as u8,
            y: y as u8,
            z: z as u8,
        }
    }
}

impl<S: PalletedContainerKind> PalettedContainer<S> {
    pub fn new() -> Self {
        let palette = Palette::SingleValue(S::default());
        let size = S::size();
        let storage = BitStorage::new(0, size, Some(Box::new([]))).unwrap();

        PalettedContainer {
            bits_per_entry: 0,
            palette,
            storage,
        }
    }

    pub fn read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let bits_per_entry = u8::azalea_read(ctx, buf)?;
        let palette_type = S::bits_per_entry_to_palette_kind(bits_per_entry);
        let palette = palette_type.read(ctx, buf)?;
        let size = S::size();

        let mut storage = match BitStorage::new(
            bits_per_entry as usize,
            size,
            if bits_per_entry == 0 {
                Some(Box::new([]))
            } else {
                // we're going to update the data after creating the bitstorage
                None
            },
        ) {
            Ok(storage) => storage,
            Err(e) => {
                warn!("Failed to create bit storage: {:?}", e);
                return Err(BufReadError::custom("Failed to create bit storage"));
            }
        };

        // now read the data
        for i in 0..storage.data.len() {
            storage.data[i] = u64::azalea_read(ctx, buf)?;
        }

        Ok(PalettedContainer {
            bits_per_entry,
            palette,
            storage,
        })
    }

    /// Calculates the index of the given position.
    pub fn index_from_pos(&self, pos: S::SectionPos) -> usize {
        let size_bits = S::size_bits();
        let (x, y, z) = pos.coords();
        (((y << size_bits) | z) << size_bits) | x
    }

    pub fn pos_from_index(&self, index: usize) -> S::SectionPos {
        let size_bits = S::size_bits();
        let mask = (1 << size_bits) - 1;
        S::SectionPos::new(
            index & mask,
            (index >> size_bits >> size_bits) & mask,
            (index >> size_bits) & mask,
        )
    }

    /// Returns the value at the given index.
    ///
    /// # Panics
    ///
    /// This function panics if the index is greater than or equal to the number
    /// of things in the storage. For example, for block states, it must be less
    /// than 4096.
    #[inline]
    pub fn get_at_index(&self, index: usize) -> S {
        // first get the palette id
        let paletted_value = self.storage.get(index);
        // and then get the value from that id
        self.palette.value_for(paletted_value as usize)
    }

    /// Returns the value at the given position.
    pub fn get(&self, pos: S::SectionPos) -> S {
        self.get_at_index(self.index_from_pos(pos))
    }

    /// Sets the ID at the given position and return the previous ID.
    pub fn get_and_set(&mut self, registries: &Registries, pos: S::SectionPos, value: S) -> S {
        let paletted_value = self.id_for(registries, value);
        let old_paletted_value = self
            .storage
            .get_and_set(self.index_from_pos(pos), paletted_value as u64);
        self.palette.value_for(old_paletted_value as usize)
    }

    /// Sets the ID at the given index and return the previous ID. You probably
    /// want `.set` instead.
    ///
    /// The registries are only required for biomes, for setting the correct
    /// bits per entry for the global palette.
    pub fn set_at_index(&mut self, registries: &Registries, index: usize, value: S) {
        let paletted_value = self.id_for(registries, value);
        self.storage.set(index, paletted_value as u64);
    }

    /// Sets the ID at the given position and return the previous ID.
    pub fn set(&mut self, registries: &Registries, pos: S::SectionPos, value: S) {
        self.set_at_index(registries, self.index_from_pos(pos), value);
    }

    fn create_or_reuse_data(
        &self,
        registries: &Registries,
        target_bits_per_entry: u8,
    ) -> PalettedContainer<S> {
        let new_palette_kind = S::bits_per_entry_to_palette_kind(target_bits_per_entry);
        let old_palette_kind = (&self.palette).into();

        if target_bits_per_entry == self.bits_per_entry && new_palette_kind == old_palette_kind {
            return self.clone();
        }

        let bits_per_entry =
            S::palette_kind_to_bits_per_entry(registries, new_palette_kind, target_bits_per_entry);

        let storage = BitStorage::new(bits_per_entry as usize, S::size(), None).unwrap();

        // sanity check
        debug_assert_eq!(storage.size(), S::size());

        // let palette = new_palette_type.as_empty_palette(1usize <<
        // (bits_per_entry as usize));
        let palette = new_palette_kind.as_empty_palette();
        PalettedContainer {
            bits_per_entry,
            palette,
            storage,
        }
    }

    fn on_resize(&mut self, registries: &Registries, bits_per_entry: u8, value: S) -> usize {
        debug!(
            "Resizing PalettedContainer from {} bpe to {bits_per_entry} for {value:?} with palette={:?}",
            self.bits_per_entry, self.palette
        );
        // in vanilla this is always true, but it's sometimes false in purpur
        // servers
        // ```
        // assert!(bits_per_entry <= 5, "bits_per_entry must be <= 5");
        // ```
        let mut new_data = self.create_or_reuse_data(registries, bits_per_entry);
        new_data.copy_from(registries, &self.palette, &self.storage);
        *self = new_data;
        self.id_for(registries, value)
    }

    fn copy_from(&mut self, registries: &Registries, palette: &Palette<S>, storage: &BitStorage) {
        for i in 0..storage.size() {
            let value = palette.value_for(storage.get(i) as usize);
            let id = self.id_for(registries, value) as u64;
            self.storage.set(i, id);
        }
    }

    pub fn id_for(&mut self, registries: &Registries, value: S) -> usize {
        match &mut self.palette {
            Palette::SingleValue(v) => {
                if (*v).into() == value.into() {
                    return 0;
                }

                self.on_resize(registries, 1, value)
            }
            Palette::Linear(palette) => {
                // our value is already in the palette
                if let Some(index) = palette.iter().position(|&v| v.into() == value.into()) {
                    return index;
                }

                let capacity = 1 << self.bits_per_entry;
                if palette.len() < capacity {
                    palette.push(value);
                    return palette.len() - 1;
                }

                self.on_resize(registries, self.bits_per_entry + 1, value)
            }
            Palette::Hashmap(palette) => {
                // TODO? vanilla keeps this in memory as a hashmap, but it
                // should be benchmarked before changing it
                if let Some(index) = palette.iter().position(|v| (*v).into() == value.into()) {
                    return index;
                }

                let capacity = 1 << self.bits_per_entry;
                if palette.len() < capacity {
                    palette.push(value);
                    return palette.len() - 1;
                }

                self.on_resize(registries, self.bits_per_entry + 1, value)
            }
            Palette::Global => value.into() as usize,
        }
    }
}

impl<S: PalletedContainerKind> PalettedContainer<S> {
    pub fn write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        self.bits_per_entry.azalea_write(ctx, buf)?;
        self.palette.write(ctx, buf)?;
        for word in &self.storage.data {
            word.azalea_write(ctx, buf)?;
        }

        Ok(())
    }
}

impl<S: PalletedContainerKind> Default for PalettedContainer<S> {
    fn default() -> Self {
        Self::new()
    }
}
