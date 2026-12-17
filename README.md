# ⵜⴰⴼⵓⴽⵜ

[![CI](https://github.com/ayem1412/tafukt/actions/workflows/ci.yml/badge.svg?branch=master)](https://github.com/ayem1412/tafukt/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/tafukt.svg)](https://crates.io/crates/tafukt)
[![docs.rs](https://docs.rs/tafukt/badge.svg)](https://docs.rs/tafukt)
[![License](https://img.shields.io/crates/l/tafukt.svg)](LICENSE)

A headless BitTorrent engine in Rust with a gRPC API

## Status

tafukt is early and built from scratch, one piece of the protocol at a time. Today it can read
`.torrent` files, compute their info-hash and ask HTTP and UDP trackers for peers. Multiple
trackers, talking to peers and the daemon come next; see the [roadmap](ROADMAP.md).

## Usage

```rust
use tafukt::Metainfo;

let data = std::fs::read("debian.torrent")?;
let torrent = Metainfo::from_bytes(&data)?;

let info = torrent.info();
println!("{} ({} bytes in {} pieces)", info.name(), info.total_length(), info.pieces().len());
println!("info-hash: {}", torrent.info_hash());

for file in info.files() {
    println!("{} ({} bytes)", file.path().join("/"), file.length());
}
```

Every field read from a torrent is checked before you see it: piece hashes line up with the
file sizes, and file paths can't point outside the download folder.

### Asking a tracker for peers

```rust
use tafukt::{AnnounceRequest, Event, Metainfo, PeerId, announce};

let torrent = Metainfo::from_bytes(&std::fs::read("debian.torrent")?)?;
let tracker = torrent.announce().ok_or("no tracker")?;

let request = AnnounceRequest {
    info_hash: torrent.info_hash(),
    peer_id: PeerId::generate(),
    port: 6881,
    uploaded: 0,
    downloaded: 0,
    left: torrent.info().total_length(),
    event: Some(Event::Started),
    num_want: None,
};

let client = reqwest::Client::new();
let response = announce(&client, tracker, &request).await?;
println!("{} peers, next announce in {} s", response.peers().len(), response.interval());
```

UDP trackers (`udp://` URLs) take the same request and need no HTTP client:

```rust
use tafukt::announce_udp;

let response = announce_udp("udp://tracker.example.org:6969/announce", &request).await?;
```

A UDP tracker that doesn't answer is asked again after 5, 10 and 20 seconds before the call
gives up.

Tracker responses are untrusted too: they are size-capped, and malformed ones become errors
instead of panics.
