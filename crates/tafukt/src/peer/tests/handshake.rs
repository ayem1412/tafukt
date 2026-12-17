//! Tests for encoding and decoding the handshake.

use crate::{Handshake, HandshakeError, InfoHash, PeerId};

/// Info-hash used by every test, with distinct bytes so a swapped field shows up.
const INFO_HASH: [u8; 20] = *b"AAAAAAAAAABBBBBBBBBB";

/// Peer id used by every test, in the style of another client.
const PEER_ID: [u8; 20] = *b"-qB4650-012345678901";

/// Builds the handshake used by most tests.
fn handshake() -> Handshake {
    Handshake::new(InfoHash::from_bytes(INFO_HASH), PeerId::from_bytes(PEER_ID))
}

/// Builds the 68 wire bytes of [`handshake`] by hand, part by part.
fn wire(reserved: [u8; 8]) -> [u8; Handshake::LEN] {
    let mut bytes = Vec::with_capacity(Handshake::LEN);
    bytes.push(19);
    bytes.extend_from_slice(b"BitTorrent protocol");
    bytes.extend_from_slice(&reserved);
    bytes.extend_from_slice(&INFO_HASH);
    bytes.extend_from_slice(&PEER_ID);
    bytes.try_into().unwrap()
}

#[test]
fn len_is_68() {
    assert_eq!(Handshake::LEN, 68);
}

#[test]
fn new_announces_no_extension() {
    assert_eq!(handshake().reserved, [0; 8]);
}

#[test]
fn new_keeps_info_hash_and_peer_id() {
    let handshake = handshake();
    assert_eq!(handshake.info_hash.as_bytes(), &INFO_HASH);
    assert_eq!(handshake.peer_id.as_bytes(), &PEER_ID);
}

#[test]
fn encode_matches_wire_layout() {
    assert_eq!(handshake().encode(), wire([0; 8]));
}

#[test]
fn encode_puts_each_part_at_its_offset() {
    let bytes = handshake().encode();
    assert_eq!(bytes.first(), Some(&19));
    assert_eq!(bytes.get(1..20), Some(&b"BitTorrent protocol"[..]));
    assert_eq!(bytes.get(20..28), Some(&[0; 8][..]));
    assert_eq!(bytes.get(28..48), Some(&INFO_HASH[..]));
    assert_eq!(bytes.get(48..68), Some(&PEER_ID[..]));
}

#[test]
fn encode_writes_reserved_bits() {
    let mut handshake = handshake();
    handshake.reserved = [1, 2, 3, 4, 5, 0x10, 7, 8];
    assert_eq!(handshake.encode(), wire([1, 2, 3, 4, 5, 0x10, 7, 8]));
}

#[test]
fn decode_reads_every_field() {
    let decoded = Handshake::decode(&wire([0, 0, 0, 0, 0, 0x10, 0, 0x05])).unwrap();
    assert_eq!(decoded.reserved, [0, 0, 0, 0, 0, 0x10, 0, 0x05]);
    assert_eq!(decoded.info_hash.as_bytes(), &INFO_HASH);
    assert_eq!(decoded.peer_id.as_bytes(), &PEER_ID);
}

#[test]
fn round_trip() {
    let handshake = handshake();
    assert_eq!(Handshake::decode(&handshake.encode()), Ok(handshake));
}

#[test]
fn round_trip_with_all_bits_set() {
    let handshake = Handshake {
        reserved: [0xff; 8],
        info_hash: InfoHash::from_bytes([0xff; 20]),
        peer_id: PeerId::from_bytes([0xff; 20]),
    };
    assert_eq!(Handshake::decode(&handshake.encode()), Ok(handshake));
}

#[test]
fn round_trip_with_own_peer_id() {
    let handshake = Handshake::new(InfoHash::from_bytes(INFO_HASH), PeerId::generate());
    assert_eq!(Handshake::decode(&handshake.encode()), Ok(handshake));
}

#[test]
fn decode_rejects_wrong_protocol_length() {
    for length in [0, 1, 18, 20, 255] {
        let mut bytes = wire([0; 8]);
        bytes[0] = length;
        assert_eq!(
            Handshake::decode(&bytes),
            Err(HandshakeError::InvalidProtocolLength(length))
        );
    }
}

#[test]
fn decode_checks_length_before_protocol() {
    let mut bytes = [0; Handshake::LEN];
    bytes[0] = 7;
    assert_eq!(
        Handshake::decode(&bytes),
        Err(HandshakeError::InvalidProtocolLength(7))
    );
}

#[test]
fn decode_rejects_wrong_protocol_name() {
    let mut bytes = wire([0; 8]);
    bytes[1..20].copy_from_slice(b"bittorrent protocol");
    assert_eq!(
        Handshake::decode(&bytes),
        Err(HandshakeError::InvalidProtocol)
    );
}

#[test]
fn decode_rejects_any_changed_protocol_byte() {
    for index in 1..20 {
        let mut bytes = wire([0; 8]);
        bytes[index] ^= 0x01;
        assert_eq!(
            Handshake::decode(&bytes),
            Err(HandshakeError::InvalidProtocol),
            "byte {index} was changed"
        );
    }
}

#[test]
fn decode_rejects_all_zeros() {
    assert_eq!(
        Handshake::decode(&[0; Handshake::LEN]),
        Err(HandshakeError::InvalidProtocolLength(0))
    );
}

#[test]
fn decode_rejects_all_ones() {
    assert_eq!(
        Handshake::decode(&[0xff; Handshake::LEN]),
        Err(HandshakeError::InvalidProtocolLength(0xff))
    );
}

#[test]
fn decode_does_not_check_info_hash() {
    let mut bytes = wire([0; 8]);
    bytes[28..48].copy_from_slice(&[0; 20]);
    let decoded = Handshake::decode(&bytes).unwrap();
    assert_eq!(decoded.info_hash.as_bytes(), &[0; 20]);
}

#[test]
fn handshake_is_copy() {
    let handshake = handshake();
    let copy = handshake;
    assert_eq!(handshake, copy);
}
