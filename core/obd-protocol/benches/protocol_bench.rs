use criterion::{black_box, criterion_group, criterion_main, Criterion};
use obd_protocol::{
    decode_dtcs, decode_mode01_stream, extract_iso_tp_payload, normalize_response_lines,
    parse_hex_bytes,
};

fn bench_protocol(c: &mut Criterion) {
    c.bench_function("normalize_can_response", |b| {
        b.iter(|| normalize_response_lines(black_box("SEARCHING...\r\n7E8 41 0C 1A F8\r\n>")));
    });

    c.bench_function("iso_tp_vin_reassembly", |b| {
        let lines = vec![
            "1014490201314847".to_string(),
            "21434D3832363333".to_string(),
            "2241303034333532".to_string(),
        ];
        b.iter(|| extract_iso_tp_payload(black_box(&lines)).unwrap());
    });

    c.bench_function("decode_6pid_mode01_batch", |b| {
        let payload = parse_hex_bytes("410C1AF80D50058206801007304235E8").unwrap();
        b.iter(|| decode_mode01_stream(black_box(&payload)).unwrap());
    });

    c.bench_function("decode_mode03_dtcs", |b| {
        let payload = [0x43, 0x03, 0x03, 0x01, 0x04, 0x20, 0xC1, 0x00, 0x00, 0x00];
        b.iter(|| decode_dtcs(0x03, black_box(&payload)));
    });
}

criterion_group!(benches, bench_protocol);
criterion_main!(benches);
