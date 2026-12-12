use std::collections::BTreeMap;

use super::{InfoHash, Metainfo, MetainfoError};
use crate::bencode::{DecodeError, Value, encode};

type Dict = BTreeMap<Vec<u8>, Value>;

const PIECE: [u8; 20] = [0xab; 20];

fn bytes(value: &[u8]) -> Value {
    Value::Bytes(value.to_vec())
}

fn text(value: &str) -> Value {
    bytes(value.as_bytes())
}

fn int(value: i64) -> Value {
    Value::Int(value)
}

fn list(values: impl IntoIterator<Item = Value>) -> Value {
    Value::List(values.into_iter().collect())
}

fn dict<const N: usize>(pairs: [(&str, Value); N]) -> Dict {
    pairs
        .into_iter()
        .map(|(key, value)| (key.as_bytes().to_vec(), value))
        .collect()
}

fn pieces(count: usize) -> Value {
    Value::Bytes(PIECE.repeat(count))
}

fn file(path: &[&str], length: i64) -> Value {
    Value::Dict(dict([
        ("length", int(length)),
        ("path", list(path.iter().map(|part| text(part)))),
    ]))
}

/// A valid single-file `info` dictionary: 20 001 bytes in 3 pieces of 10 000.
fn single_info() -> Dict {
    dict([
        ("length", int(20_001)),
        ("name", text("debian.iso")),
        ("piece length", int(10_000)),
        ("pieces", pieces(3)),
    ])
}

/// A valid multi-file `info` dictionary: 15 000 bytes in 2 pieces of 10 000.
fn multi_info() -> Dict {
    dict([
        (
            "files",
            list([
                file(&["disc 1", "track.flac"], 12_000),
                file(&["cover.jpg"], 3_000),
            ]),
        ),
        ("name", text("album")),
        ("piece length", int(10_000)),
        ("pieces", pieces(2)),
    ])
}

fn torrent_with(root: Dict) -> Vec<u8> {
    encode(&Value::Dict(root))
}

fn torrent(info: Dict) -> Vec<u8> {
    torrent_with(dict([
        ("announce", text("http://tracker.example/announce")),
        ("info", Value::Dict(info)),
    ]))
}

fn parse_info(info: Dict) -> Result<Metainfo, MetainfoError> {
    Metainfo::from_bytes(&torrent(info))
}

fn with(mut info: Dict, key: &str, value: Value) -> Dict {
    info.insert(key.as_bytes().to_vec(), value);
    info
}

fn without(mut info: Dict, key: &str) -> Dict {
    info.remove(key.as_bytes());
    info
}

fn multi_with_files(files: Value) -> Dict {
    with(multi_info(), "files", files)
}

// Valid torrents

#[test]
fn parses_a_single_file_torrent() {
    let metainfo = parse_info(single_info()).unwrap();
    assert_eq!(metainfo.announce(), Some("http://tracker.example/announce"));
    assert_eq!(metainfo.announce_list(), Vec::<Vec<String>>::new());

    let info = metainfo.info();
    assert_eq!(info.name(), "debian.iso");
    assert_eq!(info.piece_length(), 10_000);
    assert_eq!(info.pieces(), &[PIECE; 3]);
    assert_eq!(info.total_length(), 20_001);
    assert!(!info.multi_file());
    assert!(!info.private());

    assert_eq!(info.files().len(), 1);
    assert_eq!(info.files()[0].path(), ["debian.iso"]);
    assert_eq!(info.files()[0].length(), 20_001);
}

#[test]
fn parses_a_multi_file_torrent() {
    let metainfo = parse_info(multi_info()).unwrap();
    let info = metainfo.info();
    assert_eq!(info.name(), "album");
    assert!(info.multi_file());
    assert_eq!(info.total_length(), 15_000);
    assert_eq!(info.pieces().len(), 2);

    let files = info.files();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].path(), ["disc 1", "track.flac"]);
    assert_eq!(files[0].length(), 12_000);
    assert_eq!(files[1].path(), ["cover.jpg"]);
    assert_eq!(files[1].length(), 3_000);
}

#[test]
fn multi_file_torrent_with_one_file_stays_multi_file() {
    let info = multi_with_files(list([file(&["only.txt"], 15_000)]));
    let metainfo = parse_info(info).unwrap();
    assert!(metainfo.info().multi_file());
    assert_eq!(metainfo.info().files()[0].path(), ["only.txt"]);
}

#[test]
fn files_key_wins_over_length() {
    let info = with(multi_info(), "length", int(1));
    let metainfo = parse_info(info).unwrap();
    assert!(metainfo.info().multi_file());
    assert_eq!(metainfo.info().total_length(), 15_000);
}

#[test]
fn zero_length_files_are_allowed() {
    let info = multi_with_files(list([file(&["empty"], 0), file(&["data"], 15_000)]));
    let metainfo = parse_info(info).unwrap();
    assert_eq!(metainfo.info().files()[0].length(), 0);
}

#[test]
fn accepts_non_ascii_utf8_names() {
    let info = with(single_info(), "name", text("ⵜⴰⴼⵓⴽⵜ.iso"));
    assert_eq!(parse_info(info).unwrap().info().name(), "ⵜⴰⴼⵓⴽⵜ.iso");
}

#[test]
fn ignores_unknown_fields() {
    let mut root = dict([
        ("comment", text("hello")),
        ("created by", text("tafukt")),
        ("creation date", int(1_700_000_000)),
        (
            "info",
            Value::Dict(with(single_info(), "source", text("x"))),
        ),
    ]);
    root.insert(b"url-list".to_vec(), list([text("http://mirror.example/")]));
    assert!(Metainfo::from_bytes(&torrent_with(root)).is_ok());
}

#[test]
fn announce_is_optional() {
    let data = torrent_with(dict([("info", Value::Dict(single_info()))]));
    assert_eq!(Metainfo::from_bytes(&data).unwrap().announce(), None);
}

#[test]
fn parses_announce_list_tiers_and_drops_empty_ones() {
    let data = torrent_with(dict([
        (
            "announce-list",
            list([
                list([text("http://a.example/announce")]),
                list([]),
                list([text("udp://b.example:6969"), text("udp://c.example:6969")]),
            ]),
        ),
        ("info", Value::Dict(single_info())),
    ]));
    let metainfo = Metainfo::from_bytes(&data).unwrap();
    assert_eq!(
        metainfo.announce_list(),
        [
            vec!["http://a.example/announce".to_owned()],
            vec![
                "udp://b.example:6969".to_owned(),
                "udp://c.example:6969".to_owned()
            ],
        ]
    );
}

#[test]
fn private_flag() {
    let private = |value| parse_info(with(single_info(), "private", value));
    assert!(private(int(1)).unwrap().info().private());
    assert!(!private(int(0)).unwrap().info().private());
    assert!(!private(int(2)).unwrap().info().private());
    assert_eq!(
        private(text("1")).unwrap_err(),
        MetainfoError::WrongType("private")
    );
}

// Piece count

#[test]
fn last_piece_may_be_shorter() {
    let info = with(
        with(single_info(), "length", int(20_001)),
        "pieces",
        pieces(3),
    );
    assert!(parse_info(info).is_ok());
}

#[test]
fn exact_multiple_of_piece_length() {
    let info = with(
        with(single_info(), "length", int(20_000)),
        "pieces",
        pieces(2),
    );
    assert_eq!(parse_info(info).unwrap().info().pieces().len(), 2);
}

#[test]
fn file_smaller_than_one_piece() {
    let info = with(with(single_info(), "length", int(1)), "pieces", pieces(1));
    assert!(parse_info(info).is_ok());
}

#[test]
fn huge_piece_length_with_one_piece() {
    let info = with(
        with(single_info(), "piece length", int(i64::MAX)),
        "pieces",
        pieces(1),
    );
    assert_eq!(
        parse_info(info).unwrap().info().piece_length(),
        i64::MAX.unsigned_abs()
    );
}

#[test]
fn too_few_pieces() {
    let info = with(single_info(), "pieces", pieces(2));
    assert_eq!(
        parse_info(info).unwrap_err(),
        MetainfoError::PieceCountMismatch {
            expected: 3,
            found: 2
        }
    );
}

#[test]
fn too_many_pieces() {
    let info = with(single_info(), "pieces", pieces(4));
    assert_eq!(
        parse_info(info).unwrap_err(),
        MetainfoError::PieceCountMismatch {
            expected: 3,
            found: 4
        }
    );
}

#[test]
fn no_pieces_for_non_empty_content() {
    let info = with(single_info(), "pieces", pieces(0));
    assert_eq!(
        parse_info(info).unwrap_err(),
        MetainfoError::PieceCountMismatch {
            expected: 3,
            found: 0
        }
    );
}

// Info-hash

#[test]
fn info_hash_is_sha1_of_the_raw_info_bytes() {
    let mut data = b"d8:announce20:http://t.example/ann4:info".to_vec();
    data.extend_from_slice(b"d6:lengthi5e4:name5:a.txt12:piece lengthi16384e6:pieces20:");
    data.extend_from_slice(&[0; 20]);
    data.extend_from_slice(b"ee");

    let metainfo = Metainfo::from_bytes(&data).unwrap();
    assert_eq!(
        metainfo.info_hash(),
        InfoHash::from_hex("01602bcf4631827ee0244b891f1324f2d243ba72").unwrap()
    );
}

#[test]
fn info_hash_matches_hashing_the_encoded_info_dict() {
    let info = multi_info();
    let expected = InfoHash::from_info_bytes(&encode(&Value::Dict(info.clone())));
    assert_eq!(parse_info(info).unwrap().info_hash(), expected);
}

#[test]
fn info_hash_ignores_fields_outside_info() {
    let plain = Metainfo::from_bytes(&torrent(single_info())).unwrap();
    let commented = Metainfo::from_bytes(&torrent_with(dict([
        ("comment", text("a different comment")),
        ("info", Value::Dict(single_info())),
    ])))
    .unwrap();
    assert_eq!(plain.info_hash(), commented.info_hash());
}

#[test]
fn info_hash_covers_unknown_fields_inside_info() {
    let plain = parse_info(single_info()).unwrap();
    let extra = parse_info(with(single_info(), "source", text("x"))).unwrap();
    assert_ne!(plain.info_hash(), extra.info_hash());
}

// Malformed and truncated input

#[test]
fn rejects_invalid_bencode() {
    assert!(matches!(
        Metainfo::from_bytes(b"not bencode"),
        Err(MetainfoError::Bencode(_))
    ));
}

#[test]
fn rejects_empty_input() {
    assert_eq!(
        Metainfo::from_bytes(b"").unwrap_err(),
        MetainfoError::Bencode(DecodeError::UnexpectedEof { pos: 0 })
    );
}

#[test]
fn rejects_trailing_data() {
    let mut data = torrent(single_info());
    data.push(b'x');
    assert!(matches!(
        Metainfo::from_bytes(&data),
        Err(MetainfoError::Bencode(DecodeError::TrailingData { .. }))
    ));
}

#[test]
fn every_truncation_of_a_valid_torrent_is_an_error() {
    let data = torrent(multi_info());
    for len in 0..data.len() {
        assert!(
            Metainfo::from_bytes(&data[..len]).is_err(),
            "prefix of {len} bytes parsed"
        );
    }
}

#[test]
fn rejects_a_root_that_is_not_a_dict() {
    for data in [b"i1e".as_slice(), b"4:spam", b"le"] {
        assert_eq!(
            Metainfo::from_bytes(data).unwrap_err(),
            MetainfoError::WrongType("root")
        );
    }
}

#[test]
fn rejects_missing_info() {
    let data = torrent_with(dict([("announce", text("http://t.example/"))]));
    assert_eq!(
        Metainfo::from_bytes(&data).unwrap_err(),
        MetainfoError::MissingField("info")
    );
}

#[test]
fn rejects_info_that_is_not_a_dict() {
    let data = torrent_with(dict([("info", list([]))]));
    assert_eq!(
        Metainfo::from_bytes(&data).unwrap_err(),
        MetainfoError::WrongType("info")
    );
}

#[test]
fn rejects_missing_required_fields() {
    for key in ["name", "piece length", "pieces"] {
        assert_eq!(
            parse_info(without(single_info(), key)).unwrap_err(),
            MetainfoError::MissingField(key),
            "{key}"
        );
    }
}

#[test]
fn rejects_missing_length_and_files() {
    assert_eq!(
        parse_info(without(single_info(), "length")).unwrap_err(),
        MetainfoError::MissingField("length")
    );
}

#[test]
fn rejects_fields_with_the_wrong_type() {
    let cases = [
        ("name", int(1)),
        ("piece length", text("10000")),
        ("pieces", int(0)),
        ("length", text("20001")),
        ("files", text("a")),
    ];
    for (key, value) in cases {
        assert_eq!(
            parse_info(with(single_info(), key, value)).unwrap_err(),
            MetainfoError::WrongType(key),
            "{key}"
        );
    }
}

#[test]
fn rejects_announce_with_the_wrong_type() {
    let data = torrent_with(dict([
        ("announce", int(1)),
        ("info", Value::Dict(single_info())),
    ]));
    assert_eq!(
        Metainfo::from_bytes(&data).unwrap_err(),
        MetainfoError::WrongType("announce")
    );
}

#[test]
fn rejects_malformed_announce_lists() {
    let shapes = [
        text("http://a.example/"),
        list([text("http://a.example/")]),
        list([list([int(1)])]),
    ];
    for shape in shapes {
        let data = torrent_with(dict([
            ("announce-list", shape.clone()),
            ("info", Value::Dict(single_info())),
        ]));
        assert_eq!(
            Metainfo::from_bytes(&data).unwrap_err(),
            MetainfoError::WrongType("announce-list"),
            "{shape:?}"
        );
    }
}

#[test]
fn rejects_non_utf8_text() {
    let info = with(single_info(), "name", bytes(b"bad\xff.iso"));
    assert_eq!(
        parse_info(info).unwrap_err(),
        MetainfoError::InvalidUtf8("name")
    );

    let data = torrent_with(dict([
        ("announce", bytes(b"\xc3")),
        ("info", Value::Dict(single_info())),
    ]));
    assert_eq!(
        Metainfo::from_bytes(&data).unwrap_err(),
        MetainfoError::InvalidUtf8("announce")
    );

    let data = torrent_with(dict([
        ("announce-list", list([list([bytes(b"\xff")])])),
        ("info", Value::Dict(single_info())),
    ]));
    assert_eq!(
        Metainfo::from_bytes(&data).unwrap_err(),
        MetainfoError::InvalidUtf8("announce-list")
    );
}

// Numbers

#[test]
fn rejects_zero_or_negative_piece_length() {
    for length in [0, -1, i64::MIN] {
        assert_eq!(
            parse_info(with(single_info(), "piece length", int(length))).unwrap_err(),
            MetainfoError::InvalidPieceLength,
            "{length}"
        );
    }
}

#[test]
fn rejects_pieces_not_a_multiple_of_20() {
    for len in [1, 19, 21, 59] {
        let info = with(single_info(), "pieces", bytes(&vec![0; len]));
        assert_eq!(
            parse_info(info).unwrap_err(),
            MetainfoError::PiecesNotMultipleOf20 { len },
            "{len}"
        );
    }
}

#[test]
fn rejects_negative_file_lengths() {
    assert_eq!(
        parse_info(with(single_info(), "length", int(-1))).unwrap_err(),
        MetainfoError::InvalidLength("length")
    );
    let info = multi_with_files(list([file(&["a"], -5)]));
    assert_eq!(
        parse_info(info).unwrap_err(),
        MetainfoError::InvalidLength("length")
    );
}

#[test]
fn rejects_total_length_overflow() {
    let info = multi_with_files(list([
        file(&["a"], i64::MAX),
        file(&["b"], i64::MAX),
        file(&["c"], i64::MAX),
    ]));
    assert_eq!(parse_info(info).unwrap_err(), MetainfoError::LengthOverflow);
}

// Multi-file structure

#[test]
fn rejects_an_empty_files_list() {
    assert_eq!(
        parse_info(multi_with_files(list([]))).unwrap_err(),
        MetainfoError::NoFiles
    );
}

#[test]
fn rejects_file_entries_that_are_not_dicts() {
    assert_eq!(
        parse_info(multi_with_files(list([text("a")]))).unwrap_err(),
        MetainfoError::WrongType("files")
    );
}

#[test]
fn rejects_file_entries_missing_fields() {
    let no_path = Value::Dict(dict([("length", int(15_000))]));
    assert_eq!(
        parse_info(multi_with_files(list([no_path]))).unwrap_err(),
        MetainfoError::MissingField("path")
    );

    let no_length = Value::Dict(dict([("path", list([text("a")]))]));
    assert_eq!(
        parse_info(multi_with_files(list([no_length]))).unwrap_err(),
        MetainfoError::MissingField("length")
    );
}

#[test]
fn rejects_paths_with_the_wrong_type() {
    let cases = [
        Value::Dict(dict([("length", int(1)), ("path", text("a/b"))])),
        Value::Dict(dict([("length", int(1)), ("path", list([int(1)]))])),
    ];
    for entry in cases {
        assert_eq!(
            parse_info(multi_with_files(list([entry.clone()]))).unwrap_err(),
            MetainfoError::WrongType("path"),
            "{entry:?}"
        );
    }
}

#[test]
fn rejects_non_utf8_path_components() {
    let entry = Value::Dict(dict([
        ("length", int(15_000)),
        ("path", list([bytes(b"\xfe\xff")])),
    ]));
    assert_eq!(
        parse_info(multi_with_files(list([entry]))).unwrap_err(),
        MetainfoError::InvalidUtf8("path")
    );
}

// Path safety

const UNSAFE_COMPONENTS: [&str; 10] = [
    "",
    ".",
    "..",
    "a/b",
    "/etc",
    "a\\b",
    "C:",
    "file:stream",
    "nul\0",
    "\\",
];

#[test]
fn rejects_unsafe_names() {
    for name in UNSAFE_COMPONENTS {
        assert_eq!(
            parse_info(with(single_info(), "name", text(name))).unwrap_err(),
            MetainfoError::UnsafePath,
            "{name:?}"
        );
    }
}

#[test]
fn rejects_unsafe_path_components() {
    for component in UNSAFE_COMPONENTS {
        let info = multi_with_files(list([file(&["ok", component], 15_000)]));
        assert_eq!(
            parse_info(info).unwrap_err(),
            MetainfoError::UnsafePath,
            "{component:?}"
        );
    }
}

#[test]
fn rejects_an_empty_path() {
    let info = multi_with_files(list([file(&[], 15_000)]));
    assert_eq!(parse_info(info).unwrap_err(), MetainfoError::UnsafePath);
}

#[test]
fn rejects_path_traversal_attempts() {
    for path in [
        ["..", "..", "etc", "passwd"].as_slice(),
        &["a", "..", "..", "b"],
        &["..\\..\\windows"],
        &["C:", "Windows", "system32"],
    ] {
        let info = multi_with_files(list([file(path, 15_000)]));
        assert_eq!(
            parse_info(info).unwrap_err(),
            MetainfoError::UnsafePath,
            "{path:?}"
        );
    }
}

#[test]
fn allows_dots_and_spaces_inside_names() {
    let info = multi_with_files(list([file(&["...", ".hidden", "a b.c"], 15_000)]));
    assert_eq!(
        parse_info(info).unwrap().info().files()[0].path(),
        ["...", ".hidden", "a b.c"]
    );
}

// Oversized input

#[test]
fn parses_many_files() {
    let count = 10_000;
    let files = list((0..count).map(|i| file(&["dir", &format!("{i}.bin")], 1)));
    let info = with(
        with(multi_with_files(files), "piece length", int(16_384)),
        "pieces",
        pieces(1),
    );
    assert_eq!(parse_info(info).unwrap().info().files().len(), count);
}

#[test]
fn parses_many_pieces() {
    let count: i64 = 100_000;
    let info = with(
        with(
            with(single_info(), "length", int(count * 16_384)),
            "piece length",
            int(16_384),
        ),
        "pieces",
        pieces(100_000),
    );
    assert_eq!(parse_info(info).unwrap().info().pieces().len(), 100_000);
}

#[test]
fn rejects_deeply_nested_paths_without_panicking() {
    let deep = (0..200).fold(int(0), |inner, _| list([inner]));
    let entry = Value::Dict(dict([("length", int(15_000)), ("path", deep)]));
    let data = torrent(multi_with_files(list([entry])));
    assert!(matches!(
        Metainfo::from_bytes(&data),
        Err(MetainfoError::Bencode(DecodeError::TooDeep { .. }))
    ));
}
