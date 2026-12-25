use criterion::{black_box, criterion_group, criterion_main, Criterion};
use obd_engine::{downsample_lttb, Sample, TelemetryRingBuffer};

fn bench_engine(c: &mut Criterion) {
    c.bench_function("ring_buffer_push_1000", |b| {
        let mut rb = TelemetryRingBuffer::new(600);
        b.iter(|| {
            for i in 0..1_000u64 {
                rb.push(Sample {
                    timestamp_ms: i * 50,
                    value: (i as f64) * 0.5,
                });
            }
            black_box(rb.stats())
        });
    });

    let samples: Vec<Sample> = (0..2_000u64)
        .map(|i| Sample {
            timestamp_ms: i * 100,
            value: (i as f64 * 0.05).sin() * 50.0 + 100.0,
        })
        .collect();

    c.bench_function("downsample_lttb_2000_to_100", |b| {
        b.iter(|| downsample_lttb(black_box(&samples), 100));
    });
}

criterion_group!(benches, bench_engine);
criterion_main!(benches);
