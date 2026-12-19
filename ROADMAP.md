# ⵜⴰⴼⵓⴽⵜ roadmap

tafukt is a headless BitTorrent engine written from scratch in Rust and controlled over gRPC.
This file tracks where the project is and what comes next. Plans change as we learn, so treat
the order of later phases as a guide, not a promise.

## Where we are

Phases 0 to 4 are done. tafukt is on crates.io: it decodes and encodes bencode, parses
`.torrent` files, computes their info-hash, announces to HTTP and UDP trackers, reads their
IPv4 and IPv6 peer lists, and tries a torrent's trackers tier by tier. It can also connect to a
peer, exchange handshakes and messages, and download one piece and check its hash.
Next up is storage and downloading from many peers at once.

Each item below names the BitTorrent Enhancement Proposals (BEPs) it implements. The
[BEP support](#bep-support) table at the end lists them all in one place.

## Phases

### 0. Foundations (done)

- [x] Cargo workspace, strict lints, CI, release automation
- [x] Contributing, security and project docs

### 1. Bencode (done)

- [x] Decoder: integers, byte strings, lists, dictionaries, strict key order, nesting limit
- [x] Encoder with sorted keys
- [x] Benchmarks for decoding, encoding and `find_raw`
- [x] `find_raw`: return the exact bytes of a dictionary value, used for the info-hash

### 2. Metainfo and the info-hash (done)

- [x] Parse `.torrent` files: single-file and multi-file layouts ([BEP 3](https://www.bittorrent.org/beps/bep_0003.html))
- [x] Validate untrusted input: piece length, `pieces` a multiple of 20 bytes, safe file paths
- [x] Compute the SHA-1 info-hash from the raw `info` bytes ([BEP 3](https://www.bittorrent.org/beps/bep_0003.html))
- [x] First release on crates.io (`0.1.0`)

### 3. Trackers (done)

- [x] HTTP announce with compact peer lists, IPv4 and IPv6 ([BEP 3](https://www.bittorrent.org/beps/bep_0003.html), [BEP 23](https://www.bittorrent.org/beps/bep_0023.html), [BEP 7](https://www.bittorrent.org/beps/bep_0007.html))
- [x] UDP trackers ([BEP 15](https://www.bittorrent.org/beps/bep_0015.html))
- [x] Multiple trackers and tiers ([BEP 12](https://www.bittorrent.org/beps/bep_0012.html))

### 4. Peer wire protocol (done)

- [x] Handshake ([BEP 3](https://www.bittorrent.org/beps/bep_0003.html))
- [x] Core messages: bitfield, have, request, piece, cancel ([BEP 3](https://www.bittorrent.org/beps/bep_0003.html))
- [x] Download one piece from one peer and verify its hash, with pipelined requests

### 5. Storage and piece management

- [ ] Write pieces to disk, including multi-file torrents
- [ ] Resume a partial download by re-checking pieces
- [ ] Piece picker: rarest first, endgame mode ([BEP 3](https://www.bittorrent.org/beps/bep_0003.html))
- [ ] Download from many peers at once

### 6. Uploading and fairness

- [ ] Serve pieces to peers
- [ ] Choking: tit-for-tat and optimistic unchoke ([BEP 3](https://www.bittorrent.org/beps/bep_0003.html))
- [ ] Rate limits and connection limits

### 7. DHT and magnet links

- [ ] DHT node and routing table ([BEP 5](https://www.bittorrent.org/beps/bep_0005.html))
- [ ] Peer lookup through the DHT
- [ ] Extension protocol and metadata exchange, so magnet links work ([BEP 10](https://www.bittorrent.org/beps/bep_0010.html), [BEP 9](https://www.bittorrent.org/beps/bep_0009.html))
- [ ] Peer exchange ([BEP 11](https://www.bittorrent.org/beps/bep_0011.html))

### 8. The daemon and gRPC API

- [ ] Engine that owns torrents, peers and storage
- [ ] `tafat` daemon serving the API defined in `proto/tafukt/v1/`
- [ ] Core calls: `AddTorrent`, `Pause`, `SetFilePriority`, and a `WatchProgress` stream
- [ ] Resume, remove and list calls as the engine needs them

### 9. Clients

- [ ] `afus` command-line client
- [ ] Web UI through gRPC-Web
- [ ] Terminal UI

## Maybe later

- Zero-copy bencode values, once real DHT traffic shows where the time goes
- Peer connections over uTP ([BEP 29](https://www.bittorrent.org/beps/bep_0029.html))
- Protocol encryption
- BitTorrent v2 and hybrid torrents ([BEP 52](https://www.bittorrent.org/beps/bep_0052.html))
- IPv6 and NAT traversal

## BEP support

| BEP                                                 | Title                                      | Status                                    |
| --------------------------------------------------- | ------------------------------------------ | ----------------------------------------- |
| [3](https://www.bittorrent.org/beps/bep_0003.html)  | The BitTorrent protocol                    | Metainfo, HTTP tracker and peer wire done |
| [7](https://www.bittorrent.org/beps/bep_0007.html)  | IPv6 tracker extension                     | Done                                      |
| [12](https://www.bittorrent.org/beps/bep_0012.html) | Multitracker metadata extension            | Done                                      |
| [15](https://www.bittorrent.org/beps/bep_0015.html) | UDP tracker protocol                       | Done                                      |
| [23](https://www.bittorrent.org/beps/bep_0023.html) | Tracker returns compact peer lists         | Done                                      |
| [5](https://www.bittorrent.org/beps/bep_0005.html)  | DHT protocol                               | Planned                                   |
| [9](https://www.bittorrent.org/beps/bep_0009.html)  | Extension for peers to send metadata files | Planned                                   |
| [10](https://www.bittorrent.org/beps/bep_0010.html) | Extension protocol                         | Planned                                   |
| [11](https://www.bittorrent.org/beps/bep_0011.html) | Peer exchange                              | Planned                                   |
| [29](https://www.bittorrent.org/beps/bep_0029.html) | uTorrent transport protocol                | Maybe later                               |
| [52](https://www.bittorrent.org/beps/bep_0052.html) | BitTorrent v2                              | Maybe later                               |
