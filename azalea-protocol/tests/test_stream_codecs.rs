use azalea_registry::holder::particle::Particle;

use crate::stream_codecs::{Ctx, test_case};

mod stream_codecs;

#[test]
fn stream_codecs() {
    let mut ctx = Ctx::default();

    let key = "net.minecraft.core.particles.ParticleTypes::STREAM_CODEC";
    test_case::<Particle>(key, &ctx);
    ctx.check_seen_key(key);

    let key = "net.minecraft.network.protocol.game.ClientboundExplodePacket::STREAM_CODEC";
    test_case::<azalea_protocol::packets::game::ClientboundExplode>(key, &ctx);

    let key = "net.minecraft.network.protocol.game.ClientboundDebugBlockValuePacket::STREAM_CODEC";
    test_case::<azalea_protocol::packets::game::ClientboundDebugBlockValue>(key, &ctx);
}
