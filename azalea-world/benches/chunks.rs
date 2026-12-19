use std::hint::black_box;

use azalea_block::BlockStates;
use azalea_core::position::{BlockPos, ChunkBlockPos, ChunkPos};
use azalea_registry::builtin::BlockKind;
use azalea_world::{BitStorage, Chunk, ChunkStorage, find_blocks::find_blocks_in_chunk};
use criterion::{BatchSize, Bencher, Criterion, criterion_group, criterion_main};

fn bench_chunks(c: &mut Criterion) {
    c.bench_function("Chunk::set", |b| {
        b.iter(|| {
            let mut chunk = Chunk::default();

            for x in 0..16 {
                for z in 0..16 {
                    chunk.set_block_state(
                        &ChunkBlockPos::new(x, 1, z),
                        BlockKind::Bedrock.into(),
                        0,
                    );
                }
            }

            black_box(chunk);
        });
    });

    c.bench_function("ChunkStorage::get_block_state", |b| {
        b.iter(|| {
            let mut storage = ChunkStorage::default();

            let chunk = storage.upsert(ChunkPos::new(0, 0), Chunk::default());

            for x in 0..16 {
                for z in 0..16 {
                    for y in 0..16 {
                        black_box(storage.get_block_state(BlockPos::new(x, y, z)));
                    }
                }
            }

            black_box(chunk);
        });
    });
}

fn bench_bitstorage_with(b: &mut Bencher, bits: usize, size: usize) {
    let mut storage = BitStorage::new(bits, size, None).unwrap();
    b.iter_batched(
        || {
            // let index = rand
            let mut vec = Vec::with_capacity(size);
            for _ in 0..size {
                vec.push(rand::random_range(0..size));
            }
            vec
        },
        |indices| {
            for index in indices {
                storage.set(index, 1);
            }
        },
        BatchSize::SmallInput,
    );
    black_box(storage);
}

fn bench_bitstorage(c: &mut Criterion) {
    c.bench_function("BitStorage::set (1 bit per entry)", |b| {
        bench_bitstorage_with(b, 1, 4096)
    });
    c.bench_function("BitStorage::set (2 bits per entry)", |b| {
        bench_bitstorage_with(b, 2, 4096)
    });
    c.bench_function("BitStorage::set (3 bits per entry)", |b| {
        bench_bitstorage_with(b, 3, 4096)
    });
}

fn chunk_with_kinds(kinds: &[BlockKind]) -> Chunk {
    let mut chunk = Chunk::default();
    let mut i = 0;
    for y in 0..128 {
        for z in 0..16 {
            for x in 0..16 {
                let kind = kinds[i % kinds.len()];
                chunk.set_block_state(&ChunkBlockPos::new(x, y, z), kind.into(), 0);
                i += 7;
            }
        }
    }
    chunk
}

fn bench_find_blocks(c: &mut Criterion) {
    let few = [BlockKind::Stone, BlockKind::Dirt, BlockKind::DiamondOre];
    let many = [
        BlockKind::Stone,
        BlockKind::Dirt,
        BlockKind::Granite,
        BlockKind::Diorite,
        BlockKind::Andesite,
        BlockKind::Gravel,
        BlockKind::Sand,
        BlockKind::Deepslate,
        BlockKind::Tuff,
        BlockKind::Cobblestone,
        BlockKind::OakPlanks,
        BlockKind::SprucePlanks,
        BlockKind::BirchPlanks,
        BlockKind::CoalOre,
        BlockKind::IronOre,
        BlockKind::GoldOre,
        BlockKind::DiamondOre,
    ];
    let target = BlockStates::from(BlockKind::DiamondOre);

    for (name, kinds) in [("linear palette", &few[..]), ("hashmap palette", &many[..])] {
        let chunk = chunk_with_kinds(kinds);
        c.bench_function(&format!("find_blocks_in_chunk ({name})"), |b| {
            b.iter(|| {
                let mut n = 0;
                find_blocks_in_chunk(&target, ChunkPos::new(0, 0), &chunk, 0, |_| n += 1);
                black_box(n)
            })
        });
    }
}

criterion_group!(benches, bench_chunks, bench_bitstorage, bench_find_blocks);
criterion_main!(benches);
