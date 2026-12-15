# Extracting data from the Minecraft jars

import shutil
from .download import (
    get_latest_fabric_kotlin_version,
    get_pumpkin_extractor,
    get_server_jar,
    get_burger,
    get_client_jar,
    get_fabric_data,
)
from .utils import get_dir_location
from zipfile import ZipFile
import subprocess
import json
import re
import os


def generate_data_from_server_jar(version_id: str):
    if os.path.exists(get_dir_location(f"__cache__/generated-{version_id}")):
        return

    get_server_jar(version_id)
    os.system(
        f'cd {get_dir_location("__cache__")} && java -DbundlerMainClass=net.minecraft.data.Main -jar {get_dir_location(f"__cache__/server-{version_id}.jar")} --all --output "{get_dir_location(f"__cache__/generated-{version_id}")}"'
    )


def get_block_states_report(version_id: str):
    return get_report(version_id, "blocks")


def get_builtin_registries_report(version_id: str):
    return get_report(version_id, "registries")


def get_packets_report(version_id: str):
    return get_report(version_id, "packets")


def get_items_report(version_id: str):
    generate_data_from_server_jar(version_id)
    items_dir = get_dir_location(
        f"__cache__/generated-{version_id}/reports/minecraft/components/item"
    )
    if not os.path.exists(items_dir):
        return {}
    items = {}
    for root, dirs, files in os.walk(items_dir, topdown=False):
        for name in sorted(files):
            file = os.path.join(root, name)
            relative_path = file.replace(items_dir, "")[1:]
            if not file.endswith(".json"):
                continue
            with open(file, "r") as f:
                items[relative_path[:-5]] = json.load(f)["components"]

    return items


def get_report(version_id: str, name: str):
    generate_data_from_server_jar(version_id)
    with open(
        get_dir_location(f"__cache__/generated-{version_id}/reports/{name}.json"), "r"
    ) as f:
        return json.load(f)


def get_registry_tags(version_id: str, name: str):
    generate_data_from_server_jar(version_id)
    tags_directory = get_dir_location(
        f"__cache__/generated-{version_id}/data/minecraft/tags/{name}"
    )
    if not os.path.exists(tags_directory):
        return {}
    tags = {}
    for root, dirs, files in os.walk(tags_directory, topdown=False):
        for name in files:
            file = os.path.join(root, name)
            relative_path = file.replace(tags_directory, "")[1:]
            if not file.endswith(".json"):
                continue
            with open(file, "r") as f:
                tags[relative_path[:-5]] = json.load(f)
    return tags


def get_tags(version_id: str):
    generate_data_from_server_jar(version_id)
    tags_directory = get_dir_location(
        f"__cache__/generated-{version_id}/data/minecraft/tags"
    )
    if not os.path.exists(tags_directory):
        return {}

    tags = {}
    for registry in sorted(os.listdir(tags_directory)):
        tags[registry] = {}
        registry_tags_dir = os.path.join(tags_directory, registry)
        for root, dirs, files in os.walk(registry_tags_dir, topdown=False):
            for name in sorted(files):
                file = os.path.join(root, name)
                relative_path = file.replace(registry_tags_dir, "")[1:]
                if not file.endswith(".json"):
                    continue
                tag_name = relative_path.removesuffix(".json")

                # these are not actually part of the tag name
                not_prefixes = {"biome", "structure", "world_preset"}
                for p in not_prefixes:
                    if tag_name.startswith(f"{p}/"):
                        tag_name = tag_name[len(p) + 1 :]
                        break

                with open(file, "r") as f:
                    # prefix it with a # so we can use azalea's TagKey Codec to
                    # read it later
                    tags[registry]["#" + tag_name] = json.load(f)["values"]
    return tags


def get_data_registry_vanilla_defaults(version_id: str):
    """
    Returns the default values for every data registry entry.

    Note that data registries are decided by the server, and these defaults
    should not be considered by the client.
    """

    generate_data_from_server_jar(version_id)
    data_registries_dir = get_dir_location(
        f"__cache__/generated-{version_id}/data/minecraft"
    )

    registries = {}
    registry_defaults = {}

    def add_entries_in_dir(parent_dir: str, registry_name: str):
        entries = []
        for variant_dir in sorted(os.listdir(os.path.join(parent_dir, registry_name))):
            if variant_dir.endswith(".json"):
                entries.append(variant_dir[:-5])
        if len(entries) > 0:
            registries[registry_name] = entries
            registry_defaults[registry_name] = {}
            for entry in entries:
                entry_dir = os.path.join(parent_dir, registry_name, entry + ".json")
                with open(entry_dir, "r") as f:
                    registry_defaults[registry_name][entry] = json.load(f)

    for registry_name in sorted(os.listdir(data_registries_dir)):
        add_entries_in_dir(data_registries_dir, registry_name)

    for registry_name in sorted(
        os.listdir(os.path.join(data_registries_dir, "worldgen"))
    ):
        if registry_name == "biome":
            add_entries_in_dir(
                data_registries_dir, os.path.join("worldgen", registry_name)
            )

    return registry_defaults


python_command = None


def determine_python_command():
    return "venv/bin/python"


def run_python_command_and_download_deps(command):
    print(">", command)
    for _ in range(10):
        p = subprocess.Popen(command, stderr=subprocess.PIPE, shell=True)

        stderr = b""
        while True:
            data = p.stderr.read()
            if data == b"":
                break
            print(data.decode(), end="", flush=True)
            stderr += data

        regex_match = re.search(
            r"ModuleNotFoundError: No module named \'(\w+?)\'", stderr.decode()
        )
        if not regex_match:
            out, err = p.communicate()
            if out:
                print(out)
            if err:
                print(err)
            break
        missing_lib = regex_match.group(1)
        print("Missing required lib:", missing_lib)
        subprocess.run(
            f"venv/bin/pip install {missing_lib}",
            cwd=os.path.dirname(os.path.dirname(__file__)),
        )
    print("ok")


def get_burger_data_for_version(version_id: str):
    if not os.path.exists(get_dir_location(f"__cache__/burger-{version_id}.json")):
        get_burger()
        get_client_jar(version_id)

        print("\033[92mRunning azalea-burger...\033[m")
        run_python_command_and_download_deps(
            f"cd {get_dir_location('__cache__/azalea-burger')} && "
            f"venv/bin/python munch.py {get_dir_location('__cache__')}/client-{version_id}.jar "
            f"--output {get_dir_location('__cache__')}/burger-{version_id}.json "
        )
    with open(get_dir_location(f"__cache__/burger-{version_id}.json"), "r") as f:
        return json.load(f)


def get_pumpkin_data(version_id: str, category: str):
    assert "/" not in version_id
    assert "\\" not in version_id
    target_parent_dir = get_dir_location(f"__cache__/pumpkin-{version_id}")
    category_dir = f"{target_parent_dir}/{category}.json"

    if os.path.exists(category_dir):
        with open(category_dir, "r") as f:
            return json.load(f)

    pumpkin_dir = get_pumpkin_extractor()

    pumpkin_run_directory = f"{pumpkin_dir}/run"

    if os.path.exists(pumpkin_run_directory):
        shutil.rmtree(pumpkin_run_directory)
    os.makedirs(pumpkin_run_directory, exist_ok=True)
    with open(f"{pumpkin_run_directory}/eula.txt", "w") as f:
        f.write("eula=true")
    with open(f"{pumpkin_run_directory}/server.properties", "w") as f:
        f.write("server-port=0")

    fabric_data = get_fabric_data(version_id)[0]
    fabric_kotlin_version = get_latest_fabric_kotlin_version()

    gradle_properties = f"""# Done to increase the memory available to gradle.
org.gradle.jvmargs=-Xmx2G
org.gradle.parallel=true
# Fabric Properties
# check these on https://fabricmc.net/develop/
minecraft_version={version_id}
loader_version={fabric_data["loader"]["version"]}
kotlin_loader_version={fabric_kotlin_version}
# Mod Properties
mod_version=1.0-SNAPSHOT
maven_group=de.snowii
archives_base_name=extractor
"""
    with open(f"{pumpkin_dir}/gradle.properties", "w") as f:
        f.write(gradle_properties)

    # run ./gradlew runServer until it logs "(pumpkin_extractor) Done"
    p = subprocess.Popen(
        f"cd {pumpkin_dir} && ./gradlew clean && ./gradlew runServer",
        stderr=subprocess.PIPE,
        stdout=subprocess.PIPE,
        shell=True,
    )

    while True:
        data = p.stdout.readline().decode()
        print(">" + data, end="", flush=True)
        if "[Server thread/INFO] (pumpkin_extractor) Done" in data:
            print("Pumpkin extractor done")
            break
        if data == "":
            break

    p.terminate()
    # make sure we have a \n at the end :>
    print()

    # move the run/pumpkin_extractor_output directory to target_parent_dir
    # delete target_parent_dir if it's empty
    if os.path.exists(target_parent_dir):
        os.rmdir(target_parent_dir)
    os.rename(f"{pumpkin_dir}/run/pumpkin_extractor_output", target_parent_dir)

    with open(category_dir, "r") as f:
        return json.load(f)


def get_file_from_jar(version_id: str, file_dir: str):
    get_client_jar(version_id)
    with ZipFile(get_dir_location(f"__cache__/client-{version_id}.jar")) as z:
        with z.open(file_dir) as f:
            return f.read()


def get_en_us_lang(version_id: str):
    return json.loads(get_file_from_jar(version_id, "assets/minecraft/lang/en_us.json"))
