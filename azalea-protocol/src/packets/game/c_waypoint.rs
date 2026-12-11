use std::io::{self, Cursor, Write};

use azalea_buf::{AzBuf, BufReadError};
use azalea_core::{color::RgbColor, identifier::Identifier, position::Vec3i};
use azalea_protocol_macros::ClientboundGamePacket;
use uuid::Uuid;

#[derive(AzBuf, ClientboundGamePacket, Clone, Debug, PartialEq)]
pub struct ClientboundWaypoint {
    pub operation: WaypointOperation,
    pub waypoint: TrackedWaypoint,
}

#[derive(AzBuf, Clone, Copy, Debug, PartialEq)]
pub enum WaypointOperation {
    Track,
    Untrack,
    Update,
}

#[derive(AzBuf, Clone, Debug, PartialEq, Default)]
pub struct TrackedWaypoint {
    pub identifier: WaypointIdentifier,
    pub icon: WaypointIcon,
    pub data: WaypointData,
}

#[derive(AzBuf, Clone, Debug, PartialEq)]
pub enum WaypointIdentifier {
    String(String),
    Uuid(Uuid),
}
impl Default for WaypointIdentifier {
    fn default() -> Self {
        Self::String("".to_owned())
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct WaypointIcon {
    pub style: Identifier,
    pub color: Option<RgbColor>,
}
impl AzBuf for WaypointIcon {
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        self.style.azalea_write(ctx, buf)?;
        let color = self.color.map(|c| CompactRgbColor {
            r: c.red(),
            g: c.green(),
            b: c.blue(),
        });
        color.azalea_write(ctx, buf)?;
        Ok(())
    }
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let style = Identifier::azalea_read(ctx, buf)?;
        let color = Option::<CompactRgbColor>::azalea_read(ctx, buf)?;
        let color = color.map(|c| RgbColor::new(c.r, c.g, c.b));

        Ok(Self { style, color })
    }
}

// usually RgbColor is encoded as 4 bytes, except here where it's 3
#[derive(AzBuf)]
struct CompactRgbColor {
    r: u8,
    g: u8,
    b: u8,
}

#[derive(AzBuf, Clone, Debug, PartialEq, Default)]
pub enum WaypointData {
    #[default]
    Empty,
    Vec3i(Vec3i),
    Chunk {
        #[var]
        x: i32,
        #[var]
        z: i32,
    },
    Azimuth {
        angle: f32,
    },
}
