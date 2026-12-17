//! Benchmarks for building announce-list tiers and walking them.
//!
//! No real tracker is contacted: the announce benchmark uses `ftp://` URLs, which fail before
//! any network call, so it measures only the cost of going through the list.
//!
//! Run with `cargo bench -p tafukt --features bench --bench tiers`.

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use tafukt::bench::tiers_promote;
use tafukt::{AnnounceRequest, InfoHash, PeerId, Tiers, announce};

/// Tier layouts to measure: a name, the number of tiers and the trackers per tier.
const LAYOUTS: [(&str, usize, usize); 3] = [("1x1", 1, 1), ("5x3", 5, 3), ("20x20", 20, 20)];

/// Returns an announce-list of `tiers` tiers with `per_tier` URLs each, using `scheme`.
fn announce_list(scheme: &str, tiers: usize, per_tier: usize) -> Vec<Vec<String>> {
    (0..tiers)
        .map(|tier| {
            (0..per_tier)
                .map(|index| format!("{scheme}://tracker{tier}-{index}.example:6969/announce"))
                .collect()
        })
        .collect()
}

/// Returns an announce request with realistic values.
fn request() -> AnnounceRequest {
    AnnounceRequest {
        info_hash: InfoHash::from_bytes([0x5a; 20]),
        peer_id: PeerId::new(*b"0123456789ab"),
        port: 51413,
        uploaded: 0,
        downloaded: 0,
        left: 4_294_967_296,
        event: None,
        num_want: None,
    }
}

/// Measures building tiers from an announce-list, including the shuffle.
fn new(c: &mut Criterion) {
    let mut group = c.benchmark_group("tiers_new");
    for (name, tiers, per_tier) in LAYOUTS {
        let list = announce_list("udp", tiers, per_tier);
        group.throughput(Throughput::Elements((tiers * per_tier) as u64));
        group.bench_with_input(BenchmarkId::from_parameter(name), &list, |b, list| {
            b.iter(|| Tiers::new(None, black_box(list)));
        });
    }
    group.finish();
}

/// Measures moving the last tracker of the only tier to the front, the slowest case.
fn promote(c: &mut Criterion) {
    let mut group = c.benchmark_group("tiers_promote");
    for per_tier in [3, 20, 200] {
        let mut tiers = Tiers::new(None, &announce_list("udp", 1, per_tier));
        group.bench_function(BenchmarkId::from_parameter(per_tier), |b| {
            b.iter(|| tiers_promote(black_box(&mut tiers), 0, per_tier - 1));
        });
    }
    group.finish();
}

/// Measures walking every tier when every tracker fails at once, without any network.
fn announce_all_fail(c: &mut Criterion) {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread().build() else {
        return;
    };
    let client = reqwest::Client::new();
    let request = request();
    let mut group = c.benchmark_group("announce_all_fail");
    for (name, tiers, per_tier) in LAYOUTS {
        let mut list = Tiers::new(None, &announce_list("ftp", tiers, per_tier));
        group.throughput(Throughput::Elements((tiers * per_tier) as u64));
        group.bench_function(BenchmarkId::from_parameter(name), |b| {
            b.iter(|| {
                let result = runtime.block_on(announce(&client, &mut list, &request));
                black_box(result.is_err())
            });
        });
    }
    group.finish();
}

criterion_group!(benches, new, promote, announce_all_fail);
criterion_main!(benches);
