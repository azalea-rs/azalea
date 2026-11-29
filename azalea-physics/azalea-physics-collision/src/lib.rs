#![doc = include_str!("../README.md")]

use std::{borrow::Cow, sync::LazyLock};

use azalea_core::position::BlockPos;

use crate::shape::VoxelShape;

pub mod blocks;
pub mod discrete_voxel_shape;
pub mod mergers;
pub mod shape;
pub mod shape_offset;

#[doc(hidden)]
#[deprecated = "moved to `shape::BLOCK_SHAPE`."]
pub static BLOCK_SHAPE: &LazyLock<VoxelShape> = &shape::BLOCK_SHAPE;

pub trait BlockWithShape {
    /// The hitbox for blocks that's used when simulating physics.
    fn collision_shape(&self, pos: BlockPos) -> Cow<'static, VoxelShape>;
    /// The hitbox for blocks that's used for determining whether we're looking
    /// at it.
    ///
    /// This is often but not always the same as the collision shape. For
    /// example, tall grass has a normal outline shape but an empty collision
    /// shape.
    fn outline_shape(&self, pos: BlockPos) -> Cow<'static, VoxelShape>;

    /// The collision shape of the block, before applying random coordinate
    /// offsets.
    ///
    /// This is almost always the same as [`Self::collision_shape`], except for
    /// a few blocks like bamboo.
    fn base_collision_shape(&self) -> &'static VoxelShape;
    /// The outline shape of the block, before applying random coordinate
    /// offsets.
    ///
    /// This is almost always the same as [`Self::outline_shape`], except for
    /// a few blocks like bamboo.
    fn base_outline_shape(&self) -> &'static VoxelShape;

    /// Tells you whether the block has an empty shape.
    ///
    /// This is slightly more efficient than calling [`Self::collision_shape`]
    /// and comparing against `EMPTY_SHAPE`.
    fn is_collision_shape_empty(&self) -> bool;
    /// Returns true if the block's shape is exactly 1×1×1.
    fn is_collision_shape_full(&self) -> bool;
}
