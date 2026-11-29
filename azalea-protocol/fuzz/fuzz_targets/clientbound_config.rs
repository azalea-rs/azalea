#![no_main]

use std::io::Cursor;

use azalea_protocol::{packets::config::ClientboundConfigPacket, read::deserialize_packet};
use azalea_registry::holder::Registries;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = deserialize_packet::<ClientboundConfigPacket>(
        (&Registries::default()).into(),
        &mut Cursor::new(data),
    );
});
