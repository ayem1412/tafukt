//! Benchmarks for building UDP tracker requests and reading their replies.
//!
//! Only the byte handling is measured; the network is left out because it is a million times
//! slower than any of this.
//!
//! Run with `cargo bench -p tafukt --features bench --bench udp_tracker`.

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use tafukt::bench::{
    udp_announce_request, udp_connect_request, udp_parse_announce_reply, udp_parse_connect_reply,
};
use tafukt::{AnnounceRequest, Event, InfoHash, PeerId};

/// Transaction id used by every packet.
const TRANSACTION_ID: u32 = 0xDEAD_BEEF;

/// Connection id used by every packet.
const CONNECTION_ID: u64 = 0x0102_0304_0506_0708;

/// Returns an announce request with realistic values.
fn request() -> AnnounceRequest {
    AnnounceRequest {
        info_hash: InfoHash::from_bytes([0x5a; 20]),
        peer_id: PeerId::new(*b"0123456789ab"),
        port: 51413,
        uploaded: 123_456_789,
        downloaded: 987_654_321,
        left: 4_294_967_296,
        event: Some(Event::Started),
        num_want: Some(200),
    }
}

/// Returns a reply with `action`, the shared transaction id and `body`.
fn reply(action: u32, transaction_id: u32, body: &[u8]) -> Vec<u8> {
    let mut packet = action.to_be_bytes().to_vec();
    packet.extend_from_slice(&transaction_id.to_be_bytes());
    packet.extend_from_slice(body);
    packet
}

/// Returns an announce reply listing `count` peers of `peer_len` bytes each.
fn announce_reply(count: usize, peer_len: usize) -> Vec<u8> {
    let mut body = Vec::with_capacity(12 + count * peer_len);
    for number in [1800_u32, 34, 120] {
        body.extend_from_slice(&number.to_be_bytes());
    }
    for i in 0..count {
        let [_, b, c, d] = u32::try_from(i).unwrap_or(0).to_be_bytes();
        body.resize(body.len() + peer_len - 6, 0x20);
        body.extend_from_slice(&[10, b, c, d, 0x1a, 0xe1]);
    }
    reply(1, TRANSACTION_ID, &body)
}

/// Measures building both kinds of request.
fn bench_build(c: &mut Criterion) {
    let request = request();
    let mut group = c.benchmark_group("udp_request");
    group.bench_function("connect", |b| {
        b.iter(|| black_box(udp_connect_request(black_box(TRANSACTION_ID))));
    });
    group.bench_function("announce", |b| {
        b.iter(|| {
            black_box(udp_announce_request(
                black_box(&request),
                black_box(CONNECTION_ID),
                black_box(TRANSACTION_ID),
                black_box(0x1122_3344),
            ))
        });
    });
    group.finish();
}

/// Measures reading connect and announce replies that are accepted.
fn bench_parse(c: &mut Criterion) {
    let connect = reply(0, TRANSACTION_ID, &CONNECTION_ID.to_be_bytes());
    let mut group = c.benchmark_group("udp_reply_parse");
    group.bench_function("connect", |b| {
        b.iter(|| black_box(udp_parse_connect_reply(black_box(&connect), TRANSACTION_ID)));
    });

    let cases = [
        ("0_peers", announce_reply(0, 6), false),
        ("50_peers", announce_reply(50, 6), false),
        ("200_peers", announce_reply(200, 6), false),
        ("max_datagram_peers", announce_reply(10_000, 6), false),
        ("200_peers6", announce_reply(200, 18), true),
        ("max_datagram_peers6", announce_reply(3_600, 18), true),
    ];
    for (name, data, ipv6) in cases {
        let parsed = udp_parse_announce_reply(&data, TRANSACTION_ID, ipv6);
        assert!(
            matches!(parsed, Ok(Some(_))),
            "{name} must parse: {parsed:?}"
        );
        group.throughput(Throughput::Bytes(data.len() as u64));
        group.bench_with_input(BenchmarkId::new("announce", name), &data, |b, data| {
            b.iter(|| {
                black_box(udp_parse_announce_reply(
                    black_box(data),
                    TRANSACTION_ID,
                    ipv6,
                ))
            });
        });
    }
    group.finish();
}

/// Measures replies that are ignored or rejected, the cost of stray or hostile packets.
fn bench_reject(c: &mut Criterion) {
    let big = announce_reply(10_000, 6);
    let mut bad_peers = announce_reply(200, 6);
    bad_peers.push(0);
    let cases = [
        ("other_transaction", reply(1, !TRANSACTION_ID, &[0; 12])),
        ("other_transaction_big", {
            let mut packet = big.clone();
            if let Some(byte) = packet.get_mut(7) {
                *byte ^= 0xff;
            }
            packet
        }),
        (
            "error_message",
            reply(3, TRANSACTION_ID, b"unregistered torrent"),
        ),
        ("wrong_action", reply(0, TRANSACTION_ID, &[0; 12])),
        ("truncated", reply(1, TRANSACTION_ID, &[0; 5])),
        ("bad_peer_length", bad_peers),
    ];
    let mut group = c.benchmark_group("udp_reply_reject");
    for (name, data) in cases {
        let parsed = udp_parse_announce_reply(&data, TRANSACTION_ID, false);
        assert!(!matches!(parsed, Ok(Some(_))), "{name} must not parse");
        group.throughput(Throughput::Bytes(data.len() as u64));
        group.bench_with_input(BenchmarkId::from_parameter(name), &data, |b, data| {
            b.iter(|| {
                black_box(udp_parse_announce_reply(
                    black_box(data),
                    TRANSACTION_ID,
                    false,
                ))
            });
        });
    }
    group.finish();
}

criterion_group!(benches, bench_build, bench_parse, bench_reject);
criterion_main!(benches);
