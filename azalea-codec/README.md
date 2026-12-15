# `azalea-codec`

A flexible library for handling serialization/deserialization of Minecraft data
structures.

This crate is effectively a port of
[Mojang's serialization library](https://github.com/Mojang/DataFixerUpper/tree/master/src/main/java/com/mojang/serialization),
but with really cool macros.

Despite being part of the [Azalea](https://azalea.rs) project, it does not have
mandatory dependencies on other Azalea crates, and you are not required to
interact with the rest of the Azalea ecosystem to use this crate. Thus, this
library should be possible to integrate into other protocol implementations
without too much difficulty.

You can implement arbitrary data types with the [`Codec`](azalea_codec_macros::Codec)
trait/macro, and arbitrary serialization formats with the [`Ops`] trait. A few
serialization formats come built-in as optional features.

## Features

- `serde_json`: support for `serde_json::Value` as a serialization format.
- `simd-json`: support for `simd_json::OwnedValue` as a serialization format.
- `simdnbt`: support for `simdnbt::owned::NbtTag` as a serialization format.
- `uuid`: support for `uuid::Uuid` as a data type.
- `indexmap`: support for `index_map::{IndexMap, IndexSet}` as data types.
- `parking_lot`: support for `parking_lot::{Mutex, RwLock}` as data types.

