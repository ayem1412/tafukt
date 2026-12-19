//! Benchmarks for the peer wire protocol: the handshake, message encoding and decoding, and
//! putting a piece together from its blocks.
//!
//! No network is used: everything runs on bytes in memory.
//!
//! Run with `cargo bench -p tafukt --features bench --bench peer`.

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use sha1::{Digest, Sha1};
use tafukt::{BlockRequest, Handshake, InfoHash, Message, PeerId, PieceDownload};

/// Size of a block in bytes.
const BLOCK: u32 = 16 * 1024;

/// Returns a handshake with realistic values.
fn handshake() -> Handshake {
    Handshake::new(
        InfoHash::from_bytes([0x5a; 20]),
        PeerId::new(*b"0123456789ab"),
    )
}

/// Returns the messages to measure, each with a name: the small ones that make up most
/// traffic, a bitfield for a torrent of 8 000 pieces, and a full 16 KiB block.
fn messages() -> Vec<(&'static str, Message)> {
    let block = BlockRequest {
        index: 7,
        begin: 0x4000,
        length: BLOCK,
    };
    vec![
        ("keep_alive", Message::KeepAlive),
        ("have", Message::Have(1234)),
        ("request", Message::Request(block)),
        ("bitfield_1k", Message::Bitfield(vec![0xff; 1000])),
        (
            "piece_16k",
            Message::Piece {
                index: 7,
                begin: 0x4000,
                data: vec![0xab; BLOCK as usize],
            },
        ),
    ]
}

/// Encodes `message` into a new buffer.
fn encoded(message: &Message) -> Vec<u8> {
    let mut out = Vec::new();
    message.encode(&mut out).unwrap_or_default();
    out
}

/// Measures encoding and decoding the 68-byte handshake.
fn handshake_codec(c: &mut Criterion) {
    let mut group = c.benchmark_group("handshake");
    group.throughput(Throughput::Bytes(Handshake::LEN as u64));
    let value = handshake();
    let bytes = value.encode();
    group.bench_function("encode", |b| b.iter(|| black_box(&value).encode()));
    group.bench_function("decode", |b| {
        b.iter(|| Handshake::decode(black_box(&bytes)));
    });
    group.finish();
}

/// Measures encoding each kind of message into a buffer that is reused, as `send` does.
fn message_encode(c: &mut Criterion) {
    let mut group = c.benchmark_group("message_encode");
    for (name, message) in messages() {
        group.throughput(Throughput::Bytes(encoded(&message).len() as u64));
        let mut out = Vec::with_capacity(32 * 1024);
        group.bench_with_input(BenchmarkId::from_parameter(name), &message, |b, message| {
            b.iter(|| {
                out.clear();
                black_box(message).encode(&mut out)
            });
        });
    }
    group.finish();
}

/// Measures decoding each kind of message from a buffer that holds exactly that message.
fn message_decode(c: &mut Criterion) {
    let mut group = c.benchmark_group("message_decode");
    for (name, message) in messages() {
        let bytes = encoded(&message);
        group.throughput(Throughput::Bytes(bytes.len() as u64));
        group.bench_with_input(BenchmarkId::from_parameter(name), &bytes, |b, bytes| {
            b.iter(|| Message::decode(black_box(bytes)));
        });
    }
    group.finish();
}

/// Measures reading many messages that arrived together, the way `recv` does: decode the
/// first message, then remove its bytes from the front of the buffer with `drain`.
///
/// Draining moves every byte left in the buffer, so this shows whether a burst of small
/// messages, such as the `have`s a peer sends after finishing pieces, gets slow.
fn burst_with_drain(c: &mut Criterion) {
    let mut group = c.benchmark_group("burst_with_drain");
    for count in [10, 100, 1_000] {
        let burst: Vec<u8> = (0..count)
            .flat_map(|i| encoded(&Message::Have(i)))
            .collect();
        group.throughput(Throughput::Elements(u64::from(count)));
        group.bench_with_input(BenchmarkId::from_parameter(count), &burst, |b, burst| {
            b.iter(|| {
                let mut buf = burst.clone();
                while let Ok(Some((message, used))) = Message::decode(&buf) {
                    black_box(message);
                    buf.drain(..used);
                }
            });
        });
    }
    group.finish();
}

/// Measures putting pieces of common sizes together from their blocks and checking their
/// hash, split into the bookkeeping and the SHA-1 check so the two costs can be compared.
fn piece(c: &mut Criterion) {
    for (name, length) in [
        ("256k", 256 * 1024),
        ("1m", 1024 * 1024),
        ("4m", 4 * 1024 * 1024),
    ] {
        let data: Vec<u8> = (0..=255u8).cycle().take(length).collect();
        let hash: [u8; 20] = Sha1::digest(&data).into();
        let length = u32::try_from(length).unwrap_or(u32::MAX);

        let mut group = c.benchmark_group(format!("piece_{name}"));
        group.throughput(Throughput::Bytes(u64::from(length)));
        group.bench_function("requests", |b| {
            b.iter(|| {
                let mut piece = PieceDownload::new(5, length, hash);
                while let Some(request) = piece.next_request() {
                    black_box(request);
                }
            });
        });
        group.bench_function("add_blocks", |b| {
            b.iter(|| {
                let mut piece = PieceDownload::new(5, length, hash);
                for (number, block) in data.chunks(BLOCK as usize).enumerate() {
                    let begin = u32::try_from(number).unwrap_or(0) * BLOCK;
                    black_box(piece.add_block(begin, block).ok());
                }
                piece
            });
        });
        group.bench_function("add_blocks_and_finish", |b| {
            b.iter(|| {
                let mut piece = PieceDownload::new(5, length, hash);
                for (number, block) in data.chunks(BLOCK as usize).enumerate() {
                    let begin = u32::try_from(number).unwrap_or(0) * BLOCK;
                    black_box(piece.add_block(begin, block).ok());
                }
                piece.finish()
            });
        });
        group.finish();
    }
}

criterion_group!(
    benches,
    handshake_codec,
    message_encode,
    message_decode,
    burst_with_drain,
    piece
);
criterion_main!(benches);
