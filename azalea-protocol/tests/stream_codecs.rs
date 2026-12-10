use std::{any::type_name, io::Cursor, sync::LazyLock};

use azalea_block::BlockState;
use azalea_buf::{AzBuf, AzBufVar};
use azalea_core::{
    position::{BlockPos, Vec3},
    sound::CustomSound,
};
use azalea_protocol::packets::game::ClientboundExplode;
use azalea_registry::builtin::SoundEvent;
use simd_json::{owned::Value, prelude::*};

pub fn test_case<T: AzBuf>(stream_codec_key: &str) {
    static STREAM_CODECS_MAP: LazyLock<Value> = LazyLock::new(parse_stream_codecs_json);
    let stream_codecs_map = &*STREAM_CODECS_MAP;

    let codec = &stream_codecs_map[stream_codec_key];
    let test_cases = generate_test_cases_for_stream_codec(codec, stream_codecs_map);

    let num_test_cases = test_cases.current.len();
    let mut passed = 0;

    for test_case in &test_cases.current {
        let mut buf = Cursor::new(&test_case[..]);
        if let Err(e) = ClientboundExplode::azalea_read(Default::default(), &mut buf) {
            panic!("error: {e} while reading {test_case:?}");
        }
        if buf.position() != test_case.len() as u64 {
            panic!("did not fully read {test_case:?}");
        }
        passed += 1;
    }

    println!("{} - {passed}/{num_test_cases}", type_name::<T>())
}

fn parse_stream_codecs_json() -> Value {
    let data = include_str!("stream_codecs.json");
    let mut data = data.to_owned().into_bytes();
    simd_json::from_slice::<Value>(&mut data).unwrap()
}

fn generate_test_cases_for_stream_codec<'a>(
    mut data: &'a Value,
    stream_codecs_map: &'a Value,
) -> TestCases {
    // if the type is a string, then it has to be looked up in the map
    if let Some(ty) = data.as_str() {
        println!("handling type {ty}");
        match ty {
            "net.minecraft.world.phys.Vec3::STREAM_CODEC" => {
                return TestCases::from_azalea_values([
                    Vec3::new(12345., -999999999., 100000.),
                    Vec3::new(0., 0., 0.),
                ]);
            }
            "net.minecraft.network.codec.ByteBufCodecs::FLOAT" => {
                return TestCases::from_azalea_values([0., 1., f32::MAX, f32::NAN]);
            }
            "net.minecraft.network.codec.ByteBufCodecs::INT" => {
                return TestCases::from_azalea_values([0, 1, 2, -2, i32::MAX]);
            }
            "net.minecraft.network.codec.ByteBufCodecs::VAR_INT" => {
                return TestCases::from_azalea_var_values([0, 1, 2, -2, i32::MAX]);
            }
            "net.minecraft.network.codec.ByteBufCodecs::BOOL" => {
                return TestCases::from_azalea_values([false, true]);
            }
            "net.minecraft.resources.Identifier::STREAM_CODEC" => {
                return TestCases::from_azalea_values([
                    "meow".to_owned(),
                    "minecraft:meow".to_owned(),
                    "meow:mrrp".to_owned(),
                ]);
            }
            "net.minecraft.core.BlockPos::STREAM_CODEC" => {
                return TestCases::from_azalea_values([
                    BlockPos::ZERO,
                    BlockPos::new(1234, -56, 789),
                ]);
            }
            "net.minecraft.core.component.DataComponentPatch::STREAM_CODEC" => {
                // TODO
                return TestCases::new([vec![0, 0]]);
            }
            _ => {}
        }

        data = &stream_codecs_map[ty];
    }

    let method = data["method"].as_str().unwrap();
    println!("method: {method}");
    match method {
        "composite" => {
            let mut test_cases = TestCases::default();
            for field in data["fields"].as_array().unwrap() {
                let inner_test_cases =
                    generate_test_cases_for_stream_codec(&field["type"], stream_codecs_map);
                test_cases.extend_first(&inner_test_cases);
            }
            test_cases
        }
        "optional" => {
            let inner_test_cases =
                generate_test_cases_for_stream_codec(&data["original"], stream_codecs_map);
            let mut test_cases = TestCases::new([vec![1]]);
            test_cases.extend_first(&inner_test_cases);
            test_cases.current.insert(0, vec![0]);
            test_cases
        }
        "map" => {
            return generate_test_cases_for_stream_codec(&data["inner"], stream_codecs_map);
        }
        "holder" => {
            // let registry_key = data["registryKey"].as_str().unwrap();
            type SpecificHolder = azalea_registry::Holder<SoundEvent, CustomSound>;
            let reference = TestCases::from_azalea_values([
                SpecificHolder::Reference(SoundEvent::try_from(0).unwrap()),
                SpecificHolder::Reference(SoundEvent::try_from(1).unwrap()),
                SpecificHolder::Reference(SoundEvent::try_from(2).unwrap()),
            ]);

            let direct_codec =
                generate_test_cases_for_stream_codec(&data["directCodec"], stream_codecs_map);
            let mut test_cases = TestCases::new([vec![0]]);
            test_cases.extend_first(&direct_codec);

            test_cases.current.extend(reference.current);
            test_cases
        }
        "registry" => TestCases::from_azalea_var_values([0, 1, 2]),
        "dispatch" => {
            let mut test_cases = TestCases::default();
            for (idx, variant) in data["variants"].as_array().unwrap().iter().enumerate() {
                let mut inner_test_cases = TestCases::from_azalea_var_values([idx as i32]);
                let codec =
                    generate_test_cases_for_stream_codec(&variant["codec"], stream_codecs_map);
                inner_test_cases.extend_first(&codec);

                test_cases.current.extend(inner_test_cases.current);
            }
            test_cases
        }
        "collection" => {
            let element_codec =
                generate_test_cases_for_stream_codec(&data["elementCodec"], stream_codecs_map);
            let mut test_cases = TestCases::new([vec![0]]);

            let mut one = TestCases::new([vec![1]]);
            one.extend_first(&element_codec);
            test_cases.current.extend(one.current);

            let mut two = TestCases::new([vec![2]]);
            two.extend_first(&element_codec);
            two.extend_first(&element_codec);
            test_cases.current.extend(two.current);

            test_cases
        }
        "unit" => TestCases::default(),
        "idMapper" => {
            let by_id = data["byId"].as_str().unwrap();
            match by_id {
                "net.minecraft.world.level.block.state.BlockState" => {
                    return TestCases::from_azalea_values([
                        BlockState::try_from(0).unwrap(),
                        BlockState::try_from(1).unwrap(),
                        BlockState::try_from(9999).unwrap(),
                        BlockState::try_from(BlockState::MAX_STATE).unwrap(),
                    ]);
                }
                _ => panic!("unknown idMapper {by_id}"),
            }
        }
        _ => panic!(
            "unknown method {method}: {}",
            simd_json::to_string(data).unwrap()
        ),
    }
}

#[derive(Default, Clone)]
struct TestCases {
    current: Vec<Vec<u8>>,
}
impl TestCases {
    pub fn new(values: impl IntoIterator<Item = Vec<u8>>) -> Self {
        Self {
            current: values.into_iter().collect(),
        }
    }
    pub fn from_azalea_values<T: AzBuf>(values: impl IntoIterator<Item = T>) -> Self {
        Self {
            current: values
                .into_iter()
                .map(|v| {
                    let mut out = Vec::new();
                    v.azalea_write(Default::default(), &mut out).unwrap();
                    out
                })
                .collect(),
        }
    }
    pub fn from_azalea_var_values<T: AzBufVar>(values: impl IntoIterator<Item = T>) -> Self {
        Self {
            current: values
                .into_iter()
                .map(|v| {
                    let mut out = Vec::new();
                    v.azalea_write_var(Default::default(), &mut out).unwrap();
                    out
                })
                .collect(),
        }
    }

    pub fn extend_first(&mut self, other: &TestCases) {
        if self.current.is_empty() {
            *self = other.clone();
            return;
        }
        if other.current.is_empty() {
            return;
        }

        let mut new_test_cases = Vec::new();
        let prefix = &self.current[0];
        for suffix in &other.current {
            let mut new = prefix.clone();
            new.extend(suffix);
            new_test_cases.push(new);
        }

        let suffix = &other.current[0];
        for prefix in &self.current[1..] {
            let mut new = prefix.clone();
            new.extend(suffix);
            new_test_cases.push(new);
        }

        self.current = new_test_cases;
    }
    pub fn extend_multiplying(&mut self, other: &TestCases) {
        if self.current.is_empty() {
            *self = other.clone();
            return;
        }
        let mut new_test_cases = Vec::new();
        for prefix in &self.current {
            for suffix in &other.current {
                let mut new = prefix.clone();
                new.extend(suffix);
                new_test_cases.push(new);
            }
        }
        self.current = new_test_cases;
    }
}
