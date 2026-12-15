//! Benchmarks for building announce URLs and parsing tracker responses.
//!
//! Run with `cargo bench -p tafukt --features bench --bench tracker`.

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use tafukt::{AnnounceRequest, AnnounceResponse, Event, InfoHash, PeerId};

const BASE: &str = "http://tracker.example:6969/announce";

fn request(info_hash: [u8; 20], random: [u8; 12]) -> AnnounceRequest {
    AnnounceRequest {
        info_hash: InfoHash::from_bytes(info_hash),
        peer_id: PeerId::new(random),
        port: 51413,
        uploaded: 123_456_789,
        downloaded: 987_654_321,
        left: 4_294_967_296,
        event: None,
        num_want: None,
    }
}

fn mixed_bytes<const N: usize>(seed: u8) -> [u8; N] {
    let mut bytes = [0; N];
    let mut value = seed;
    for byte in &mut bytes {
        value = value.wrapping_mul(37).wrapping_add(11);
        *byte = value;
    }
    bytes
}

fn bench_url(c: &mut Criterion) {
    let cases = [
        ("typical", request(mixed_bytes(1), mixed_bytes(2)), BASE),
        ("all_bytes_encoded", request([0xff; 20], [0xff; 12]), BASE),
        ("no_bytes_encoded", request([b'a'; 20], [b'a'; 12]), BASE),
        (
            "event_and_num_want",
            AnnounceRequest {
                event: Some(Event::Started),
                num_want: Some(200),
                ..request(mixed_bytes(1), mixed_bytes(2))
            },
            BASE,
        ),
        (
            "passkey_base",
            request(mixed_bytes(1), mixed_bytes(2)),
            "https://tracker.example/announce?passkey=0123456789abcdef0123456789abcdef",
        ),
    ];
    let mut group = c.benchmark_group("tracker_url");
    for (name, request, base) in cases {
        group.bench_with_input(BenchmarkId::from_parameter(name), &request, |b, request| {
            b.iter(|| black_box(black_box(request).to_url(black_box(base))));
        });
    }
    group.finish();
}

fn compact_peers(count: usize) -> Vec<u8> {
    (0..count)
        .flat_map(|i| {
            let [_, b, c, d] = u32::try_from(i).unwrap_or(0).to_be_bytes();
            [10, b, c, d, 0x1a, 0xe1]
        })
        .collect()
}

fn compact_peers6(count: usize) -> Vec<u8> {
    (0..count)
        .flat_map(|i| {
            let [_, _, hi, lo] = u32::try_from(i).unwrap_or(0).to_be_bytes();
            [
                0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, hi, lo, 0x1a, 0xe1,
            ]
        })
        .collect()
}

fn response_both(peers: &[u8], peers6: &[u8]) -> Vec<u8> {
    let mut out = response(peers, "");
    out.pop();
    out.extend_from_slice(format!("6:peers6{}:", peers6.len()).as_bytes());
    out.extend_from_slice(peers6);
    out.push(b'e');
    out
}

fn response(peers: &[u8], extra: &str) -> Vec<u8> {
    let mut out =
        format!("d8:completei120e10:incompletei34e8:intervali1800e{extra}5:peers").into_bytes();
    out.extend_from_slice(format!("{}:", peers.len()).as_bytes());
    out.extend_from_slice(peers);
    out.push(b'e');
    out
}

fn bench_parse(c: &mut Criterion) {
    let full_extra = "12:min intervali900e";
    let cases = [
        ("0_peers", response(&[], "")),
        ("50_peers", response(&compact_peers(50), "")),
        ("200_peers", response(&compact_peers(200), "")),
        ("1k_peers", response(&compact_peers(1_000), "")),
        ("10k_peers", response(&compact_peers(10_000), "")),
        ("200_peers6", response_both(&[], &compact_peers6(200))),
        ("10k_peers6", response_both(&[], &compact_peers6(10_000))),
        (
            "50_peers_50_peers6",
            response_both(&compact_peers(50), &compact_peers6(50)),
        ),
        ("50_peers_all_fields", {
            let mut data = response(&compact_peers(50), full_extra);
            data.pop();
            data.extend_from_slice(b"10:tracker id8:abcdefgh15:warning message10:slow down!e");
            data
        }),
    ];
    let mut group = c.benchmark_group("tracker_response_parse");
    for (name, data) in cases {
        let parsed = AnnounceResponse::from_bytes(&data);
        assert!(parsed.is_ok(), "{name} must parse: {parsed:?}");
        group.throughput(Throughput::Bytes(data.len() as u64));
        group.bench_with_input(BenchmarkId::from_parameter(name), &data, |b, data| {
            b.iter(|| black_box(AnnounceResponse::from_bytes(black_box(data))));
        });
    }
    group.finish();
}

fn bench_reject(c: &mut Criterion) {
    let mut odd_peers = compact_peers(10_000);
    odd_peers.push(0);
    let cases = [
        (
            "failure_reason",
            b"d14:failure reason20:unregistered torrente".to_vec(),
        ),
        ("odd_peers_10k", response(&odd_peers, "")),
        ("odd_peers6_10k", {
            let mut odd_peers6 = compact_peers6(10_000);
            odd_peers6.push(0);
            response_both(&[], &odd_peers6)
        }),
        (
            "non_compact_peers",
            b"d8:intervali1800e5:peersld2:ip7:1.2.3.44:porti6881eeee".to_vec(),
        ),
        (
            "html_error_page",
            b"<html><body>502 Bad Gateway</body></html>".to_vec(),
        ),
    ];
    let mut group = c.benchmark_group("tracker_response_reject");
    for (name, data) in cases {
        assert!(
            AnnounceResponse::from_bytes(&data).is_err(),
            "{name} must be rejected"
        );
        group.throughput(Throughput::Bytes(data.len() as u64));
        group.bench_with_input(BenchmarkId::from_parameter(name), &data, |b, data| {
            b.iter(|| black_box(AnnounceResponse::from_bytes(black_box(data))));
        });
    }
    group.finish();
}

fn bench_peer_id(c: &mut Criterion) {
    let mut group = c.benchmark_group("peer_id");
    group.bench_function("new", |b| {
        b.iter(|| black_box(PeerId::new(black_box(*b"0123456789ab"))));
    });
    group.bench_function("generate", |b| {
        b.iter(|| black_box(PeerId::generate()));
    });
    group.finish();
}

criterion_group!(benches, bench_url, bench_parse, bench_reject, bench_peer_id);
criterion_main!(benches);
