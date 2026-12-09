use std::io::Cursor;

use azalea_buf::{AzBuf, AzBufVar};
use azalea_core::{position::Vec3, sound::CustomSound};
use azalea_protocol::packets::game::ClientboundExplode;
use azalea_registry::{builtin::SoundEvent, holder::particle::Particle};
use simd_json::{owned::Value, prelude::*};

#[test]
fn test_with_extracted_data() {
    let stream_codecs = parse_stream_codecs_json();

    let codec = &stream_codecs["net.minecraft.network.protocol.game.ClientboundExplodePacket::STREAM_CODEC"];
    let test_cases = generate_test_cases_for_stream_codec(codec, &stream_codecs);

    let mut passed = 0;

    for test_case in &test_cases.current {
        let mut buf = Cursor::new(&test_case[..]);
        if let Err(e) = ClientboundExplode::azalea_read(Default::default(), &mut buf) {
            println!("error: {e} while reading {test_case:?}");
        } else {
            passed += 1;
        }
    }

    println!("{passed}/{}", test_cases.current.len())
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
                    Vec3::new(0., 0., 0.),
                    Vec3::new(12345., -999999999., 100000.),
                ]);
            }
            "net.minecraft.network.codec.ByteBufCodecs::FLOAT" => {
                return TestCases::from_azalea_values([0., 1., f32::MAX, f32::NAN]);
            }
            "net.minecraft.network.codec.ByteBufCodecs::INT" => {
                return TestCases::from_azalea_values([0, 1, 2, -2, i32::MAX]);
            }
            "net.minecraft.resources.Identifier::STREAM_CODEC" => {
                return TestCases::from_azalea_values([
                    "meow".to_owned(),
                    "minecraft:meow".to_owned(),
                    "meow:mrrp".to_owned(),
                ]);
            }
            "net.minecraft.network.codec.ByteBufCodecs::VAR_INT" => {
                return TestCases::from_azalea_var_values([0, 1, 2, -2, i32::MAX]);
            }
            "net.minecraft.network.codec.ByteBufCodecs::BOOL" => {
                return TestCases::from_azalea_values([true, false]);
            }
            "net.minecraft.core.particles.ParticleTypes::STREAM_CODEC" => {
                // TODO
                return TestCases::from_azalea_values([Particle::AngryVillager]);
            }
            _ => {}
        }

        data = &stream_codecs_map[ty];
    }

    let method = data["method"].as_str().unwrap();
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
            test_cases.current.push(vec![0]);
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

        // n, y
        // nn, ny, yn
        // nnn, nny, nyn, ynn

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
