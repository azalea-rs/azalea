use std::io::Cursor;

use azalea_buf::AzBuf;
use azalea_registry::holder::particle::Particle;

use crate::stream_codecs::test_case;

mod stream_codecs;

#[test]
fn stream_codecs() {
    // test_case::<azalea_protocol::packets::game::ClientboundExplode>(
    //     "net.minecraft.network.protocol.game.
    // ClientboundExplodePacket::STREAM_CODEC", );
    test_case::<Particle>("net.minecraft.core.particles.ParticleTypes::STREAM_CODEC");
}

// #[test]
// fn specific_test() {
//     tracing_subscriber::fmt()
//         .with_max_level(tracing::Level::TRACE)
//         .init();

//     #[rustfmt::skip]
//     let contents = [57, 0, 99, 1, 0, 14, 1, 0, 0, 0, 1, 12, 0, 0, 0, 0, 0];
//     let mut buf: Cursor<&[u8]> = Cursor::new(contents.as_slice());
//     let packet = Particle::azalea_read(Default::default(), &mut
// buf).unwrap();     println!("{packet:?}");

//     assert_eq!(buf.position(), contents.len() as u64);
// }
