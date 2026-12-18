//! Tests for encoding and decoding peer messages.

use crate::{BlockRequest, Message, MessageError};

/// Encodes `message` into a fresh buffer.
fn encode(message: &Message) -> Vec<u8> {
    let mut out = Vec::new();
    message.encode(&mut out).unwrap();
    out
}

/// A block request with distinct fields, so a swapped field shows up.
const BLOCK: BlockRequest = BlockRequest {
    index: 1,
    begin: 0x4000,
    length: 0x4000,
};

#[test]
fn max_len_is_128_kib() {
    assert_eq!(Message::MAX_LEN, 131_072);
}

#[test]
fn encodes_keep_alive_as_zero_length() {
    assert_eq!(encode(&Message::KeepAlive), [0, 0, 0, 0]);
}

#[test]
fn encodes_messages_without_payload() {
    assert_eq!(encode(&Message::Choke), [0, 0, 0, 1, 0]);
    assert_eq!(encode(&Message::Unchoke), [0, 0, 0, 1, 1]);
    assert_eq!(encode(&Message::Interested), [0, 0, 0, 1, 2]);
    assert_eq!(encode(&Message::NotInterested), [0, 0, 0, 1, 3]);
}

#[test]
fn encodes_have() {
    assert_eq!(
        encode(&Message::Have(0x0102_0304)),
        [0, 0, 0, 5, 4, 1, 2, 3, 4]
    );
}

#[test]
fn encodes_bitfield() {
    assert_eq!(
        encode(&Message::Bitfield(vec![0b1010_0000, 0xff])),
        [0, 0, 0, 3, 5, 0b1010_0000, 0xff]
    );
}

#[test]
fn encodes_empty_bitfield() {
    assert_eq!(encode(&Message::Bitfield(Vec::new())), [0, 0, 0, 1, 5]);
}

#[test]
fn encodes_request() {
    assert_eq!(
        encode(&Message::Request(BLOCK)),
        [0, 0, 0, 13, 6, 0, 0, 0, 1, 0, 0, 0x40, 0, 0, 0, 0x40, 0]
    );
}

#[test]
fn encodes_cancel() {
    assert_eq!(
        encode(&Message::Cancel(BLOCK)),
        [0, 0, 0, 13, 8, 0, 0, 0, 1, 0, 0, 0x40, 0, 0, 0, 0x40, 0]
    );
}

#[test]
fn encodes_piece() {
    let message = Message::Piece {
        index: 2,
        begin: 0x10,
        data: b"abc".to_vec(),
    };
    assert_eq!(
        encode(&message),
        [0, 0, 0, 12, 7, 0, 0, 0, 2, 0, 0, 0, 0x10, b'a', b'b', b'c']
    );
}

#[test]
fn encodes_piece_with_empty_block() {
    let message = Message::Piece {
        index: 0,
        begin: 0,
        data: Vec::new(),
    };
    assert_eq!(encode(&message), [0, 0, 0, 9, 7, 0, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn encodes_port() {
    assert_eq!(encode(&Message::Port(6881)), [0, 0, 0, 3, 9, 0x1a, 0xe1]);
}

#[test]
fn encodes_full_size_block() {
    let message = Message::Piece {
        index: 0,
        begin: 0,
        data: vec![7; 16 * 1024],
    };
    let bytes = encode(&message);
    assert_eq!(bytes.len(), 4 + 9 + 16 * 1024);
    assert_eq!(bytes.get(..4), Some(&16_393_u32.to_be_bytes()[..]));
}

#[test]
fn encodes_message_of_exactly_max_len() {
    let bits = vec![0; Message::MAX_LEN as usize - 1];
    let bytes = encode(&Message::Bitfield(bits));
    assert_eq!(bytes.get(..4), Some(&Message::MAX_LEN.to_be_bytes()[..]));
    assert_eq!(bytes.len(), 4 + Message::MAX_LEN as usize);
}

#[test]
fn rejects_message_over_max_len() {
    let bits = vec![0; Message::MAX_LEN as usize];
    let mut out = Vec::new();
    assert_eq!(
        Message::Bitfield(bits).encode(&mut out),
        Err(MessageError::TooLong {
            len: Message::MAX_LEN + 1,
            max: Message::MAX_LEN
        })
    );
}

#[test]
fn rejects_oversized_piece() {
    let message = Message::Piece {
        index: 0,
        begin: 0,
        data: vec![0; Message::MAX_LEN as usize],
    };
    let mut out = Vec::new();
    assert!(matches!(
        message.encode(&mut out),
        Err(MessageError::TooLong { .. })
    ));
}

#[test]
fn writes_nothing_on_error() {
    let mut out = vec![1, 2, 3];
    let bits = vec![0; Message::MAX_LEN as usize];
    assert!(Message::Bitfield(bits).encode(&mut out).is_err());
    assert_eq!(out, [1, 2, 3]);
}

#[test]
fn appends_to_existing_bytes() {
    let mut out = vec![0xee];
    Message::Choke.encode(&mut out).unwrap();
    Message::Have(9).encode(&mut out).unwrap();
    assert_eq!(out, [0xee, 0, 0, 0, 1, 0, 0, 0, 0, 5, 4, 0, 0, 0, 9]);
}

/// Decodes `bytes`, which must hold exactly one whole message.
fn decode(bytes: &[u8]) -> Message {
    let (message, used) = Message::decode(bytes).unwrap().unwrap();
    assert_eq!(used, bytes.len());
    message
}

/// Builds a message with length prefix `len`, id `id` and payload `payload`.
fn frame(len: u32, id: u8, payload: &[u8]) -> Vec<u8> {
    let mut bytes = len.to_be_bytes().to_vec();
    bytes.push(id);
    bytes.extend_from_slice(payload);
    bytes
}

/// One message of every kind.
fn every_message() -> Vec<Message> {
    vec![
        Message::KeepAlive,
        Message::Choke,
        Message::Unchoke,
        Message::Interested,
        Message::NotInterested,
        Message::Have(0x0102_0304),
        Message::Bitfield(vec![0b1010_0000, 0xff]),
        Message::Bitfield(Vec::new()),
        Message::Request(BLOCK),
        Message::Piece {
            index: 2,
            begin: 0x10,
            data: b"abc".to_vec(),
        },
        Message::Piece {
            index: 0,
            begin: 0,
            data: Vec::new(),
        },
        Message::Cancel(BLOCK),
        Message::Port(6881),
    ]
}

#[test]
fn round_trips_every_message() {
    for message in every_message() {
        assert_eq!(decode(&encode(&message)), message);
    }
}

#[test]
fn round_trips_full_size_block() {
    let message = Message::Piece {
        index: 7,
        begin: 0x4000,
        data: (0..=255u8).cycle().take(16 * 1024).collect(),
    };
    assert_eq!(decode(&encode(&message)), message);
}

#[test]
fn round_trips_message_of_exactly_max_len() {
    let message = Message::Bitfield(vec![0xaa; Message::MAX_LEN as usize - 1]);
    assert_eq!(decode(&encode(&message)), message);
}

#[test]
fn decodes_keep_alive() {
    assert_eq!(decode(&[0, 0, 0, 0]), Message::KeepAlive);
}

#[test]
fn decodes_request_fields() {
    let bytes = [0, 0, 0, 13, 6, 0, 0, 0, 1, 0, 0, 0x40, 0, 0, 0, 0x40, 0];
    assert_eq!(decode(&bytes), Message::Request(BLOCK));
}

#[test]
fn needs_more_for_empty_input() {
    assert_eq!(Message::decode(&[]), Ok(None));
}

#[test]
fn needs_more_for_partial_prefix() {
    for len in 1..4 {
        assert_eq!(Message::decode(&[0; 3][..len]), Ok(None));
    }
}

#[test]
fn needs_more_for_every_truncated_message() {
    for message in every_message() {
        let bytes = encode(&message);
        for end in 0..bytes.len() {
            assert_eq!(
                Message::decode(&bytes[..end]),
                Ok(None),
                "{message:?} cut at {end}"
            );
        }
    }
}

#[test]
fn needs_more_when_only_prefix_of_big_message_arrived() {
    let bytes = Message::MAX_LEN.to_be_bytes();
    assert_eq!(Message::decode(&bytes), Ok(None));
}

#[test]
fn reports_bytes_used_and_leaves_the_rest() {
    let mut bytes = encode(&Message::Have(3));
    bytes.extend_from_slice(&encode(&Message::Unchoke));
    let (first, used) = Message::decode(&bytes).unwrap().unwrap();
    assert_eq!(first, Message::Have(3));
    assert_eq!(used, 9);
    let (second, used) = Message::decode(&bytes[9..]).unwrap().unwrap();
    assert_eq!(second, Message::Unchoke);
    assert_eq!(used, 5);
}

#[test]
fn ignores_following_partial_message() {
    let mut bytes = encode(&Message::Choke);
    bytes.extend_from_slice(&[0, 0, 0, 5, 4, 0]);
    assert_eq!(Message::decode(&bytes), Ok(Some((Message::Choke, 5))));
}

#[test]
fn rejects_length_over_max_before_body_arrives() {
    let bytes = (Message::MAX_LEN + 1).to_be_bytes();
    assert_eq!(
        Message::decode(&bytes),
        Err(MessageError::TooLong {
            len: Message::MAX_LEN + 1,
            max: Message::MAX_LEN
        })
    );
}

#[test]
fn rejects_huge_length() {
    assert_eq!(
        Message::decode(&[0xff, 0xff, 0xff, 0xff, 7]),
        Err(MessageError::TooLong {
            len: u32::MAX,
            max: Message::MAX_LEN
        })
    );
}

#[test]
fn rejects_unknown_ids() {
    for id in [10, 13, 20, 255] {
        assert_eq!(
            Message::decode(&frame(1, id, &[])),
            Err(MessageError::UnknownId(id))
        );
    }
}

#[test]
fn rejects_payload_on_messages_without_one() {
    for id in 0..=3 {
        assert_eq!(
            Message::decode(&frame(2, id, &[0])),
            Err(MessageError::WrongLength { id, len: 2 })
        );
    }
}

#[test]
fn rejects_wrong_have_length() {
    for size in [0_u32, 3, 5] {
        let len = 1 + size;
        assert_eq!(
            Message::decode(&frame(len, 4, &vec![0; size as usize])),
            Err(MessageError::WrongLength { id: 4, len })
        );
    }
}

#[test]
fn rejects_wrong_request_and_cancel_length() {
    for id in [6, 8] {
        for size in [0_u32, 4, 8, 11, 13, 16] {
            let len = 1 + size;
            assert_eq!(
                Message::decode(&frame(len, id, &vec![0; size as usize])),
                Err(MessageError::WrongLength { id, len }),
                "id {id}, payload {size}"
            );
        }
    }
}

#[test]
fn rejects_piece_shorter_than_header() {
    for size in 0_u32..8 {
        let len = 1 + size;
        assert_eq!(
            Message::decode(&frame(len, 7, &vec![0; size as usize])),
            Err(MessageError::WrongLength { id: 7, len })
        );
    }
}

#[test]
fn rejects_wrong_port_length() {
    for size in [0_u32, 1, 3] {
        let len = 1 + size;
        assert_eq!(
            Message::decode(&frame(len, 9, &vec![0; size as usize])),
            Err(MessageError::WrongLength { id: 9, len })
        );
    }
}

#[test]
fn never_panics_on_garbage() {
    let mut state: u32 = 0x1234_5678;
    for _ in 0..2_000 {
        let mut bytes = Vec::new();
        for _ in 0..(state % 40) {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let [_, byte, ..] = state.to_be_bytes();
            bytes.push(byte);
        }
        if let Some(first) = bytes.first_mut() {
            *first = 0;
        }
        let _ = Message::decode(&bytes);
        state = state.wrapping_add(1);
    }
}
