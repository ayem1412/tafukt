//! Benchmarks for bencode decoding, encoding and raw value lookup.
//!
//! Run with `cargo bench -p tafukt --features bench`.

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use tafukt::bench::{decode, encode, find_raw};

fn metainfo(files: usize, pieces_len: usize) -> Vec<u8> {
    let announce = "http://tracker.example/announce";
    let mut out = format!("d8:announce{}:{announce}4:infod5:filesl", announce.len()).into_bytes();
    for i in 0..files {
        let name = format!("file{i:05}.bin");
        out.extend_from_slice(
            format!("d6:lengthi{}e4:pathl{}:{name}ee", 1_000_000 + i, name.len()).as_bytes(),
        );
    }
    out.extend_from_slice(b"e4:name4:test12:piece lengthi262144e6:pieces");
    out.extend_from_slice(format!("{pieces_len}:").as_bytes());
    out.extend((0..pieces_len).map(|i| u8::try_from(i % 251).unwrap_or(0)));
    out.extend_from_slice(b"ee");
    out
}

fn big_bytes(len: usize) -> Vec<u8> {
    let mut out = format!("{len}:").into_bytes();
    out.resize(out.len() + len, b'x');
    out
}

fn int_list(count: usize) -> Vec<u8> {
    let mut out = vec![b'l'];
    for i in 0..count {
        out.extend_from_slice(format!("i{}e", i * 7919).as_bytes());
    }
    out.push(b'e');
    out
}

fn big_dict(keys: usize) -> Vec<u8> {
    let mut out = vec![b'd'];
    for i in 0..keys {
        out.extend_from_slice(format!("6:k{i:05}i{i}e").as_bytes());
    }
    out.push(b'e');
    out
}

fn nested_lists(depth: usize) -> Vec<u8> {
    let mut out = vec![b'l'; depth];
    out.extend(std::iter::repeat_n(b'e', depth));
    out
}

fn dht_ping() -> Vec<u8> {
    b"d1:ad2:id20:abcdefghij0123456789e1:q4:ping1:t2:aa1:y1:qe".to_vec()
}

fn dict_with_deep_value(depth: usize) -> Vec<u8> {
    let mut out = b"d1:a".to_vec();
    out.extend(nested_lists(depth));
    out.extend_from_slice(b"1:bi1ee");
    out
}

fn inputs() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("metainfo_1k_files_1mb_pieces", metainfo(1_000, 1 << 20)),
        ("bytes_10mb", big_bytes(10 << 20)),
        ("int_list_100k", int_list(100_000)),
        ("dict_10k_keys", big_dict(10_000)),
        ("nested_lists_128", nested_lists(128)),
        ("dht_ping", dht_ping()),
    ]
}

fn bench_decode(c: &mut Criterion) {
    let mut group = c.benchmark_group("decode");
    for (name, data) in inputs() {
        assert!(decode(&data).is_some(), "{name} must be valid bencode");
        group.throughput(Throughput::Bytes(data.len() as u64));
        group.bench_with_input(BenchmarkId::from_parameter(name), &data, |b, data| {
            b.iter(|| black_box(decode(black_box(data))));
        });
    }
    group.finish();
}

fn bench_encode(c: &mut Criterion) {
    let mut group = c.benchmark_group("encode");
    for (name, data) in inputs() {
        let Some(value) = decode(&data) else {
            continue;
        };
        group.throughput(Throughput::Bytes(data.len() as u64));
        group.bench_with_input(BenchmarkId::from_parameter(name), &value, |b, value| {
            b.iter(|| black_box(encode(black_box(value))));
        });
    }
    group.finish();
}

fn find_raw_cases() -> Vec<(&'static str, Vec<u8>, &'static [u8], bool)> {
    let torrent = metainfo(1_000, 1 << 20);
    vec![
        ("metainfo_info", torrent.clone(), b"info", true),
        ("metainfo_first_key", torrent, b"announce", true),
        ("dict_10k_keys_missing", big_dict(10_000), b"zz", false),
        ("deep_value_127", dict_with_deep_value(127), b"b", true),
        ("dht_ping_last_key", dht_ping(), b"y", true),
    ]
}

fn bench_find_raw(c: &mut Criterion) {
    let mut group = c.benchmark_group("find_raw");
    for (name, data, key, present) in find_raw_cases() {
        assert!(decode(&data).is_some(), "{name} must be valid bencode");
        assert_eq!(
            find_raw(&data, key).is_some(),
            present,
            "{name} lookup result"
        );
        group.throughput(Throughput::Bytes(data.len() as u64));
        group.bench_with_input(BenchmarkId::from_parameter(name), &data, |b, data| {
            b.iter(|| black_box(find_raw(black_box(data), black_box(key))));
        });
    }
    group.finish();
}

criterion_group!(benches, bench_decode, bench_encode, bench_find_raw);
criterion_main!(benches);
