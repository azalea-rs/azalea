use crate::stream_codecs::test_case;

mod stream_codecs;

#[test]
fn stream_codecs() {
    test_case::<azalea_protocol::packets::game::ClientboundExplode>(
        "net.minecraft.network.protocol.game.ClientboundExplodePacket::STREAM_CODEC",
    );
}
