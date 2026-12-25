use criterion::{black_box, criterion_group, criterion_main, Criterion};
use obd_engine::{downsample_lttb, AdaptiveScheduler, PollPriority, Sample, TelemetryRingBuffer};

fn simulate_transport_schedule(rtt_ms: u64, duration_ms: u64) -> usize {
    let mut sched = AdaptiveScheduler::new();
    for &(pid, prio) in &[
        (0x0C, PollPriority::Fast),
        (0x0D, PollPriority::Fast),
        (0x10, PollPriority::Medium),
        (0x06, PollPriority::Medium),
        (0x05, PollPriority::Slow),
        (0x42, PollPriority::Slow),
    ] {
        sched.subscribe(pid, prio);
    }
    let mut t = 0u64;
    let mut total_pids = 0usize;
    while t < duration_ms {
        let cap = sched.recommended_batch_size(6);
        let batch = sched.next_due_batch(t, cap);
        if !batch.is_empty() {
            total_pids += batch.len();
            sched.mark_polled(&batch, t);
            sched.record_poll_latency(rtt_ms);
            t += rtt_ms;
        } else {
            t += 10;
        }
    }
    total_pids
}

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

    c.bench_function("scheduler_throughput_usb_stn_5ms_10s", |b| {
        b.iter(|| simulate_transport_schedule(black_box(5), black_box(10_000)));
    });
    c.bench_function("scheduler_throughput_bt_classic_35ms_10s", |b| {
        b.iter(|| simulate_transport_schedule(black_box(35), black_box(10_000)));
    });
    c.bench_function("scheduler_throughput_ble_95ms_10s", |b| {
        b.iter(|| simulate_transport_schedule(black_box(95), black_box(10_000)));
    });
}

criterion_group!(benches, bench_engine);
criterion_main!(benches);
