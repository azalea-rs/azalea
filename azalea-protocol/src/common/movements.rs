use std::ops::Add;

use azalea_buf::{AzBuf, impl_azbuf_bitset};
use azalea_core::{bitset::FixedBitSet, math, position::Vec3};
use azalea_entity::{LookDirection, Physics, Position};

/// The updated position, velocity, and rotations for an entity.
///
/// Often, this field comes alongside a [`RelativeMovements`] field, which
/// specifies which parts of this struct should be treated as relative.
#[derive(AzBuf, Clone, Debug, PartialEq)]
pub struct PositionMoveRotation {
    pub pos: Vec3,
    /// The updated delta movement (velocity).
    pub delta: Vec3,
    pub look_direction: LookDirection,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RelativeMovements {
    pub x: bool,
    pub y: bool,
    pub z: bool,
    pub y_rot: bool,
    pub x_rot: bool,
    pub delta_x: bool,
    pub delta_y: bool,
    pub delta_z: bool,
    pub rotate_delta: bool,
}
impl RelativeMovements {
    pub fn all_absolute() -> Self {
        RelativeMovements::default()
    }
    pub fn all_relative() -> Self {
        RelativeMovements {
            x: true,
            y: true,
            z: true,
            y_rot: true,
            x_rot: true,
            delta_x: true,
            delta_y: true,
            delta_z: true,
            rotate_delta: true,
        }
    }

    pub fn apply(
        &self,
        change: &PositionMoveRotation,
        position: &mut Position,
        direction: &mut LookDirection,
        physics: &mut Physics,
    ) {
        let new_position = Vec3::new(
            apply_change(position.x, self.x, change.pos.x),
            apply_change(position.y, self.y, change.pos.y),
            apply_change(position.z, self.z, change.pos.z),
        );

        let new_look_direction = LookDirection::new(
            apply_change(direction.y_rot(), self.y_rot, change.look_direction.y_rot()),
            apply_change(direction.x_rot(), self.x_rot, change.look_direction.x_rot()),
        );

        let mut new_delta = physics.velocity;
        if self.rotate_delta {
            let y_rot_delta = direction.y_rot() - new_look_direction.y_rot();
            let x_rot_delta = direction.x_rot() - new_look_direction.x_rot();
            new_delta = new_delta
                .x_rot(math::to_radians(x_rot_delta as f64) as f32)
                .y_rot(math::to_radians(y_rot_delta as f64) as f32);
        }
        let new_delta = Vec3::new(
            apply_change(new_delta.x, self.delta_x, change.delta.x),
            apply_change(new_delta.y, self.delta_y, change.delta.y),
            apply_change(new_delta.z, self.delta_z, change.delta.z),
        );

        **position = new_position;
        *direction = new_look_direction;
        physics.velocity = new_delta;
    }
}

fn apply_change<T: Add<Output = T>>(base: T, condition: bool, change: T) -> T {
    if condition { base + change } else { change }
}
impl_azbuf_bitset! {
    // yes minecraft seriously wastes that many bits, smh
    RelativeMovements as FixedBitSet<32>,
    // these numbers are weird because minecraft encodes RelativeMovements as an
    // integer rather than actually using a fixedbitset
    x = 24,
    y = 25,
    z = 26,
    y_rot = 27,
    x_rot = 28,
    delta_x = 29,
    delta_y = 30,
    delta_z = 31,
    rotate_delta = 16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoveFlags {
    pub on_ground: bool,
    pub horizontal_collision: bool,
}
impl_azbuf_bitset! {
    MoveFlags as FixedBitSet<8>,
    on_ground = 0,
    horizontal_collision = 1,
}

#[cfg(test)]
mod tests {
    use azalea_buf::{AzBuf, Ctx};

    use crate::common::movements::RelativeMovements;

    // relative movements are encoded as an integer, which is easier to mess up
    // :(
    #[test]
    fn test_relative_movements_1() {
        let r = RelativeMovements {
            x: true,
            y: true,
            z: true,
            y_rot: true,
            x_rot: false,
            delta_x: false,
            delta_y: false,
            delta_z: false,
            rotate_delta: false,
        };

        let mut encoded_like_mojang = 0_u32;
        let mut set = |idx: u32| encoded_like_mojang |= 1 << idx;
        set(0);
        set(1);
        set(2);
        set(3);
        let mut buf_encoded_like_mojang = Vec::new();
        encoded_like_mojang
            .azalea_write(Ctx::default(), &mut buf_encoded_like_mojang)
            .unwrap();

        let mut buf = Vec::new();
        r.azalea_write(Ctx::default(), &mut buf).unwrap();

        assert_eq!(buf, buf_encoded_like_mojang);
    }
    #[test]
    fn test_relative_movements_2() {
        let r = RelativeMovements {
            x: false,           // 0
            y: false,           // 1
            z: false,           // 2
            y_rot: false,       // 3
            x_rot: false,       // 4
            delta_x: true,      // 5
            delta_y: true,      // 6
            delta_z: true,      // 7
            rotate_delta: true, // 8
        };

        let mut encoded_like_mojang = 0_u32;
        let mut set = |idx: u32| encoded_like_mojang |= 1 << idx;
        set(5);
        set(6);
        set(7);
        set(8);
        let mut buf_encoded_like_mojang = Vec::new();
        encoded_like_mojang
            .azalea_write(Ctx::default(), &mut buf_encoded_like_mojang)
            .unwrap();

        let mut buf = Vec::new();
        r.azalea_write(Ctx::default(), &mut buf).unwrap();

        assert_eq!(buf, buf_encoded_like_mojang);
    }
}
