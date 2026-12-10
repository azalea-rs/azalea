use azalea_buf::AzBuf;
use azalea_core::{position::Vec3, sound::CustomSound};
use azalea_protocol_macros::ClientboundGamePacket;
use azalea_registry::{Holder, builtin::SoundEvent, holder::particle::Particle};

#[derive(AzBuf, ClientboundGamePacket, Clone, Debug, PartialEq)]
pub struct ClientboundExplode {
    pub center: Vec3,
    pub radius: f32,
    pub block_count: i32,
    pub player_knockback: Option<Vec3>,
    pub explosion_particle: Particle,
    pub explosion_sound: Holder<SoundEvent, CustomSound>,
    pub block_particles: Vec<Weighted<ExplosionParticleInfo>>,
    pub play_sound: bool,
}

#[derive(AzBuf, Clone, Debug, PartialEq)]
pub struct Weighted<T: AzBuf> {
    pub value: T,
    #[var]
    pub weight: i32,
}

#[derive(AzBuf, Clone, Debug, PartialEq)]
pub struct ExplosionParticleInfo {
    pub particle: Particle,
    pub scaling: f32,
    pub speed: f32,
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use azalea_buf::AzBuf;

    use super::*;

    #[test]
    fn test_read_explode() {
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .init();

        #[rustfmt::skip]
        let contents = [64, 200, 28, 128, 0, 0, 0, 0, 193, 205, 205, 100, 255, 128, 0, 0, 64, 248, 106, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 109, 101, 111, 119, 0, 1, 57, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let mut buf: Cursor<&[u8]> = Cursor::new(contents.as_slice());
        let packet = ClientboundExplode::azalea_read(Default::default(), &mut buf).unwrap();
        println!("{packet:?}");

        assert_eq!(buf.position(), contents.len() as u64);
    }
}
