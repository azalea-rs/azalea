use std::sync::LazyLock;

use azalea_codec::Codec;

use crate::holder::Registries;

fn uncached_read_default_registries() -> Registries {
    let data = include_str!("registries.json");
    let mut data = data.to_owned().into_bytes();
    let json = simd_json::from_slice::<simd_json::OwnedValue>(&mut data).unwrap();

    Registries::codec_read(&json).unwrap()
}
pub static DEFAULT_VANILLA_SERVER_REGISTRIES: LazyLock<Registries> =
    LazyLock::new(uncached_read_default_registries);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_codecs_from_server_registries() {
        let _ = &*DEFAULT_VANILLA_SERVER_REGISTRIES;
    }
}
