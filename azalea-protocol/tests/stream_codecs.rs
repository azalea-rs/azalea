use std::{
    any::type_name,
    io::Cursor,
    sync::{Arc, LazyLock},
};

use azalea_auth::game_profile::{GameProfileProperties, ProfilePropertyValue};
use azalea_block::BlockState;
use azalea_buf::{AzBuf, AzBufVar, UnsizedByteArray, primitives::write_varint};
use azalea_chat::FormattedText;
use azalea_codec::Codec;
use azalea_core::{
    delta::LpVec3,
    position::{BlockPos, ChunkPos, Vec3},
};
use azalea_crypto::signing::MessageSignature;
use azalea_entity::Quaternion;
use azalea_protocol::{
    common::{
        bitset::BitSet,
        optional_nbt_tag::{OptionalNbtCompound, OptionalNbtTag},
    },
    packets::game::{
        ServerboundPlayerInput, c_commands,
        c_map_item_data::{MapPatch, OptionalMapPatch},
        c_player_chat::PackedMessageSignature,
        c_update_advancements::DisplayInfo,
        c_waypoint::TrackedWaypoint,
        s_use_item_on::BlockHit,
    },
};
use azalea_registry::{
    builtin::SoundEventKind,
    holder::{Registries, RegistryType, sound::SoundEvent},
};
use simd_json::{owned::Value, prelude::*};
use simdnbt::owned::{NbtCompound, NbtTag};
use uuid::Uuid;

pub fn test_case<T: AzBuf>(stream_codec_key: &str, ctx: &Ctx) {
    let codec = &get_stream_codecs_map()
        .get(stream_codec_key)
        .unwrap_or_else(|| panic!("{stream_codec_key} missing"));
    if codec["method"] == "ofMember" || codec["method"] == "of" {
        println!("{stream_codec_key} has a manual implementation, nothing to do");
        return;
    }

    println!(
        "testing {stream_codec_key} against {}",
        std::any::type_name::<T>()
    );

    let mut serial = Vec::new();

    if let Some(section) = hardcoded_impl(stream_codec_key, ctx.inc_depth()) {
        serial.push(section);
    } else {
        generate_test_cases_for_stream_codec(codec, ctx.clone(), &mut serial);
    }

    let mut num_test_cases = 0;
    let mut passed = 0;

    println!("generated test cases");

    recursive_test(Section::Serial(serial), &mut |test_case| {
        num_test_cases += 1;

        if num_test_cases > 100_000 {
            panic!("too many tests");
        }

        let mut buf = Cursor::new(&test_case[..]);
        if T::azalea_read(*DEFAULT_AZBUF_CTX, &mut buf).is_err() {
            println!("failed on test #{num_test_cases}");
            reread_with_trace::<T>(buf);
        }
        if buf.position() != test_case.len() as u64 {
            println!("failed on test #{num_test_cases}");
            reread_with_trace::<T>(buf);
        }
        passed += 1;
    });

    println!("{} - {passed}/{num_test_cases}", type_name::<T>())
}

fn reread_with_trace<T: AzBuf>(mut buf: Cursor<&[u8]>) -> ! {
    // you should set AZALEA_LOG_ALL_PACKET_FIELDS=1 for this to be useful
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .init();

    buf.set_position(0);
    let err = T::azalea_read(*DEFAULT_AZBUF_CTX, &mut buf);

    if let Err(err) = err {
        panic!(
            "error while reading {:?}: {err}, stopped at position {}/{}",
            buf.get_ref(),
            buf.position(),
            buf.get_ref().len()
        );
    } else {
        panic!("leftover data after reading {:?}", buf.get_ref());
    }
}

fn recursive_test(section: Section, cb: &mut dyn FnMut(&[u8])) {
    match section {
        Section::Serial(sections) => {
            let mut all_options = Vec::new();

            for s in sections {
                let mut options_for_section = Vec::new();
                recursive_test(s, &mut |buf| {
                    options_for_section.push(buf.to_owned().into_boxed_slice());
                });
                all_options.push(options_for_section);
            }

            let mut base = Vec::new();
            for o in &all_options {
                // always default to the first option
                base.push(o[0].clone());
            }

            // test the base first, since this won't get tried again
            let mut buf = Vec::new();
            {
                for part in &base {
                    buf.extend(part);
                }
                cb(&buf);
                buf.clear();
            }

            for (varying_option_idx, varying_to_options) in all_options.iter().enumerate() {
                // skip the first option, otherwise we'd end up retrying the
                // base buf a bunch of times
                for varying_to in &varying_to_options[1..] {
                    for (idx, base_section) in base.iter().enumerate() {
                        if idx == varying_option_idx {
                            buf.extend(varying_to);
                        } else {
                            buf.extend(base_section);
                        }
                    }
                    cb(&buf);
                    buf.clear();
                }
            }
        }
        Section::Bytes(items) => cb(&items),
        Section::Branching(sections) => {
            for s in sections {
                recursive_test(s, cb);
            }
        }
        Section::LengthPrefixed(section) => {
            let mut buf = Vec::new();
            recursive_test(*section, &mut |inner| {
                buf.clear();
                write_varint(inner.len() as i32, &mut buf).unwrap();
                buf.extend(inner);
                cb(&buf);
            });
        }
    }
}

fn get_stream_codecs_map() -> &'static Value {
    static STREAM_CODECS_MAP: LazyLock<Value> = LazyLock::new(|| {
        let data = include_str!("stream_codecs.json");
        let mut data = data.to_owned().into_bytes();
        simd_json::from_slice::<Value>(&mut data).unwrap()
    });
    &*STREAM_CODECS_MAP
}

#[derive(Clone, Debug)]
enum Section {
    Serial(Vec<Section>),
    Bytes(Vec<u8>),
    Branching(Vec<Section>),
    LengthPrefixed(Box<Section>),
}
impl Section {
    fn from_azalea_value(v: impl AzBuf) -> Self {
        let mut out = Vec::new();
        v.azalea_write(*DEFAULT_AZBUF_CTX, &mut out).unwrap();
        Self::Bytes(out)
    }
    fn from_azalea_var_value(v: impl AzBufVar) -> Self {
        let mut out = Vec::new();
        v.azalea_write_var(*DEFAULT_AZBUF_CTX, &mut out).unwrap();
        Self::Bytes(out)
    }

    fn from_azalea_values<T: AzBuf>(values: impl IntoIterator<Item = T>) -> Self {
        let possibilities = values.into_iter().map(Section::from_azalea_value).collect();
        Self::Branching(possibilities)
    }
    fn from_azalea_var_values<T: AzBufVar>(values: impl IntoIterator<Item = T>) -> Self {
        let possibilities = values
            .into_iter()
            .map(Section::from_azalea_var_value)
            .collect();
        Self::Branching(possibilities)
    }
}

fn generate_test_cases_for_stream_codec(
    mut data: &'static Value,
    mut ctx: Ctx,
    serial: &mut Vec<Section>,
) {
    let original_data = data;

    // if the type is a string, then it has to be looked up in the map
    if let Some(ty) = data.as_str() {
        // resolve some primitive types
        if let Some(section) = hardcoded_impl(ty, ctx.inc_depth()) {
            serial.push(section);
            return;
        }

        data = &get_stream_codecs_map()[ty];
    }

    if let Some(data) = data.as_str() {
        if data.starts_with("unknown class:") {
            panic!("resolving unimplemented type: {data:?}")
        }
    }

    let Some(method) = data.get_str("method") else {
        panic!("missing method on {data:?}")
    };
    match method {
        "unit" => {}
        "composite" => {
            for field in data["fields"].as_array().unwrap() {
                generate_test_cases_for_stream_codec(&field["type"], ctx.inc_depth(), serial);
            }
        }
        "optional" => {
            let mut branching = Vec::new();
            // first branch is Empty
            branching.push(Section::from_azalea_var_value(0));

            if ctx.depth < 128 {
                let mut serial = Vec::new();
                // second branch is Present
                serial.push(Section::from_azalea_var_value(1));
                generate_test_cases_for_stream_codec(
                    &data["original"],
                    ctx.inc_depth(),
                    &mut serial,
                );
                branching.push(Section::Serial(serial));
            }

            serial.push(Section::Branching(branching));
        }
        "map" => {
            if let Some(inner) = data.get("inner") {
                return generate_test_cases_for_stream_codec(inner, ctx.inc_depth(), serial);
            }

            let mut branching = Vec::new();
            branching.push(Section::from_azalea_var_value(0));
            if ctx.depth < 128 {
                let mut serial = Vec::new();
                serial.push(Section::from_azalea_var_value(1));
                let key_codec = &data["keyCodec"];
                generate_test_cases_for_stream_codec(&key_codec, ctx.inc_depth(), &mut serial);
                let value_codec = &data["valueCodec"];
                generate_test_cases_for_stream_codec(&value_codec, ctx.inc_depth(), &mut serial);

                branching.push(Section::Serial(serial));
            }

            serial.push(Section::Branching(branching));
        }
        "mapStream" => {
            generate_test_cases_for_stream_codec(&data["inner"], ctx.inc_depth(), serial)
        }
        "registry" => serial.push(Section::from_azalea_var_values([0, 1, 2])),
        "holderRegistry" => serial.push(Section::from_azalea_var_values([0, 1, 2])),
        "dispatch" => {
            if let Some(variants) = data.get_array("variants") {
                // if we've already done this Value before, don't waste our time
                // on every branch
                let limited = ctx.check_seen(data);

                let mut branches = Vec::new();
                for (idx, variant) in variants.iter().enumerate() {
                    let mut serial = Vec::new();
                    serial.push(Section::from_azalea_var_value(idx as i32));

                    // this is missing on DebugSubscription$Event and
                    // DebugSubscription$Update, since the extractor seemingly
                    // always gets a null pointer when extracting those. i think
                    // it might be a Minecraft bug? i haven't tested in-game,
                    // tho.
                    if let Some(codec) = variant.get("codec") {
                        generate_test_cases_for_stream_codec(codec, ctx.inc_depth(), &mut serial);
                    }

                    branches.push(Section::Serial(serial));

                    if limited {
                        break;
                    }
                }

                serial.push(Section::Branching(branches));
                return;
            }

            // must be a reference to an idMapper with streamCodec variants
            let mut mapper = &data["key"];
            if let Some(key) = mapper.as_str() {
                mapper = &get_stream_codecs_map()[key];

                // special case, value is a fromCodecWithRegistries for this one
                if key
                    == "net.minecraft.core.component.predicates.DataComponentPredicate$Type::STREAM_CODEC"
                {
                    generate_test_cases_for_stream_codec(mapper, ctx.inc_depth(), serial);
                    serial.push(Section::from_azalea_value(NbtTag::Compound(
                        NbtCompound::default(),
                    )));
                    return;
                }
            }

            assert_eq!(mapper["method"], "enumCodec");
            let mut branches = Vec::new();
            for (idx, variant) in mapper["variants"].as_array().unwrap().iter().enumerate() {
                let mut serial = Vec::new();
                serial.push(Section::from_azalea_var_value(idx as i32));
                generate_test_cases_for_stream_codec(
                    &variant["streamCodec"],
                    ctx.inc_depth(),
                    &mut serial,
                );

                branches.push(Section::Serial(serial));
            }
            serial.push(Section::Branching(branches));
        }
        "holder" => {
            // let registry_key = data["registryKey"].as_str().unwrap();
            type SpecificHolder = SoundEvent;

            // reference
            let mut branches = Vec::new();
            branches.push(Section::from_azalea_values([
                SpecificHolder::Reference(SoundEventKind::try_from(0).unwrap()),
                SpecificHolder::Reference(SoundEventKind::try_from(1).unwrap()),
                SpecificHolder::Reference(SoundEventKind::try_from(2).unwrap()),
            ]));

            // direct
            let mut direct_serial = Vec::new();
            direct_serial.push(Section::from_azalea_var_value(0));
            generate_test_cases_for_stream_codec(
                &data["directCodec"],
                ctx.inc_depth(),
                &mut direct_serial,
            );
            branches.push(Section::Serial(direct_serial));

            serial.push(Section::Branching(branches))
        }
        "holderSet" => {
            // let registry_key = data["registryKey"].as_str().unwrap();
            type SpecificHolderSet = azalea_registry::HolderSet<SoundEventKind>;
            serial.push(Section::from_azalea_values([
                SpecificHolderSet::Direct {
                    contents: vec![SoundEventKind::try_from(1).unwrap()],
                },
                SpecificHolderSet::Named {
                    key: "holderset_key".into(),
                    contents: vec!["holderset_contents".into()],
                },
            ]))
        }
        "collection" => {
            let mut branches = Vec::new();
            branches.push(Section::from_azalea_var_value(0));

            if ctx.depth < 128 {
                let mut element_serial = Vec::new();
                generate_test_cases_for_stream_codec(
                    &data["elementCodec"],
                    ctx.inc_depth(),
                    &mut element_serial,
                );
                let element_section = Section::Serial(element_serial);

                let mut serial = Vec::new();
                serial.push(Section::from_azalea_var_value(1));
                serial.push(element_section.clone());
                branches.push(Section::Serial(serial));

                let mut serial = Vec::new();
                serial.push(Section::from_azalea_var_value(2));
                serial.push(element_section.clone());
                serial.push(element_section);
                branches.push(Section::Serial(serial));
            }

            serial.push(Section::Branching(branches));
        }
        "fixedSizeCollection" => {
            let size = data["size"].as_usize().unwrap();

            let mut element_serial = Vec::new();
            generate_test_cases_for_stream_codec(
                &data["elementCodec"],
                ctx.inc_depth(),
                &mut element_serial,
            );
            for _ in 0..size {
                serial.push(Section::Serial(element_serial.clone()));
            }
        }
        "either" => {
            let mut branches = Vec::new();

            let mut left_serial = Vec::new();
            left_serial.push(Section::from_azalea_var_value(1));
            generate_test_cases_for_stream_codec(
                &data["leftCodec"],
                ctx.inc_depth(),
                &mut left_serial,
            );
            branches.push(Section::Serial(left_serial));

            let mut right_serial = Vec::new();
            right_serial.push(Section::from_azalea_var_value(0));
            generate_test_cases_for_stream_codec(
                &data["rightCodec"],
                ctx.inc_depth(),
                &mut right_serial,
            );
            branches.push(Section::Serial(right_serial));

            serial.push(Section::Branching(branches));
        }
        "idMapper" => {
            let by_id = data["byId"].as_str().unwrap();
            match by_id {
                "net.minecraft.world.level.block.state.BlockState" => {
                    serial.push(Section::from_azalea_values([
                        BlockState::try_from(0).unwrap(),
                        BlockState::try_from(1).unwrap(),
                        BlockState::try_from(9999).unwrap(),
                        BlockState::try_from(BlockState::MAX_STATE).unwrap(),
                    ]));
                }
                _ => {
                    serial.push(Section::from_azalea_var_values([0, 1, 2]));
                    // panic!("unknown idMapper {by_id}")
                }
            }
        }
        "enumCodec" => {
            let variants = data["variants"].as_array().unwrap();
            if variants.len() > 0 {
                serial.push(Section::from_azalea_var_values([
                    0i32,
                    (variants.len() - 1) as i32,
                ]));
            } else {
                serial.push(Section::from_azalea_var_values([0i32]));
            }
        }
        "fromCodecWithRegistries" => serial.push(Section::from_azalea_value(NbtTag::Compound(
            NbtCompound::default(),
        ))),
        "tagCodec" => serial.push(Section::from_azalea_values([
            NbtTag::Compound(NbtCompound::default()),
            NbtTag::String("tagCodec string".into()),
        ])),
        "fromCodec" => {
            generate_test_cases_for_stream_codec(&data["original"], ctx.inc_depth(), serial)
        }
        "validatedStreamCodec" => {
            generate_test_cases_for_stream_codec(&data["codec"], ctx.inc_depth(), serial)
        }
        "lenientJson" => serial.push(Section::from_azalea_value("\"lenientJson\"".to_owned())),
        "stringUtf8" => {
            // let limit = data["maxStringLength"].as_u32().unwrap();
            serial.push(Section::from_azalea_value("string".to_owned()))
        }
        "byteArray" => {
            // let limit = data["maxSize"].as_u32().unwrap();
            serial.push(Section::from_azalea_values([
                vec![],
                vec![1u8, 2, 254, 255],
            ]))
        }
        "recursive" => {
            let limited = ctx.check_seen(data);
            if limited {
                // don't waste time with recursing multiple times
                ctx.depth += 1024;
            }

            generate_test_cases_for_stream_codec(&data["factory"], ctx.inc_depth(), serial)
        }
        "createOptionalStreamCodec" => {
            // specifically for itemstacks

            let mut branching = Vec::new();
            branching.push(Section::from_azalea_var_value(0));

            let mut present_serial = Vec::new();
            present_serial.push(Section::from_azalea_var_value(12345)); // this number is the item count
            generate_test_cases_for_stream_codec(
                &get_stream_codecs_map()["net.minecraft.world.item.Item::STREAM_CODEC"],
                ctx.inc_depth(),
                &mut present_serial,
            );
            generate_test_cases_for_stream_codec(
                &data["patchCodec"],
                ctx.inc_depth(),
                &mut present_serial,
            );
            branching.push(Section::Serial(present_serial));

            serial.push(Section::Branching(branching));
        }
        "fixedBitSet" => {
            let num_bits = data["size"].as_usize().unwrap();
            let num_bytes = num_bits.div_ceil(8);
            serial.push(Section::from_azalea_value(UnsizedByteArray(vec![
                0u8;
                num_bytes
            ])))
        }
        "lengthPrefixed" => {
            // let max_size = data["maxSize"].as_usize().unwrap();

            let original = &data["original"];
            let mut inner_serial = Vec::new();
            generate_test_cases_for_stream_codec(original, ctx, &mut inner_serial);
            serial.push(Section::LengthPrefixed(Box::new(Section::Serial(
                inner_serial,
            ))));
        }
        "optionalTagCodec" => serial.push(Section::from_azalea_values([
            OptionalNbtTag(None),
            OptionalNbtTag(Some(NbtTag::String("optionalTagCodec string".into()))),
        ])),
        _ => panic!(
            "unknown method {method}: {}",
            simd_json::to_string(original_data).unwrap()
        ),
    }
}

fn hardcoded_impl(ty: &str, mut ctx: Ctx) -> Option<Section> {
    Some(match ty {
        "net.minecraft.world.phys.Vec3::STREAM_CODEC" => Section::from_azalea_values([
            Vec3::new(12345., -999999999., 100000.),
            Vec3::new(0., 0., 0.),
        ]),
        "net.minecraft.network.codec.ByteBufCodecs::BYTE" => {
            Section::from_azalea_values([0, 1, i8::MAX, i8::MIN])
        }
        "net.minecraft.network.codec.ByteBufCodecs::SHORT"
        | "net.minecraft.network.codec.ByteBufCodecs::UNSIGNED_SHORT" => {
            Section::from_azalea_values([0, 1, i16::MAX, i16::MIN])
        }
        "net.minecraft.network.codec.ByteBufCodecs::INT" => {
            Section::from_azalea_values([0, 1, 9999, i32::MAX])
        }
        "net.minecraft.network.codec.ByteBufCodecs::LONG" => {
            Section::from_azalea_values([0, 1, 9999, i64::MAX])
        }
        "net.minecraft.network.codec.ByteBufCodecs::FLOAT" => {
            Section::from_azalea_values([0., 1., f32::MAX, f32::NAN])
        }
        "net.minecraft.network.codec.ByteBufCodecs::DOUBLE" => {
            Section::from_azalea_values([0., 1., f64::MAX, f64::NAN])
        }
        "net.minecraft.network.codec.ByteBufCodecs::VAR_INT"
        | "net.minecraft.network.codec.ByteBufCodecs::CONTAINER_ID" => {
            Section::from_azalea_var_values([0, 1, 9999, i32::MIN, i32::MAX])
        }
        "net.minecraft.network.codec.ByteBufCodecs::VAR_LONG" => {
            Section::from_azalea_var_values([0, 1, 9999, i64::MIN, i64::MAX])
        }
        "net.minecraft.network.codec.ByteBufCodecs::BOOL" => {
            Section::from_azalea_values([false, true])
        }
        "net.minecraft.network.codec.ByteBufCodecs::BIT_SET" => Section::from_azalea_values([
            BitSet::default(),
            BitSet {
                data: vec![1, 2, 3].into(),
            },
        ]),
        "net.minecraft.resources.Identifier::STREAM_CODEC" => Section::from_azalea_values([
            "meow".to_owned(),
            "minecraft:meow".to_owned(),
            "meow:mrrp".to_owned(),
        ]),
        "net.minecraft.core.BlockPos::STREAM_CODEC" => {
            Section::from_azalea_values([BlockPos::ZERO, BlockPos::new(1234, -56, 789)])
        }
        "net.minecraft.world.level.ChunkPos::STREAM_CODEC" => {
            Section::from_azalea_values([ChunkPos::ZERO, ChunkPos::new(12345, 98765)])
        }
        "net.minecraft.core.UUIDUtil::STREAM_CODEC" => {
            Section::from_azalea_values([Uuid::from_u64_pair(123456789, 987654321)])
        }
        "net.minecraft.network.codec.ByteBufCodecs::BYTE_ARRAY" => {
            Section::from_azalea_values([vec![], vec![0, 1, -1, i8::MAX, i8::MIN]])
        }
        "net.minecraft.network.codec.ByteBufCodecs::LONG_ARRAY" => {
            Section::from_azalea_values([vec![], vec![0, 1, -1, i64::MAX, i64::MIN]])
        }
        "net.minecraft.network.codec.ByteBufCodecs::QUATERNIONF" => Section::from_azalea_values([
            Quaternion::default(),
            Quaternion {
                x: f32::MAX,
                y: 123456789.,
                z: 0.,
                w: f32::MIN,
            },
        ]),
        "net.minecraft.network.codec.ByteBufCodecs::GAME_PROFILE_PROPERTIES" => {
            Section::from_azalea_values([GameProfileProperties {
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
        "net.minecraft.core.component.DataComponentPatch::DELIMITED_STREAM_CODEC" => {
            Section::LengthPrefixed(Box::new(hardcoded_impl(
                "net.minecraft.core.component.DataComponentPatch::STREAM_CODEC",
                ctx,
            )?))
        }
        "net.minecraft.core.component.DataComponentPatch::STREAM_CODEC" => {
            let mut branches = Vec::new();

            let mut empty_serial = Vec::new();
            // DataComponentPatch
            empty_serial.push(Section::from_azalea_var_value(0));
            empty_serial.push(Section::from_azalea_var_value(0));
            branches.push(Section::Serial(empty_serial));

            if !ctx.seen_data_component_patch {
                ctx.seen_data_component_patch = true;
                let stream_codecs_map = get_stream_codecs_map();
                let codec = &stream_codecs_map["net.minecraft.core.component.TypedDataComponent::STREAM_CODEC"];
                for (idx, component) in codec["variants"].as_array().unwrap().iter().enumerate() {
                    let mut serial = Vec::new();

                    // DataComponentPatch
                    serial.push(Section::from_azalea_var_value(1)); // positive
                    serial.push(Section::from_azalea_var_value(0)); // negative

                    // positive
                    serial.push(Section::from_azalea_var_value(idx as u32));
                    generate_test_cases_for_stream_codec(
                        &component["codec"],
                        ctx.inc_depth(),
                        &mut serial,
                    );
                    // negative (except we don't bother testing negatives)

                    branches.push(Section::Serial(serial));
                }
            }

            Section::Branching(branches)
        }
        "net.minecraft.network.chat.ComponentSerialization::STREAM_CODEC"
        | "net.minecraft.network.chat.ComponentSerialization::TRUSTED_STREAM_CODEC"
        | "net.minecraft.network.chat.ComponentSerialization::TRUSTED_CONTEXT_FREE_STREAM_CODEC" => {
            Section::from_azalea_values(FormattedText::default())
        }
        "net.minecraft.network.protocol.game.ClientboundCommandsPacket::ENTRY_STREAM_CODEC" => {
            // it's a shame that this isn't a stream codec since this packet is
            // quite weird
            Section::from_azalea_value(c_commands::Entry::default())
        }
        "net.minecraft.network.chat.MessageSignature$Packed::STREAM_CODEC" => {
            Section::from_azalea_value(PackedMessageSignature::Id(0))
        }
        "net.minecraft.network.chat.MessageSignature::STREAM_CODEC" => {
            Section::from_azalea_value(MessageSignature { bytes: [0; 256] })
        }
        "net.minecraft.network.codec.ByteBufCodecs::COMPOUND_TAG"
        | "net.minecraft.network.codec.ByteBufCodecs::TRUSTED_COMPOUND_TAG" => {
            Section::from_azalea_value(NbtCompound::default())
        }
        "net.minecraft.network.codec.ByteBufCodecs::OPTIONAL_COMPOUND_TAG" => {
            Section::from_azalea_values([
                OptionalNbtCompound(None),
                OptionalNbtCompound(Some(Default::default())),
            ])
        }
        "net.minecraft.world.level.saveddata.maps.MapItemSavedData$MapPatch::STREAM_CODEC" => {
            Section::from_azalea_values([
                OptionalMapPatch(None),
                OptionalMapPatch(Some(MapPatch::default())),
            ])
        }
        "net.minecraft.world.phys.Vec3::LP_STREAM_CODEC" => Section::from_azalea_values([
            LpVec3::Zero,
            LpVec3::from_vec3(Vec3::new(1., 2., 3.)),
            LpVec3::from_vec3(Vec3::new(10000000., -99., 0.01)),
        ]),
        "net.minecraft.advancements.DisplayInfo::STREAM_CODEC" => {
            Section::from_azalea_values([DisplayInfo::default()])
        }
        "net.minecraft.world.waypoints.TrackedWaypoint::STREAM_CODEC" => {
            Section::from_azalea_values([TrackedWaypoint::default()])
        }
        "net.minecraft.world.entity.player.Input::STREAM_CODEC" => {
            Section::from_azalea_values([ServerboundPlayerInput::default()])
        }
        "net.minecraft.world.phys.BlockHitResult::STREAM_CODEC" => {
            Section::from_azalea_values([BlockHit::default()])
        }
        "net.minecraft.network.protocol.status.ClientboundStatusResponsePacket::STREAM_CODEC" => {
            // this is needed otherwise we would try a string for the json,
            // which is invalid for this
            Section::from_azalea_value("{\"invalid\":1}".to_owned())
        }
        "net.minecraft.network.protocol.handshake.ClientIntent::STREAM_CODEC" => {
            // 0 is invalid, so don't try it
            Section::from_azalea_var_values([1, 2, 3])
        }
        _ => return None,
    })
}

#[derive(Default, Clone)]
pub struct Ctx {
    depth: usize,
    pub seen_data_component_patch: bool,
    seen_hashes: Arc<Vec<u64>>,
}
impl Ctx {
    fn inc_depth(&self) -> Self {
        let mut new = self.clone();
        new.depth += 1;
        new
    }

    pub fn check_seen_key(&mut self, key: &'static str) -> bool {
        self.check_seen(&get_stream_codecs_map()[key])
    }

    pub fn check_seen(&mut self, data: &'static Value) -> bool {
        let data_hash = data as *const Value as usize as u64;
        let seen = self.seen_hashes.contains(&data_hash);
        if !seen {
            let mut seen_hashes = (*self.seen_hashes).clone();
            seen_hashes.push(data_hash);
            self.seen_hashes = Arc::new(seen_hashes);
        }
        seen
    }
}

static DEFAULT_AZBUF_CTX: LazyLock<azalea_buf::Ctx> = LazyLock::new(|| {
    azalea_buf::Ctx::new(Box::leak(Box::new({
        let mut r = Registries::default();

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

        // TODO: we should have a thing to get the default vanilla server
        // registry
        insert_placeholders(&mut r.dimension_type, "dimension_type");
        insert_placeholders(&mut r.enchantment, "enchantment");
        insert_placeholders(&mut r.damage_type, "damage_type");
        insert_placeholders(&mut r.chat_type, "chat_type");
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
        insert_placeholders(&mut r.world_clock, "world_clock");
        insert_placeholders(&mut r.dialog, "dialog");

        r
    })))
});
