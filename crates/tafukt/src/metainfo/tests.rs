use std::error::Error as _;

use super::{InfoHash, MetainfoError, ParseInfoHashError};
use crate::bencode::DecodeError;

const HEX: &str = "0123456789abcdef00ff102030405060708090a0";
const BYTES: [u8; 20] = [
    0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x00, 0xff, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60,
    0x70, 0x80, 0x90, 0xa0,
];

#[test]
fn from_bytes_round_trips_through_as_bytes() {
    assert_eq!(InfoHash::from_bytes(BYTES).as_bytes(), &BYTES);
}

#[test]
fn display_is_40_lowercase_hex_digits() {
    let shown = InfoHash::from_bytes(BYTES).to_string();
    assert_eq!(shown, HEX);
    assert_eq!(shown.len(), 40);
}

#[test]
fn display_keeps_leading_zeros() {
    assert_eq!(InfoHash::from_bytes([0; 20]).to_string(), "0".repeat(40));
    let mut bytes = [0xff; 20];
    bytes[0] = 0x01;
    assert!(InfoHash::from_bytes(bytes).to_string().starts_with("01ff"));
}

#[test]
fn debug_wraps_the_hex() {
    assert_eq!(
        format!("{:?}", InfoHash::from_bytes(BYTES)),
        format!("InfoHash({HEX})")
    );
}

#[test]
fn from_hex_parses_lowercase() {
    assert_eq!(InfoHash::from_hex(HEX), Ok(InfoHash::from_bytes(BYTES)));
}

#[test]
fn from_hex_parses_uppercase_and_mixed_case() {
    let upper = HEX.to_uppercase();
    assert_eq!(InfoHash::from_hex(&upper), Ok(InfoHash::from_bytes(BYTES)));
    let mixed = "0123456789ABCDEF00Ff102030405060708090A0";
    assert_eq!(InfoHash::from_hex(mixed), Ok(InfoHash::from_bytes(BYTES)));
}

#[test]
fn from_hex_round_trips_through_display() {
    for bytes in [[0; 20], [0xff; 20], BYTES] {
        let hash = InfoHash::from_bytes(bytes);
        assert_eq!(InfoHash::from_hex(&hash.to_string()), Ok(hash));
    }
}

#[test]
fn from_hex_rejects_wrong_lengths() {
    for len in [0, 1, 20, 39, 41, 64, 80] {
        let hex = "a".repeat(len);
        assert_eq!(
            InfoHash::from_hex(&hex),
            Err(ParseInfoHashError::InvalidLength { found: len }),
            "length {len}"
        );
    }
}

#[test]
fn from_hex_rejects_oversized_input_without_parsing_it() {
    let hex = "g".repeat(1 << 20);
    assert_eq!(
        InfoHash::from_hex(&hex),
        Err(ParseInfoHashError::InvalidLength { found: 1 << 20 })
    );
}

#[test]
fn from_hex_reports_the_first_invalid_digit() {
    let cases = [
        (0, 'g'),
        (1, 'G'),
        (2, ' '),
        (17, 'x'),
        (38, '-'),
        (39, 'z'),
    ];
    for (index, bad) in cases {
        let mut hex: Vec<char> = HEX.chars().collect();
        hex[index] = bad;
        let hex: String = hex.into_iter().collect();
        assert_eq!(
            InfoHash::from_hex(&hex),
            Err(ParseInfoHashError::InvalidDigit { index }),
            "{bad:?} at {index}"
        );
    }
}

#[test]
fn from_hex_stops_at_the_first_of_several_invalid_digits() {
    let hex = format!("zz{}", &HEX[2..]);
    assert_eq!(
        InfoHash::from_hex(&hex),
        Err(ParseInfoHashError::InvalidDigit { index: 0 })
    );
}

#[test]
fn from_hex_rejects_non_ascii_input() {
    let hex = format!("é{}", &HEX[2..]);
    assert_eq!(hex.len(), 40);
    assert_eq!(
        InfoHash::from_hex(&hex),
        Err(ParseInfoHashError::InvalidDigit { index: 0 })
    );

    let hex = "é".repeat(20);
    assert_eq!(hex.chars().count(), 20);
    assert_eq!(
        InfoHash::from_hex(&hex),
        Err(ParseInfoHashError::InvalidDigit { index: 0 })
    );
}

#[test]
fn from_hex_rejects_0x_prefix() {
    let hex = format!("0x{}", &HEX[2..]);
    assert_eq!(
        InfoHash::from_hex(&hex),
        Err(ParseInfoHashError::InvalidDigit { index: 1 })
    );
}

#[test]
fn info_hashes_order_by_bytes() {
    let low = InfoHash::from_bytes([0; 20]);
    let high = InfoHash::from_bytes([0xff; 20]);
    assert!(low < high);
}

#[test]
fn parse_error_messages() {
    assert_eq!(
        ParseInfoHashError::InvalidLength { found: 39 }.to_string(),
        "info-hash must be 40 hex digits, found 39 bytes"
    );
    assert_eq!(
        ParseInfoHashError::InvalidDigit { index: 7 }.to_string(),
        "invalid hex digit at byte 7"
    );
}

#[test]
fn metainfo_error_wraps_decode_error_as_source() {
    let decode = DecodeError::UnexpectedEof { pos: 3 };
    let error = MetainfoError::from(decode);
    assert_eq!(error, MetainfoError::Bencode(decode));
    assert_eq!(error.to_string(), "invalid bencode");
    assert_eq!(
        error.source().map(ToString::to_string),
        Some(decode.to_string())
    );
}

#[test]
fn metainfo_error_messages() {
    let cases = [
        (
            MetainfoError::MissingField("info"),
            "missing field \"info\"",
        ),
        (
            MetainfoError::WrongType("piece length"),
            "field \"piece length\" has the wrong type",
        ),
        (
            MetainfoError::InvalidPieceLength,
            "piece length must be greater than zero",
        ),
        (
            MetainfoError::PiecesNotMultipleOf20 { len: 41 },
            "pieces length 41 is not a multiple of 20",
        ),
        (
            MetainfoError::PieceCountMismatch {
                expected: 3,
                found: 2,
            },
            "expected 3 piece hashes, found 2",
        ),
        (
            MetainfoError::InvalidLength("length"),
            "field \"length\" has an invalid value",
        ),
        (
            MetainfoError::LengthOverflow,
            "total length of the files overflows",
        ),
        (MetainfoError::NoFiles, "torrent has no files"),
        (MetainfoError::UnsafePath, "unsafe file path"),
        (
            MetainfoError::InvalidUtf8("name"),
            "field \"name\" is not valid UTF-8",
        ),
    ];
    for (error, message) in cases {
        assert_eq!(error.to_string(), message);
        assert!(error.source().is_none(), "{error:?} has no source");
    }
}
