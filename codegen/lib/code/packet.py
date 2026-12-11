import json

from lib.utils import identifier_to_path, to_snake_case, to_camel_case, get_dir_location
from lib.code.utils import burger_type_to_rust_type, write_packet_file
from typing import Optional
import os
import re


MOJMAP_TO_AZALEA_STATE_NAME_MAPPING = {
    # shorter name, i like it more
    "configuration": "config",
    # in the files mojang calls the directory "game" so we do that too
    "play": "game",
}
AZALEA_TO_MOJMAP_STATE_NAME_MAPPING = {
    v: k for k, v in MOJMAP_TO_AZALEA_STATE_NAME_MAPPING.items()
}

PACKETS_DIR = "../azalea-protocol/src/packets"

STREAM_CODECS_JSON_DIR = get_dir_location("../azalea-protocol/tests/stream_codecs.json")
STREAM_CODECS_TEST_DIR = get_dir_location(
    "../azalea-protocol/tests/test_stream_codecs.rs"
)


def generate_packet(packets_report, packet_name, direction, state):
    # mojmap_state = AZALEA_TO_MOJMAP_STATE_NAME_MAPPING.get(state, state)
    # _packet_report = packets_report[mojmap_state][direction]["minecraft:" + packet_name]

    code = []

    packet_derive_name = f"{to_camel_case(direction)}{to_camel_case(state)}Packet"

    packet_struct_name = to_camel_case(f"{direction}_{packet_name}")
    packet_module_name = get_packet_module_name(packet_name, direction)

    code.append("use azalea_buf::AzBuf;")
    code.append(f"use azalea_protocol_macros::{packet_derive_name};")
    code.append("")

    code.append(f"#[derive(Clone, Debug, AzBuf, PartialEq, {packet_derive_name})]")
    code.append(f"pub struct {packet_struct_name} {{")
    code.append("    TODO")
    code.append("}")

    write_packet_file(state, packet_module_name, "\n".join(code))

    # this won't handle writing to the packets/{state}/mod.rs file since we'd need to know the full packet list


def get_packet_module_name(packet_name: str, direction: str):
    return f"{direction[0]}_{get_packet_partial_module_name(packet_name)}"


def get_packet_partial_module_name(packet_name: str):
    return packet_name.replace("/", "_")


def set_packets(packets_report):
    common_dir = get_dir_location(f"{PACKETS_DIR}/common")

    for mojmap_state in packets_report:
        state = MOJMAP_TO_AZALEA_STATE_NAME_MAPPING.get(mojmap_state, mojmap_state)

        expected_packet_module_names = set()
        state_dir = get_dir_location(f"{PACKETS_DIR}/{state}")
        mod_rs_dir = get_dir_location(f"{state_dir}/mod.rs")

        serverbound_packets = packet_direction_report_to_packet_names(
            packets_report[mojmap_state]["serverbound"]
        )
        clientbound_packets = packet_direction_report_to_packet_names(
            packets_report[mojmap_state].get("clientbound", {})
        )

        # don't destroy the ::common references
        clientbound_references = {}
        serverbound_references = {}
        in_clientbound = False
        in_serverbound = False
        with open(mod_rs_dir, "r") as f:
            previous_code = f.read().splitlines()
        for line in previous_code:
            if line.strip() == "Clientbound => [":
                in_clientbound, in_serverbound = (True, False)
            elif line.strip() == "Serverbound => [":
                in_clientbound, in_serverbound = (False, True)
            elif line.startswith("        ") and line.endswith(",") and ":" in line:
                # must be a line with a reference, like `custom_payload: super::common::c_custom_payload,`
                ref_key, ref_value = line.strip(" ,").split(": ", 1)
                if in_clientbound:
                    clientbound_references[ref_key] = ref_value
                elif in_serverbound:
                    serverbound_references[ref_key] = ref_value

        code = []
        code.append(
            "// NOTE: This file is @generated automatically by codegen/packet.py."
        )
        code.append("// Don't edit it directly!")
        code.append("")
        code.append("use azalea_protocol_macros::declare_state_packets;")
        code.append("")
        code.append(f"declare_state_packets!({to_camel_case(state)}Packet,")
        code.append("    Clientbound => [")
        for packet_id, packet_name in enumerate(clientbound_packets):
            partial_module_name = get_packet_partial_module_name(packet_name)
            ref_value = clientbound_references.get(partial_module_name)
            if ref_value:
                code.append(f"        {partial_module_name}: {ref_value},")
            else:
                code.append(f"        {partial_module_name},")
            expected_packet_module_names.add(
                get_packet_module_name(packet_name, "clientbound")
            )
        code.append("    ],")
        code.append("    Serverbound => [")
        for packet_id, packet_name in enumerate(serverbound_packets):
            partial_module_name = get_packet_partial_module_name(packet_name)
            ref_value = serverbound_references.get(partial_module_name)
            if ref_value:
                code.append(f"        {partial_module_name}: {ref_value},")
            else:
                code.append(f"        {partial_module_name},")
            expected_packet_module_names.add(
                get_packet_module_name(packet_name, "serverbound")
            )
        code.append("    ]")
        code.append(");")
        code.append("")

        with open(mod_rs_dir, "w") as f:
            f.write("\n".join(code))

        existing_packet_module_names = set()
        # iterate over the directory
        for file in os.listdir(state_dir) + os.listdir(common_dir):
            if file.endswith(".rs") and file != "mod.rs":
                existing_packet_module_names.add(file[: -len(".rs")])

        for packet_module_name in (
            expected_packet_module_names - existing_packet_module_names
        ):
            direction = None
            if packet_module_name.startswith("c_"):
                direction = "clientbound"
            elif packet_module_name.startswith("s_"):
                direction = "serverbound"
            else:
                raise Exception(f"Invalid packet module name: {packet_module_name}")
            packet = packet_module_name[2:]
            generate_packet(packets_report, packet, direction, state)


def packet_direction_report_to_packet_names(report):
    name_to_id = {}
    for identifier, packet in report.items():
        packet_id = packet["protocol_id"]
        name_to_id[identifier_to_path(identifier)] = packet_id

    names_sorted = [name for name in sorted(name_to_id, key=lambda x: name_to_id[x])]
    return names_sorted


def set_stream_codecs(pumpkin_stream_codecs, burger_data):
    with open(STREAM_CODECS_JSON_DIR, "w") as f:
        f.write(json.dumps(pumpkin_stream_codecs, indent=2))

    test_code = []

    for burger_packet_key, packet in burger_data[0]["packets"]["packet"].items():
        # burger_packet_key is like PLAY_CLIENTBOUND_explode
        state, direction, packet_name = burger_packet_key.split("_", 2)
        state = state.lower()
        state = MOJMAP_TO_AZALEA_STATE_NAME_MAPPING.get(state, state)
        if state == "handshaking":
            state = "handshake"
        direction = direction.lower()

        # these don't really have useful protocol implementations
        if packet_name in {"bundle", "bundle_delimiter", "custom_payload"}:
            continue

        # must be like "net.minecraft.network.protocol.game.ClientboundExplodePacket"
        java_class_name = packet["class"].split(".")[0].replace("/", ".")
        # must be like "game::ClientboundExplode"
        azalea_struct_name = f"{state}::{to_camel_case(f'{direction}_{packet_name}')}"

        test_code.append(f'let key = "{java_class_name}::STREAM_CODEC";')
        test_code.append(
            f"test_case::<azalea_protocol::packets::{azalea_struct_name}>(key, &ctx);"
        )
        test_code.append("")

    code = f"""//! This code is @generated by codegen/genpackets.py, don't edit it manually!

use azalea_registry::{{holder::particle::Particle, item::components::patch::DataComponentPatch}};

use crate::stream_codecs::{{Ctx, test_case}};

mod stream_codecs;

#[test]
fn stream_codecs() {{
    let mut ctx = Ctx::default();

    // check some particularly expensive types first
    let key = "net.minecraft.core.component.DataComponentPatch::STREAM_CODEC";
    test_case::<DataComponentPatch>(key, &ctx);
    ctx.seen_data_component_patch = true;

    let key = "net.minecraft.core.particles.ParticleTypes::STREAM_CODEC";
    test_case::<Particle>(key, &ctx);
    ctx.check_seen_key(key);

    {"\n".join(test_code)}
}}
"""

    with open(STREAM_CODECS_TEST_DIR, "w") as f:
        f.write(code)
