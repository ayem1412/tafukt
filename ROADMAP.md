# Roadmap

tafukt is a headless BitTorrent engine written from scratch in Rust and controlled over gRPC.
This file tracks where the project is and what comes next. Plans change as we learn, so treat
the order of later phases as a guide, not a promise.

## Where we are

Phases 0, 1 and 2 are done. tafukt `0.1.0` is on crates.io: it decodes and encodes bencode,
parses `.torrent` files and computes their info-hash. Phase 3 is under way: tafukt can now
announce to HTTP and UDP trackers and read their IPv4 and IPv6 peer lists. Next up is
choosing between several trackers and their tiers.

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

- [x] Parse `.torrent` files: single-file and multi-file layouts
- [x] Validate untrusted input: piece length, `pieces` a multiple of 20 bytes, safe file paths
- [x] Compute the SHA-1 info-hash from the raw `info` bytes
- [x] First release on crates.io (`0.1.0`)

### 3. Trackers

- [x] HTTP announce with compact peer lists, IPv4 and IPv6
- [x] UDP trackers
- [ ] Multiple trackers and tiers

### 4. Peer wire protocol

- [ ] Handshake
- [ ] Core messages: bitfield, have, request, piece, cancel
- [ ] Download one piece from one peer and verify its hash

### 5. Storage and piece management

- [ ] Write pieces to disk, including multi-file torrents
- [ ] Resume a partial download by re-checking pieces
- [ ] Piece picker: rarest first, endgame mode
- [ ] Download from many peers at once

### 6. Uploading and fairness

- [ ] Serve pieces to peers
- [ ] Choking: tit-for-tat and optimistic unchoke
- [ ] Rate limits and connection limits

### 7. DHT and magnet links

- [ ] DHT node and routing table
- [ ] Peer lookup through the DHT
- [ ] Extension protocol and metadata exchange, so magnet links work
- [ ] Peer exchange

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
- Peer connections over uTP
- Protocol encryption
- BitTorrent v2 and hybrid torrents
- IPv6 and NAT traversal
