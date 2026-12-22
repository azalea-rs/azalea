import lib.code.inventory
import lib.code.registry
import lib.code.version
import lib.code.utils
import lib.code.tags
import lib.extract


def generate(version_id: str):
    builtin_registries = lib.extract.get_builtin_registries_report(version_id)
    data_registries = lib.extract.get_data_registry_vanilla_defaults(version_id)
    pumpkin_registry_groups = lib.extract.get_pumpkin_data(
        version_id, "registry_groups"
    )

    lib.code.registry.generate_builtin_registries(builtin_registries)
    lib.code.registry.generate_data_registries(data_registries, pumpkin_registry_groups)
    lib.code.inventory.update_menus(builtin_registries["minecraft:menu"]["entries"])

    tags = lib.extract.get_tags(version_id)

    lib.code.tags.generate_tags(tags, builtin_registries, pumpkin_registry_groups)

    lib.code.utils.fmt()

    print("Done!")


if __name__ == "__main__":
    version_id = lib.code.version.get_version_id()
    generate(version_id)
