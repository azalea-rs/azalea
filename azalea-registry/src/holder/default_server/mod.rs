use std::sync::LazyLock;

use azalea_codec::Codec;

use crate::holder::RegistryContents;

fn uncached_read_default_registries() -> RegistryContents {
    let data = include_str!("registries.json");
    let mut data = data.to_owned().into_bytes();

    // serde_json instead of simd_json because of https://github.com/simd-lite/simd-json/issues/378
    let json = serde_json::from_slice::<serde_json::Value>(&mut data).unwrap();

    RegistryContents::codec_read(&json).unwrap()
}
pub static DEFAULT_VANILLA_SERVER_REGISTRIES: LazyLock<RegistryContents> =
    LazyLock::new(uncached_read_default_registries);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_codecs_from_server_registries() {
        let _ = &*DEFAULT_VANILLA_SERVER_REGISTRIES;
    }
}
