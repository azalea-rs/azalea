import json

from lib.utils import get_dir_location, identifier_to_path, to_camel_case

BUILTIN_REGISTRIES_DIR = get_dir_location(
    "../azalea-registry/azalea-registry-builtin/src/builtin.rs"
)
DATA_REGISTRIES_DIR = get_dir_location("../azalea-registry/src/data/mod.rs")

SYNCHRONIZED_REGISTRIES_DIR = get_dir_location(
    "../azalea-registry/src/holder/default/synchronized_registries.json"
)
UNSYNCHRONIZED_REGISTRIES_DIR = get_dir_location(
    "../azalea-registry/src/holder/default/unsynchronized_registries.json"
)


def generate_builtin_registries(registries: dict):
    with open(BUILTIN_REGISTRIES_DIR, "r") as f:
        code = f.read().split("\n")

    existing_registry_enum_names = set()

    declare_registries_code = []

    for registry_name_ident, registry in registries.items():
        # registry!(BlockKind, {
        #     Air => "minecraft:air",
        #     Stone => "minecraft:stone"
        # });
        if registry_name_ident.startswith("minecraft:"):
            registry_name_ident_unprefixed = registry_name_ident[len("minecraft:") :]
        else:
            registry_name_ident_unprefixed = registry_name_ident

        registry_enum_name = registry_name_to_enum_name(
            identifier_to_path(registry_name_ident)
        )

        existing_registry_enum_names.add(registry_enum_name)

        declare_registries_code.append(
            f'    "{registry_name_ident_unprefixed}" => {registry_enum_name},'
        )

        registry_code = []
        registry_code.append(f'enum {registry_enum_name} => "{registry_name_ident}" {{')
        registry_entries = sorted(
            registry["entries"].items(), key=lambda x: x[1]["protocol_id"]
        )
        for variant_name, _variant in registry_entries:
            variant_name = identifier_to_path(variant_name)
            variant_struct_name = to_camel_case(variant_name)
            registry_code.append(f'    {variant_struct_name} => "{variant_name}",')
        registry_code.append("}")

        # when we find a "registry! {" line, find the next line that starts
        # with "enum <name>" and replace that until we find a line that's "}"
        found = False
        in_registry_macro = False
        # map like {'    Azalea => "azalea",': ['/// ❤️']}
        line_attributes = {}
        for i, line in enumerate(list(code)):
            if not in_registry_macro and line == "registry! {":
                in_registry_macro = True
            elif in_registry_macro and line == registry_code[0]:
                # found it, now delete until we get to "}"
                code.pop(i)
                this_line_attributes = []
                while code[i] != "}":
                    line = code.pop(i)

                    if line.startswith("    ") and "=>" in line and line.endswith(","):
                        line_attributes[line] = this_line_attributes
                        this_line_attributes = []
                    else:
                        this_line_attributes.append(line)

                registry_code_with_attributes = []
                for line in registry_code:
                    this_line_attributes = line_attributes.get(line, [])
                    registry_code_with_attributes.extend(this_line_attributes)
                    registry_code_with_attributes.append(line)
                code[i] = "\n".join(registry_code_with_attributes)
                found = True
                break
        if not found:
            code.append("registry! {")
            code.append("\n".join(registry_code))
            code.append("}")
            code.append("")

    # delete the unused registries
    i = 0
    while i < len(code):
        if code[i] == "registry! {":
            # skip until we get to the enum line
            while not code[i].startswith("enum "):
                i += 1
            enum_name = code[i].split(" ")[1]
            if enum_name not in existing_registry_enum_names:
                i -= 1
                while code[i] != "}":
                    code.pop(i)
                code.pop(i)
                # close the registry! block
                code.pop(i)
        if code[i] == "declare_registries! {":
            # and update this macro when we come across it
            i += 1
            while code[i] != "}":
                code.pop(i)
            code.insert(i, "\n".join(declare_registries_code))

        else:
            i += 1

    with open(BUILTIN_REGISTRIES_DIR, "w") as f:
        f.write("\n".join(code))


# data_registries looks like { "enchantment": [ "aqua_affinity", ... ] }
def generate_data_registries(data_registries: dict, registry_groups: dict):
    with open(SYNCHRONIZED_REGISTRIES_DIR, "w") as f:
        filtered = {}
        for k, v in data_registries.items():
            if f"minecraft:{k}" in registry_groups["synchronized"]:
                filtered[k] = v
        f.write(json.dumps(filtered, indent=2))
    with open(UNSYNCHRONIZED_REGISTRIES_DIR, "w") as f:
        filtered = {}
        for k, v in data_registries.items():
            if f"minecraft:{k}" not in registry_groups["synchronized"]:
                filtered[k] = v
        f.write(json.dumps(filtered, indent=2))

    with open(DATA_REGISTRIES_DIR, "r") as f:
        code = f.read().split("\n")

    existing_registry_enum_names = set()
    for registry_name, registry_entries in data_registries.items():
        registry_enum_name = registry_name_to_enum_name(registry_name)
        existing_registry_enum_names.add(registry_enum_name)

    # delete the unused data registries
    i = 0
    while i < len(code):
        if code[i] == "data_registry! {":
            start_idx = i
            while not code[i].startswith("enum "):
                i += 1
            enum_name = code[i].split(" ")[1]
            if enum_name not in existing_registry_enum_names:
                print("removing data registry:", enum_name)
                i = start_idx
                while code[i] != "}":
                    code.pop(i)
                code.pop(i)
                # close the data_registry! block
                code.pop(i)
        else:
            i += 1

    for registry_name, registry_entries in data_registries.items():
        registry_entries = list(registry_entries)

        # data_registry! {
        #     enum Enchantment => "enchantment" {
        #         AquaAffinity => "minecraft:aqua_affinity",
        #     }
        # }

        registry_enum_name = registry_name_to_enum_name(registry_name)

        registry_code = []
        registry_code.append(f'enum {registry_enum_name} => "{registry_name}" {{')
        registry_entries.sort()
        for variant_name in registry_entries:
            variant_struct_name = to_camel_case(identifier_to_path(variant_name))
            registry_code.append(f'    {variant_struct_name} => "{variant_name}",')
        registry_code.append("}")

        # when we find a "data_registry! {" line, find the next line that starts
        # with "enum <name>" and replace that until we find a line that's "}"
        found = False
        in_registry_macro = False

        expected_variant_names = registry_entries
        found_variant_names = []

        for i, line in enumerate(list(code)):
            if not in_registry_macro and line == "data_registry! {":
                in_registry_macro = True
            elif in_registry_macro and line == registry_code[0]:
                # found it, now delete until we get to "}"
                found = True
                start_i = i
                while code[i] != "}":
                    i += 1
                    if '"' in code[i]:
                        found_variant_names.append(code[i].split('"')[1])
                if expected_variant_names != found_variant_names:
                    i = start_i
                    while code[i] != "}":
                        code.pop(i)
                    code[i] = "\n".join(registry_code)
                break
        if not found:
            print("new data registry:", registry_name)
            code.append("data_registry! {")
            code.append("\n".join(registry_code))
            code.append("}")
            code.append("")

    with open(DATA_REGISTRIES_DIR, "w") as f:
        f.write("\n".join(code))


def registry_name_to_enum_name(registry_name: str) -> str:
    if "/" in registry_name:
        prefix, registry_name = registry_name.rsplit("/")
        if prefix != "worldgen" or registry_name != "biome":
            registry_name = f"{prefix}_{registry_name}"

    registry_name = identifier_to_path(registry_name)

    if registry_name == "block_type":
        # avoid conflicting with BlockKind
        registry_name = "abstract_block_kind"
    elif registry_name.endswith("_type"):
        # change _type to _kind because that's Rustier (and because _type
        # is a reserved keyword)
        registry_name = registry_name[:-5] + "_kind"
    elif registry_name in {
        "menu",
        "block",
        "item",
        "banner_pattern",
        "sound_event",
        "trim_pattern",
        "trim_material",
    }:
        registry_name += "_kind"

    return to_camel_case(registry_name)
