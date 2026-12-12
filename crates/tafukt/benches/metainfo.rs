//! Benchmarks for torrent parsing and the info-hash.
//!
//! Run with `cargo bench -p tafukt --features bench --bench metainfo`.

use std::fmt::Write as _;
use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use tafukt::bench::info_hash;
use tafukt::{InfoHash, Metainfo};

const ANNOUNCE: &str = "http://tracker.example/announce";

fn push_str(out: &mut Vec<u8>, value: &str) {
    out.extend_from_slice(format!("{}:{value}", value.len()).as_bytes());
}

fn push_pieces(out: &mut Vec<u8>, total: u64, piece_length: u64) {
    let count = usize::try_from(total.div_ceil(piece_length)).unwrap_or(0);
    let len = count * 20;
    out.extend_from_slice(format!("6:pieces{len}:").as_bytes());
    out.extend((0..len).map(|i| u8::try_from(i % 251).unwrap_or(0)));
}

fn single_file(length: u64, piece_length: u64) -> Vec<u8> {
    let mut out = b"d8:announce".to_vec();
    push_str(&mut out, ANNOUNCE);
    out.extend_from_slice(format!("4:infod6:lengthi{length}e4:name").as_bytes());
    push_str(&mut out, "debian-13.0.0-amd64-netinst.iso");
    out.extend_from_slice(format!("12:piece lengthi{piece_length}e").as_bytes());
    push_pieces(&mut out, length, piece_length);
    out.extend_from_slice(b"ee");
    out
}

fn multi_file(files: u64, file_length: u64, piece_length: u64, extra_pieces: bool) -> Vec<u8> {
    let mut out = b"d8:announce".to_vec();
    push_str(&mut out, ANNOUNCE);
    out.extend_from_slice(b"4:infod5:filesl");
    for i in 0..files {
        out.extend_from_slice(format!("d6:lengthi{file_length}e4:pathl").as_bytes());
        push_str(&mut out, &format!("disc {}", i / 100));
        push_str(&mut out, &format!("track {i:05}.flac"));
        out.extend_from_slice(b"ee");
    }
    out.extend_from_slice(b"e4:name");
    push_str(&mut out, "album");
    out.extend_from_slice(format!("12:piece lengthi{piece_length}e").as_bytes());
    let total = files * file_length + if extra_pieces { piece_length } else { 0 };
    push_pieces(&mut out, total, piece_length);
    out.extend_from_slice(b"ee");
    out
}

fn torrents() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("single_file_700mb", single_file(700 << 20, 256 << 10)),
        ("single_file_50gb", single_file(50 << 30, 4 << 20)),
        ("multi_100_files", multi_file(100, 30 << 20, 1 << 20, false)),
        (
            "multi_10k_files",
            multi_file(10_000, 5 << 20, 4 << 20, false),
        ),
    ]
}

fn bench_parse(c: &mut Criterion) {
    let mut group = c.benchmark_group("metainfo_parse");
    for (name, data) in torrents() {
        let parsed = Metainfo::from_bytes(&data);
        assert!(parsed.is_ok(), "{name} must parse: {parsed:?}");
        group.throughput(Throughput::Bytes(data.len() as u64));
        group.bench_with_input(BenchmarkId::from_parameter(name), &data, |b, data| {
            b.iter(|| black_box(Metainfo::from_bytes(black_box(data))));
        });
    }
    group.finish();
}

fn bench_reject(c: &mut Criterion) {
    let cases = [
        (
            "bad_piece_count_10k_files",
            multi_file(10_000, 5 << 20, 4 << 20, true),
        ),
        ("not_bencode", b"this is not a torrent".to_vec()),
    ];
    let mut group = c.benchmark_group("metainfo_reject");
    for (name, data) in cases {
        assert!(
            Metainfo::from_bytes(&data).is_err(),
            "{name} must be rejected"
        );
        group.throughput(Throughput::Bytes(data.len() as u64));
        group.bench_with_input(BenchmarkId::from_parameter(name), &data, |b, data| {
            b.iter(|| black_box(Metainfo::from_bytes(black_box(data))));
        });
    }
    group.finish();
}

fn bench_info_hash(c: &mut Criterion) {
    let mut group = c.benchmark_group("info_hash_sha1");
    for (name, len) in [("1kb", 1 << 10), ("64kb", 64 << 10), ("1mb", 1 << 20)] {
        let raw = vec![b'x'; len];
        group.throughput(Throughput::Bytes(len as u64));
        group.bench_with_input(BenchmarkId::from_parameter(name), &raw, |b, raw| {
            b.iter(|| black_box(info_hash(black_box(raw))));
        });
    }
    group.finish();
}

fn bench_hex(c: &mut Criterion) {
    let hex = "0123456789abcdef0123456789ABCDEF01234567";
    let hash = InfoHash::from_hex(hex).unwrap_or(InfoHash::from_bytes([0; 20]));
    let mut group = c.benchmark_group("info_hash_hex");
    group.bench_function("from_hex", |b| {
        b.iter(|| black_box(InfoHash::from_hex(black_box(hex))));
    });
    group.bench_function("from_hex_invalid_last_digit", |b| {
        let bad = "0123456789abcdef0123456789abcdef0123456z";
        b.iter(|| black_box(InfoHash::from_hex(black_box(bad))));
    });
    group.bench_function("display_to_string", |b| {
        b.iter(|| black_box(black_box(hash).to_string()));
    });
    group.bench_function("display_into_buffer", |b| {
        let mut buffer = String::with_capacity(40);
        b.iter(|| {
            buffer.clear();
            let _ = write!(buffer, "{}", black_box(hash));
            black_box(buffer.len())
        });
    });
    group.finish();
}

criterion_group!(
    benches,
    bench_parse,
    bench_reject,
    bench_info_hash,
    bench_hex
);
criterion_main!(benches);
