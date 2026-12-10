use std::{
    any::type_name,
    io::{self, Cursor, Write},
    sync::{Arc, LazyLock},
};

use azalea_auth::game_profile::{GameProfileProperties, ProfilePropertyValue};
use azalea_block::BlockState;
use azalea_buf::{AzBuf, AzBufVar};
use azalea_chat::FormattedText;
use azalea_codec::Codec;
use azalea_core::{
    position::{BlockPos, Vec3},
    sound::CustomSound,
};
use azalea_registry::{
    builtin::SoundEvent,
    holder::{Registries, RegistryType},
};
use simd_json::{owned::Value, prelude::*};
use simdnbt::owned::{NbtCompound, NbtTag};
use uuid::Uuid;

pub fn test_case<T: AzBuf>(stream_codec_key: &str) {
    let codec = &get_stream_codecs_map()[stream_codec_key];
    let test_cases = generate_test_cases_for_stream_codec(codec, Ctx::default());

    let num_test_cases = test_cases.current.len();
    let mut passed = 0;

    for test_case in &test_cases.current {
        let mut buf = Cursor::new(&test_case[..]);
        if let Err(e) = T::azalea_read(*DEFAULT_AZBUF_CTX, &mut buf) {
            panic!(
                "error: {e} while reading {test_case:?} (at index {})",
                buf.position()
            );
        }
        if buf.position() != test_case.len() as u64 {
            panic!("did not fully read {test_case:?}");
        }
        passed += 1;
    }

    println!("{} - {passed}/{num_test_cases}", type_name::<T>())
}

fn get_stream_codecs_map() -> &'static Value {
    static STREAM_CODECS_MAP: LazyLock<Value> = LazyLock::new(|| {
        let data = include_str!("stream_codecs.json");
        let mut data = data.to_owned().into_bytes();
        simd_json::from_slice::<Value>(&mut data).unwrap()
    });
    &*STREAM_CODECS_MAP
}

fn generate_test_cases_for_stream_codec<'a>(mut data: &'a Value, mut ctx: Ctx) -> TestCases {
    println!("// {}", ctx.depth);
    // if the type is a string, then it has to be looked up in the map
    if let Some(ty) = data.as_str() {
        println!("handling type {ty}");

        // resolve some primitive types
        if let Some(test_cases) = hardcoded_impl(ty, ctx.inc_depth()) {
            return test_cases;
        }

        data = &get_stream_codecs_map()[ty];
    }

    let method = data["method"].as_str().unwrap();
    println!("method: {method}");
    match method {
        "composite" => {
            let mut test_cases = TestCases::default();
            for field in data["fields"].as_array().unwrap() {
                let inner_test_cases =
                    generate_test_cases_for_stream_codec(&field["type"], ctx.inc_depth());
                test_cases.extend_first(&inner_test_cases);
            }
            test_cases
        }
        "optional" => {
            let mut test_cases = TestCases::new([vec![0]]);
            if ctx.depth < 128 {
                let inner_test_cases =
                    generate_test_cases_for_stream_codec(&data["original"], ctx.inc_depth());
                let mut present = TestCases::new([vec![1]]);
                present.extend_first(&inner_test_cases);
                test_cases.current.extend(present.current)
            }
            test_cases
        }
        "map" => {
            if let Some(inner) = data.get("inner") {
                return generate_test_cases_for_stream_codec(inner, ctx.inc_depth());
            }

            let mut test_cases = TestCases::new([vec![0]]);
            if ctx.depth < 128 {
                let mut one = TestCases::new([vec![1]]);
                let key_codec = &data["keyCodec"];
                one.extend_first(&generate_test_cases_for_stream_codec(
                    &key_codec,
                    ctx.inc_depth(),
                ));
                let value_codec = &data["valueCodec"];
                one.extend_first(&generate_test_cases_for_stream_codec(
                    &value_codec,
                    ctx.inc_depth(),
                ));

                test_cases.current.extend(one.current)
            }

            test_cases
        }
        "registry" => TestCases::from_azalea_var_values([0, 1, 2]),
        "dispatch" => {
            let mut test_cases = TestCases::default();

            if let Some(variants) = data.get_array("variants") {
                // incredible hash
                let variants_hash = data as *const Value as usize as u64;
                let limited = ctx.seen_dispatch.contains(&variants_hash);
                if !limited {
                    let mut seen_dispatch = (*ctx.seen_dispatch).clone();
                    seen_dispatch.push(variants_hash);
                    ctx.seen_dispatch = Arc::new(seen_dispatch);
                }

                for (idx, variant) in variants.iter().enumerate() {
                    let mut inner_test_cases = TestCases::from_azalea_var_values([idx as i32]);
                    let codec =
                        generate_test_cases_for_stream_codec(&variant["codec"], ctx.inc_depth());
                    inner_test_cases.extend_first(&codec);

                    test_cases.current.extend(inner_test_cases.current);

                    if limited {
                        break;
                    }
                }
                return test_cases;
            }

            // must be a reference to an idMapper with streamCodec variants
            let mut mapper = &data["key"];
            if let Some(key) = mapper.as_str() {
                mapper = &get_stream_codecs_map()[key];

                // special case
                if key
                    == "net.minecraft.core.component.predicates.DataComponentPredicate$Type::STREAM_CODEC"
                {
                    // value is a fromCodecWithRegistries for this one
                    let key_codec = generate_test_cases_for_stream_codec(mapper, ctx.inc_depth());
                    test_cases.extend_first(&key_codec);
                    test_cases.extend_first(&TestCases::from_azalea_values([NbtTag::Compound(
                        NbtCompound::default(),
                    )]));
                    return test_cases;
                }
            }

            assert_eq!(mapper["method"], "idMapper");
            for (idx, variant) in mapper["variants"].as_array().unwrap().iter().enumerate() {
                let mut inner_test_cases = TestCases::from_azalea_var_values([idx as i32]);
                let codec =
                    generate_test_cases_for_stream_codec(&variant["streamCodec"], ctx.inc_depth());
                inner_test_cases.extend_first(&codec);

                test_cases.current.extend(inner_test_cases.current);
            }
            test_cases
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
                generate_test_cases_for_stream_codec(&data["directCodec"], ctx.inc_depth());
            let mut test_cases = TestCases::new([vec![0]]);
            test_cases.extend_first(&direct_codec);

            test_cases.current.extend(reference.current);
            test_cases
        }
        "holderSet" => {
            // let registry_key = data["registryKey"].as_str().unwrap();
            type SpecificHolderSet = azalea_registry::HolderSet<SoundEvent>;
            TestCases::from_azalea_values([
                SpecificHolderSet::Direct {
                    contents: vec![SoundEvent::try_from(1).unwrap()],
                },
                SpecificHolderSet::Named {
                    key: "holderset_key".into(),
                    contents: vec!["holderset_contents".into()],
                },
            ])
        }
        "collection" => {
            let mut test_cases = TestCases::from_azalea_var_values([0]);

            if ctx.depth < 128 {
                let element_codec =
                    generate_test_cases_for_stream_codec(&data["elementCodec"], ctx.inc_depth());

                let mut one = TestCases::from_azalea_var_values([1]);
                one.extend_first(&element_codec);
                test_cases.current.extend(one.current);

                let mut two = TestCases::from_azalea_var_values([2]);
                two.extend_first(&element_codec);
                two.extend_first(&element_codec);
                test_cases.current.extend(two.current);
            }

            test_cases
        }
        "fixedSizeCollection" => {
            let mut test_cases = TestCases::default();

            let size = data["size"].as_usize().unwrap();

            let element_codec =
                generate_test_cases_for_stream_codec(&data["elementCodec"], ctx.inc_depth());
            for _ in 0..size {
                test_cases.extend_first(&element_codec);
            }

            test_cases
        }
        "either" => {
            let mut test_cases = TestCases::default();

            let mut left = TestCases::new([vec![1]]);
            left.extend_first(&generate_test_cases_for_stream_codec(
                &data["leftCodec"],
                ctx.inc_depth(),
            ));
            test_cases.current.extend(left.current);

            let mut right = TestCases::new([vec![0]]);
            right.extend_first(&generate_test_cases_for_stream_codec(
                &data["rightCodec"],
                ctx.inc_depth(),
            ));
            test_cases.current.extend(right.current);

            test_cases
        }
        "unit" => TestCases::default(),
        "idMapper" => {
            if let Some(by_id) = data.get_str("byId") {
                match by_id {
                    "net.minecraft.world.level.block.state.BlockState" => {
                        TestCases::from_azalea_values([
                            BlockState::try_from(0).unwrap(),
                            BlockState::try_from(1).unwrap(),
                            BlockState::try_from(9999).unwrap(),
                            BlockState::try_from(BlockState::MAX_STATE).unwrap(),
                        ])
                    }
                    _ => panic!("unknown idMapper {by_id}"),
                }
            } else {
                let variants = data["variants"].as_array().unwrap();
                println!("doing idmapper with {} variants", variants.len());
                TestCases::from_azalea_var_values(0..variants.len() as i32)
            }
        }
        "fromCodecWithRegistries" => {
            TestCases::from_azalea_values([NbtTag::Compound(NbtCompound::default())])
        }
        "tagCodec" => TestCases::from_azalea_values([NbtTag::Compound(NbtCompound::default())]),
        "stringUtf8" => {
            // let limit = data["maxStringLength"].as_u32().unwrap();
            TestCases::from_azalea_values(["string".to_owned()])
        }
        // if we're doing recursion then increase the depth a bunch to avoid
        // being wasteful
        "recursive" => generate_test_cases_for_stream_codec(&data["factory"], ctx.inc_depth()),
        _ => panic!(
            "unknown method {method}: {}",
            simd_json::to_string(data).unwrap()
        ),
    }
}

fn hardcoded_impl(ty: &str, mut ctx: Ctx) -> Option<TestCases> {
    Some(match ty {
        "net.minecraft.world.phys.Vec3::STREAM_CODEC" => TestCases::from_azalea_values([
            Vec3::new(12345., -999999999., 100000.),
            Vec3::new(0., 0., 0.),
        ]),
        "net.minecraft.network.codec.ByteBufCodecs::INT" => {
            // TestCases::from_azalea_values([0, 1, 2, -2, i32::MAX])
            TestCases::from_azalea_values([100, 0, 1, 2, -2, i32::MAX])
        }
        "net.minecraft.network.codec.ByteBufCodecs::FLOAT" => {
            TestCases::from_azalea_values([0., 1., f32::MAX, f32::NAN])
        }
        "net.minecraft.network.codec.ByteBufCodecs::DOUBLE" => {
            TestCases::from_azalea_values([0., 1., f64::MAX, f64::NAN])
        }
        "net.minecraft.network.codec.ByteBufCodecs::VAR_INT" => {
            TestCases::from_azalea_var_values([99, 1, 2, -2, i32::MAX])
        }
        "net.minecraft.network.codec.ByteBufCodecs::BOOL" => {
            TestCases::from_azalea_values([false, true])
        }
        "net.minecraft.resources.Identifier::STREAM_CODEC" => TestCases::from_azalea_values([
            "meow".to_owned(),
            "minecraft:meow".to_owned(),
            "meow:mrrp".to_owned(),
        ]),
        "net.minecraft.core.BlockPos::STREAM_CODEC" => {
            TestCases::from_azalea_values([BlockPos::ZERO, BlockPos::new(1234, -56, 789)])
        }
        "net.minecraft.core.UUIDUtil::STREAM_CODEC" => {
            TestCases::from_azalea_values([Uuid::from_u64_pair(123456789, 987654321)])
        }
        "net.minecraft.network.codec.ByteBufCodecs::GAME_PROFILE_PROPERTIES" => {
            TestCases::from_azalea_values([GameProfileProperties {
                map: [(
                    "game profile property name".to_owned(),
                    ProfilePropertyValue {
                        value: "property value".into(),
                        signature: None,
                    },
                )]
                .into_iter()
                .collect(),
            }])
        }
        "net.minecraft.core.component.DataComponentPatch::STREAM_CODEC" => {
            let mut samples = vec![ManualDataComponentPatch {
                positive: vec![],
                negative: vec![],
            }];
            if !ctx.seen_data_component_patch {
                ctx.seen_data_component_patch = true;
                let stream_codecs_map = get_stream_codecs_map();
                let codec = &stream_codecs_map["net.minecraft.core.component.TypedDataComponent::STREAM_CODEC"];
                for (idx, component) in codec["variants"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .enumerate()
                    .skip(14)
                    .take(1)
                {
                    println!("data component {}", component["id"]);
                    let mut test_cases_with_id = TestCases::from_azalea_var_values([idx as u32]);
                    test_cases_with_id.extend_first(&generate_test_cases_for_stream_codec(
                        &component["codec"],
                        ctx.inc_depth(),
                    ));
                    for test_case in test_cases_with_id.current {
                        samples.push(ManualDataComponentPatch {
                            positive: vec![test_case],
                            negative: vec![],
                        })
                    }
                }
            }

            TestCases::from_azalea_values(samples)
        }
        "net.minecraft.network.chat.ComponentSerialization::STREAM_CODEC"
        | "net.minecraft.network.chat.ComponentSerialization::TRUSTED_STREAM_CODEC" => {
            TestCases::from_azalea_values(FormattedText::default())
        }
        _ => return None,
    })
}

#[derive(Default, Clone)]
struct Ctx {
    depth: usize,
    seen_data_component_patch: bool,
    seen_dispatch: Arc<Vec<u64>>,
}
impl Ctx {
    fn inc_depth(&self) -> Self {
        let mut new = self.clone();
        new.depth += 1;
        new
    }
}

static DEFAULT_AZBUF_CTX: LazyLock<azalea_buf::Ctx> = LazyLock::new(|| {
    azalea_buf::Ctx::new(Box::leak(Box::new({
        let mut r = Registries::default();

        r.append(
            "damage_type".into(),
            vec![
                ("damage1".into(), Some(Default::default())),
                ("damage2".into(), Some(Default::default())),
                ("damage3".into(), Some(Default::default())),
            ],
        );

        fn insert_placeholders<T: Codec<NbtTag> + Default>(
            field: &mut RegistryType<T>,
            name: &str,
        ) {
            for i in 1..=3 {
                field
                    .map
                    .insert(format!("{name}{i}").into(), Default::default());
            }
        }

        insert_placeholders(&mut r.damage_type, "damage_type");
        insert_placeholders(&mut r.enchantment, "enchantment");
        insert_placeholders(&mut r.block_transformer, "block_transformer");
        insert_placeholders(&mut r.trim_material, "trim_material");
        insert_placeholders(&mut r.trim_pattern, "trim_pattern");
        insert_placeholders(&mut r.instrument, "instrument");
        insert_placeholders(&mut r.jukebox_song, "jukebox_song");
        insert_placeholders(&mut r.banner_pattern, "banner_pattern");
        insert_placeholders(&mut r.wolf_variant, "wolf_variant");
        insert_placeholders(&mut r.wolf_sound_variant, "wolf_sound_variant");
        insert_placeholders(&mut r.pig_variant, "pig_variant");
        insert_placeholders(&mut r.pig_sound_variant, "pig_sound_variant");
        insert_placeholders(&mut r.cow_variant, "cow_variant");
        insert_placeholders(&mut r.cow_sound_variant, "cow_sound_variant");
        insert_placeholders(&mut r.chicken_variant, "chicken_variant");
        insert_placeholders(&mut r.chicken_sound_variant, "chicken_sound_variant");
        insert_placeholders(&mut r.zombie_nautilus_variant, "zombie_nautilus_variant");
        insert_placeholders(&mut r.frog_variant, "frog_variant");
        insert_placeholders(&mut r.painting_variant, "painting_variant");
        insert_placeholders(&mut r.cat_variant, "cat_variant");
        insert_placeholders(&mut r.cat_sound_variant, "cat_sound_variant");
        insert_placeholders(&mut r.decorated_pot_pattern, "decorated_pot_pattern");

        r
    })))
});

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
                    v.azalea_write(*DEFAULT_AZBUF_CTX, &mut out).unwrap();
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
                    v.azalea_write_var(*DEFAULT_AZBUF_CTX, &mut out).unwrap();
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
}

struct ManualDataComponentPatch {
    positive: Vec<Vec<u8>>,
    negative: Vec<Vec<u8>>,
}
impl AzBuf for ManualDataComponentPatch {
    fn azalea_read(
        _: azalea_buf::Ctx,
        _: &mut Cursor<&[u8]>,
    ) -> Result<Self, azalea_buf::BufReadError> {
        unimplemented!()
    }

    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        (self.positive.len() as u32).azalea_write_var(ctx, buf)?;
        (self.negative.len() as u32).azalea_write_var(ctx, buf)?;

        for component in &self.positive {
            buf.write_all(component)?;
        }
        for component in &self.negative {
            buf.write_all(component)?;
        }

        Ok(())
    }
}
