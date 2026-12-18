use azalea_registry::{builtin::BlockKind, holder::default::VANILLA_TAGS, tags::blocks::CLIMBABLE};
use criterion::{Criterion, criterion_group, criterion_main};

fn criterion_benchmark(c: &mut Criterion) {
    let _ = &*VANILLA_TAGS;

    c.bench_function("lookup_missing_climbable", |b| {
        b.iter(|| VANILLA_TAGS[CLIMBABLE].contains(&BlockKind::Azalea))
    });
}

criterion_group!(benches, criterion_benchmark);
criterion_main!(benches);
