# ⵜⴰⴼⵓⴽⵜ

[![CI](https://github.com/ayem1412/tafukt/actions/workflows/ci.yml/badge.svg?branch=master)](https://github.com/ayem1412/tafukt/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/tafukt.svg)](https://crates.io/crates/tafukt)
[![docs.rs](https://docs.rs/tafukt/badge.svg)](https://docs.rs/tafukt)
[![License](https://img.shields.io/crates/l/tafukt.svg)](LICENSE)

A headless BitTorrent engine in Rust with a gRPC API

## Status

tafukt is early and built from scratch, one piece of the protocol at a time. Today it can read
`.torrent` files, compute their info-hash, ask HTTP and UDP trackers for peers, trying a
torrent's trackers tier by tier, and download a piece from a peer and check its hash. Storage,
many peers at once and the daemon come next; see the [roadmap](ROADMAP.md).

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
use tafukt::{AnnounceRequest, Event, Metainfo, PeerId, Tiers, announce};

let torrent = Metainfo::from_bytes(&std::fs::read("debian.torrent")?)?;
let mut trackers = Tiers::from_metainfo(&torrent);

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
let response = announce(&client, &mut trackers, &request).await?;
println!("{} peers, next announce in {} s", response.peers().len(), response.interval());
```

`announce` follows the torrent's `announce-list`: it tries the tiers in order and the trackers
of each tier in a random order, and stops at the first one that answers. That tracker moves to
the front of its tier, so keep `trackers` around and it is asked first next time. HTTP(S) and
UDP trackers are both handled. If every tracker fails, the error lists each one and why.

To talk to one tracker directly, use `announce_http` or `announce_udp`:

```rust
use tafukt::{announce_http, announce_udp};

let response = announce_http(&client, "https://tracker.example.org/announce", &request).await?;
let response = announce_udp("udp://tracker.example.org:6969/announce", &request).await?;
```

A UDP tracker that doesn't answer is asked again after 5, 10 and 20 seconds before the call
gives up.

Tracker responses are untrusted too: they are size-capped, and malformed ones become errors
instead of panics.

### Downloading a piece from a peer

```rust
use tafukt::{Handshake, PeerConnection};

let handshake = Handshake::new(torrent.info_hash(), request.peer_id);
let peer = response.peers()[0];

let mut connection = PeerConnection::connect(peer, handshake).await?;
let piece = connection.download_piece(torrent.info(), 0).await?;
println!("piece 0: {} bytes, hash checked", piece.len());
```

`connect` opens a TCP connection and swaps handshakes, and refuses a peer that answers for a
different torrent. `download_piece` tells the peer we are interested, waits to be unchoked,
keeps five 16 KiB block requests in flight and checks the finished piece against its SHA-1
hash. For finer control, `send` and `recv` exchange single `Message`s.

Everything a peer sends is untrusted: messages over 128 KiB are refused before they are read,
and malformed ones become errors instead of panics.
