use criterion::{black_box, criterion_group, criterion_main, Criterion};
use obd_search::SmartFinder;

fn bench_search(c: &mut Criterion) {
    let finder = SmartFinder::new();

    c.bench_function("smart_finder_exact_dtc", |b| {
        b.iter(|| finder.search(black_box("P0301"), 10));
    });

    c.bench_function("smart_finder_symptom", |b| {
        b.iter(|| finder.search(black_box("overheating"), 10));
    });

    c.bench_function("smart_finder_typo_fuzzy", |b| {
        b.iter(|| finder.search(black_box("coolnt"), 10));
    });
}

criterion_group!(benches, bench_search);
criterion_main!(benches);
