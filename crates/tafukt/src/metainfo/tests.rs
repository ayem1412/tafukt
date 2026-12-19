use std::error::Error as _;

use super::{FileEntry, Info, InfoHash, Metainfo, MetainfoError, ParseInfoHashError};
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

#[test]
fn from_info_bytes_matches_known_sha1_vectors() {
    let cases: [(&[u8], &str); 3] = [
        (b"", "da39a3ee5e6b4b0d3255bfef95601890afd80709"),
        (b"abc", "a9993e364706816aba3e25717850c26c9cd0d89d"),
        (
            b"The quick brown fox jumps over the lazy dog",
            "2fd4e1c67a2d28fced849ee1bb76e7391b93eb12",
        ),
    ];
    for (input, hex) in cases {
        assert_eq!(InfoHash::from_info_bytes(input).to_string(), hex);
    }
}

#[test]
fn from_info_bytes_hashes_a_one_million_byte_input() {
    let input = vec![b'a'; 1_000_000];
    assert_eq!(
        InfoHash::from_info_bytes(&input).to_string(),
        "34aa973cd4c4daa4f61eeb2bdbad27316534016f"
    );
}

#[test]
fn from_info_bytes_changes_when_one_byte_changes() {
    let original = b"d4:name1:ae".to_vec();
    let mut changed = original.clone();
    changed[9] = b'b';
    assert_ne!(
        InfoHash::from_info_bytes(&original),
        InfoHash::from_info_bytes(&changed)
    );
}

fn sample_metainfo() -> Metainfo {
    Metainfo {
        announce: Some("http://tracker.example/announce".to_owned()),
        announce_list: vec![
            vec!["http://a.example/announce".to_owned()],
            vec![
                "udp://b.example:6969".to_owned(),
                "udp://c.example:6969".to_owned(),
            ],
        ],
        info_hash: InfoHash::from_bytes(BYTES),
        info: Info {
            name: "album".to_owned(),
            piece_length: 16_384,
            pieces: vec![[1; 20], [2; 20]],
            files: vec![
                FileEntry {
                    path: vec!["cd1".to_owned(), "track.flac".to_owned()],
                    length: 20_000,
                },
                FileEntry {
                    path: vec!["cover.jpg".to_owned()],
                    length: 1_000,
                },
            ],
            total_length: 21_000,
            multi_file: true,
            private: true,
        },
    }
}

#[test]
fn metainfo_getters_return_the_fields() {
    let metainfo = sample_metainfo();
    assert_eq!(metainfo.announce(), Some("http://tracker.example/announce"));
    assert_eq!(metainfo.announce_list().len(), 2);
    assert_eq!(
        metainfo.announce_list()[1],
        ["udp://b.example:6969", "udp://c.example:6969"]
    );
    assert_eq!(metainfo.info_hash(), InfoHash::from_bytes(BYTES));
}

#[test]
fn info_getters_return_the_fields() {
    let metainfo = sample_metainfo();
    let info = metainfo.info();
    assert_eq!(info.name(), "album");
    assert_eq!(info.piece_length(), 16_384);
    assert_eq!(info.pieces(), &[[1; 20], [2; 20]]);
    assert_eq!(info.total_length(), 21_000);
    assert!(info.multi_file());
    assert!(info.private());

    let files = info.files();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].path(), ["cd1", "track.flac"]);
    assert_eq!(files[0].length(), 20_000);
    assert_eq!(files[1].path(), ["cover.jpg"]);
    assert_eq!(files[1].length(), 1_000);
}

#[test]
fn announce_is_none_when_absent() {
    let mut metainfo = sample_metainfo();
    metainfo.announce = None;
    metainfo.announce_list.clear();
    assert_eq!(metainfo.announce(), None);
    assert_eq!(metainfo.announce_list(), Vec::<Vec<String>>::new());
}

#[test]
fn display_matches_std_hex_for_every_byte_value() {
    for byte in 0..=u8::MAX {
        let mut bytes = [0; 20];
        bytes[0] = byte;
        bytes[19] = byte;
        let shown = InfoHash::from_bytes(bytes).to_string();
        assert_eq!(&shown[..2], format!("{byte:02x}"));
        assert_eq!(&shown[38..], format!("{byte:02x}"));
    }
}

#[test]
fn display_ignores_width_and_fill() {
    let hash = InfoHash::from_bytes(BYTES);
    assert_eq!(format!("{hash:>50}"), HEX);
}

/// Builds an `Info` with `count` pieces of `piece_length` bytes and `total_length` bytes in all.
fn sized_info(piece_length: u64, count: usize, total_length: u64) -> Info {
    Info {
        name: "file".to_owned(),
        piece_length,
        pieces: vec![[0; 20]; count],
        files: vec![FileEntry {
            path: vec!["file".to_owned()],
            length: total_length,
        }],
        total_length,
        multi_file: false,
        private: false,
    }
}

#[test]
fn piece_size_of_full_pieces_is_piece_length() {
    let info = sized_info(262_144, 3, 600_000);
    assert_eq!(info.piece_size(0), Some(262_144));
    assert_eq!(info.piece_size(1), Some(262_144));
}

#[test]
fn piece_size_of_last_piece_is_the_rest() {
    let info = sized_info(262_144, 3, 600_000);
    assert_eq!(info.piece_size(2), Some(75_712));
}

#[test]
fn piece_size_of_last_piece_can_be_full() {
    let info = sized_info(16_384, 2, 32_768);
    assert_eq!(info.piece_size(1), Some(16_384));
}

#[test]
fn piece_size_of_single_piece_is_total_length() {
    let info = sized_info(262_144, 1, 1_000);
    assert_eq!(info.piece_size(0), Some(1_000));
}

#[test]
fn piece_size_past_the_end_is_none() {
    let info = sized_info(262_144, 3, 600_000);
    assert_eq!(info.piece_size(3), None);
    assert_eq!(info.piece_size(u32::MAX), None);
}

#[test]
fn piece_size_does_not_overflow() {
    let info = sized_info(u64::MAX, 3, 10);
    assert_eq!(info.piece_size(2), None);
}

#[test]
fn piece_size_does_not_underflow() {
    let info = sized_info(1_000, 3, 1_500);
    assert_eq!(info.piece_size(2), None);
}
