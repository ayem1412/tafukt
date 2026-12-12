# tafukt

[![CI](https://github.com/ayem1412/tafukt/actions/workflows/ci.yml/badge.svg?branch=master)](https://github.com/ayem1412/tafukt/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/tafukt.svg)](https://crates.io/crates/tafukt)
[![docs.rs](https://docs.rs/tafukt/badge.svg)](https://docs.rs/tafukt)
[![License](https://img.shields.io/crates/l/tafukt.svg)](LICENSE)

A headless BitTorrent engine in Rust with a gRPC API

## Status

tafukt is early and built from scratch, one piece of the protocol at a time. Today it can read
`.torrent` files and compute their info-hash. Trackers, peers and the daemon come next; see the
[roadmap](ROADMAP.md).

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
