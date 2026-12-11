use super::{DecodeError::*, Value, decode, encode, find_raw};

fn d(s: &str) -> Result<Value, super::DecodeError> {
    decode(s.as_bytes())
}

#[test]
fn int_positive() {
    assert_eq!(d("i42e"), Ok(Value::Int(42)));
}
#[test]
fn int_zero() {
    assert_eq!(d("i0e"), Ok(Value::Int(0)));
}
#[test]
fn int_negative() {
    assert_eq!(d("i-7e"), Ok(Value::Int(-7)));
}
#[test]
fn int_max() {
    assert_eq!(d(&format!("i{}e", i64::MAX)), Ok(Value::Int(i64::MAX)));
}
#[test]
fn int_min() {
    assert_eq!(d(&format!("i{}e", i64::MIN)), Ok(Value::Int(i64::MIN)));
}

#[test]
fn int_overflow_positive() {
    assert_eq!(
        d(&format!("i{}e", i64::MAX as u64 + 1)),
        Err(NumberOverflow { pos: 1 })
    );
}
#[test]
fn int_overflow_negative() {
    assert_eq!(
        d(&format!("i-{}e", i64::MAX as u64 + 2)),
        Err(NumberOverflow { pos: 2 })
    );
}
#[test]
fn int_overflow_u64() {
    assert_eq!(d("i99999999999999999999e"), Err(NumberOverflow { pos: 1 }));
}

#[test]
fn int_empty() {
    assert_eq!(d("ie"), Err(EmptyNumber { pos: 1 }));
}
#[test]
fn int_only_minus() {
    assert_eq!(d("i-e"), Err(EmptyNumber { pos: 2 }));
}
#[test]
fn int_leading_zero() {
    assert_eq!(d("i03e"), Err(LeadingZero { pos: 1 }));
}
#[test]
fn int_negative_leading_zero() {
    assert_eq!(d("i-03e"), Err(LeadingZero { pos: 2 }));
}
#[test]
fn int_negative_zero() {
    assert_eq!(d("i-0e"), Err(NegativeZero { pos: 0 }));
}
#[test]
fn int_bad_digit() {
    assert_eq!(
        d("i4xe"),
        Err(InvalidDigit {
            pos: 2,
            found: b'x'
        })
    );
}
#[test]
fn int_double_minus() {
    assert_eq!(
        d("i--1e"),
        Err(InvalidDigit {
            pos: 2,
            found: b'-'
        })
    );
}
#[test]
fn int_unterminated() {
    assert_eq!(d("i42"), Err(UnexpectedEof { pos: 3 }));
}

#[test]
fn empty_input() {
    assert_eq!(d(""), Err(UnexpectedEof { pos: 0 }));
}
#[test]
fn unknown_type() {
    assert_eq!(
        d("x"),
        Err(UnknownType {
            pos: 0,
            found: b'x'
        })
    );
}
#[test]
fn trailing_data() {
    assert_eq!(d("i1ei2e"), Err(TrailingData { pos: 3 }));
}

fn bytes(b: &[u8]) -> Value {
    Value::Bytes(b.to_vec())
}
#[test]
fn bytes_simple() {
    assert_eq!(d("4:spam"), Ok(bytes(b"spam")));
}
#[test]
fn bytes_empty() {
    assert_eq!(d("0:"), Ok(bytes(b"")));
}
#[test]
fn bytes_multi_digit_length() {
    let s = format!("10:{}", "a".repeat(10));
    assert_eq!(d(&s), Ok(bytes(&[b'a'; 10])));
}
#[test]
fn bytes_binary() {
    assert_eq!(decode(b"3:\x00\xff:"), Ok(bytes(b"\x00\xff:")));
}
#[test]
fn bytes_contains_bencode_chars() {
    assert_eq!(d("5:i1e:e"), Ok(bytes(b"i1e:e")));
}
#[test]
fn bytes_too_short() {
    assert_eq!(
        d("5:abc"),
        Err(LengthOutOfBounds {
            pos: 0,
            len: 5,
            remaining: 3
        })
    );
}
#[test]
fn bytes_no_payload() {
    assert_eq!(
        d("1:"),
        Err(LengthOutOfBounds {
            pos: 0,
            len: 1,
            remaining: 0
        })
    );
}
#[test]
fn bytes_huge_length() {
    assert_eq!(
        d(&format!("{}:abc", u64::MAX)),
        Err(LengthOutOfBounds {
            pos: 0,
            len: u64::MAX,
            remaining: 3
        })
    );
}
#[test]
fn bytes_length_overflow() {
    assert_eq!(d("99999999999999999999:a"), Err(NumberOverflow { pos: 0 }));
}
#[test]
fn bytes_leading_zero() {
    assert_eq!(d("03:abc"), Err(LeadingZero { pos: 0 }));
}
#[test]
fn bytes_zero_leading_zero() {
    assert_eq!(d("00:"), Err(LeadingZero { pos: 0 }));
}
#[test]
fn bytes_missing_colon() {
    assert_eq!(d("4"), Err(UnexpectedEof { pos: 1 }));
}
#[test]
fn bytes_bad_length_digit() {
    assert_eq!(
        d("4x:spam"),
        Err(InvalidDigit {
            pos: 1,
            found: b'x'
        })
    );
}
#[test]
fn bytes_negative_length() {
    assert_eq!(
        d("-1:a"),
        Err(UnknownType {
            pos: 0,
            found: b'-'
        })
    );
}
#[test]
fn bytes_trailing_data() {
    assert_eq!(d("2:abc"), Err(TrailingData { pos: 4 }));
}

fn nested(depth: usize) -> String {
    format!("{}{}", "l".repeat(depth), "e".repeat(depth))
}
#[test]
fn list_empty() {
    assert_eq!(d("le"), Ok(Value::List(vec![])));
}
#[test]
fn list_single() {
    assert_eq!(d("li1ee"), Ok(Value::List(vec![Value::Int(1)])));
}
#[test]
fn list_mixed() {
    assert_eq!(
        d("l4:spami42ee"),
        Ok(Value::List(vec![bytes(b"spam"), Value::Int(42)]))
    );
}
#[test]
fn list_nested() {
    assert_eq!(d("llee"), Ok(Value::List(vec![Value::List(vec![])])));
}
#[test]
fn list_nested_with_siblings() {
    assert_eq!(
        d("lli1eei2ee"),
        Ok(Value::List(vec![
            Value::List(vec![Value::Int(1)]),
            Value::Int(2)
        ]))
    );
}
#[test]
fn list_contains_e_bytes() {
    assert_eq!(d("l1:ee"), Ok(Value::List(vec![bytes(b"e")])));
}
#[test]
fn list_unterminated_empty() {
    assert_eq!(d("l"), Err(UnexpectedEof { pos: 1 }));
}
#[test]
fn list_unterminated_after_item() {
    assert_eq!(d("li1e"), Err(UnexpectedEof { pos: 4 }));
}
#[test]
fn list_unterminated_nested() {
    assert_eq!(d("lle"), Err(UnexpectedEof { pos: 3 }));
}
#[test]
fn list_bad_item() {
    assert_eq!(
        d("lxe"),
        Err(UnknownType {
            pos: 1,
            found: b'x'
        })
    );
}
#[test]
fn list_error_inside_item() {
    assert_eq!(d("li-0ee"), Err(NegativeZero { pos: 1 }));
}
#[test]
fn list_trailing_data() {
    assert_eq!(d("lee"), Err(TrailingData { pos: 2 }));
}
#[test]
fn list_stray_end() {
    assert_eq!(
        d("e"),
        Err(UnknownType {
            pos: 0,
            found: b'e'
        })
    );
}
#[test]
fn list_max_depth_ok() {
    assert!(d(&nested(128)).is_ok());
}
#[test]
fn list_too_deep() {
    assert_eq!(
        d(&nested(129)),
        Err(TooDeep {
            pos: 128,
            limit: 128
        })
    );
}
#[test]
fn list_hostile_depth() {
    assert_eq!(
        d(&"l".repeat(1_000_000)),
        Err(TooDeep {
            pos: 128,
            limit: 128
        })
    );
}
#[test]
fn list_depth_resets_between_siblings() {
    let s = format!("l{}{}e", nested(127), nested(127));
    assert!(d(&s).is_ok());
}

fn dict(entries: Vec<(&[u8], Value)>) -> Value {
    Value::Dict(entries.into_iter().map(|(k, v)| (k.to_vec(), v)).collect())
}
fn nested_dicts(depth: usize) -> String {
    format!("{}{}", "d1:a".repeat(depth.saturating_sub(1)), "de")
        + &"e".repeat(depth.saturating_sub(1))
}
#[test]
fn dict_empty() {
    assert_eq!(d("de"), Ok(dict(vec![])));
}
#[test]
fn dict_two_entries() {
    assert_eq!(
        d("d3:bar4:spam3:fooi42ee"),
        Ok(dict(vec![
            (b"bar", bytes(b"spam")),
            (b"foo", Value::Int(42))
        ]))
    );
}
#[test]
fn dict_empty_key() {
    assert_eq!(d("d0:i1ee"), Ok(dict(vec![(b"", Value::Int(1))])));
}
#[test]
fn dict_nested() {
    assert_eq!(
        d("d1:ad1:bi1eee"),
        Ok(dict(vec![(b"a", dict(vec![(b"b", Value::Int(1))]))]))
    );
}
#[test]
fn dict_list_value() {
    assert_eq!(
        d("d1:ali1eee"),
        Ok(dict(vec![(b"a", Value::List(vec![Value::Int(1)]))]))
    );
}
#[test]
fn dict_in_list() {
    assert_eq!(d("ldee"), Ok(Value::List(vec![dict(vec![])])));
}
#[test]
fn dict_key_prefix_sorts_first() {
    assert_eq!(
        d("d1:ai1e2:aai2ee"),
        Ok(dict(vec![(b"a", Value::Int(1)), (b"aa", Value::Int(2))]))
    );
}
#[test]
fn dict_keys_compare_as_raw_bytes() {
    assert_eq!(
        decode(b"d1:Zi1e1:ai2e1:\xffi3ee"),
        Ok(dict(vec![
            (b"Z", Value::Int(1)),
            (b"a", Value::Int(2)),
            (b"\xff", Value::Int(3))
        ]))
    );
}
#[test]
fn dict_unsorted_keys() {
    assert_eq!(d("d3:fooi1e3:bari2ee"), Err(UnsortedDictKey { pos: 9 }));
}
#[test]
fn dict_duplicate_keys() {
    assert_eq!(d("d1:ai1e1:ai2ee"), Err(UnsortedDictKey { pos: 7 }));
}
#[test]
fn dict_int_key() {
    assert_eq!(d("di1ei2ee"), Err(InvalidDictKey { pos: 1 }));
}
#[test]
fn dict_list_key() {
    assert_eq!(d("dlei1ee"), Err(InvalidDictKey { pos: 1 }));
}
#[test]
fn dict_missing_value() {
    assert_eq!(
        d("d1:ae"),
        Err(UnknownType {
            pos: 4,
            found: b'e'
        })
    );
}
#[test]
fn dict_unterminated_empty() {
    assert_eq!(d("d"), Err(UnexpectedEof { pos: 1 }));
}
#[test]
fn dict_unterminated_after_key() {
    assert_eq!(d("d1:a"), Err(UnexpectedEof { pos: 4 }));
}
#[test]
fn dict_unterminated_after_value() {
    assert_eq!(d("d1:ai1e"), Err(UnexpectedEof { pos: 7 }));
}
#[test]
fn dict_key_too_long() {
    assert_eq!(
        d("d9:ai1ee"),
        Err(LengthOutOfBounds {
            pos: 1,
            len: 9,
            remaining: 5
        })
    );
}
#[test]
fn dict_trailing_data() {
    assert_eq!(d("dee"), Err(TrailingData { pos: 2 }));
}
#[test]
fn dict_max_depth_ok() {
    assert!(d(&nested_dicts(128)).is_ok());
}
#[test]
fn dict_too_deep() {
    assert_eq!(
        d(&nested_dicts(129)),
        Err(TooDeep {
            pos: 128 * 4,
            limit: 128
        })
    );
}
#[test]
fn mixed_too_deep() {
    let s = format!("{}{}", "ld1:a".repeat(65), "e".repeat(130));
    assert_eq!(
        d(&s),
        Err(TooDeep {
            pos: 64 * 5,
            limit: 128
        })
    );
}
#[test]
fn dict_hostile_depth() {
    assert_eq!(
        d(&"d1:a".repeat(1_000_000)),
        Err(TooDeep {
            pos: 128 * 4,
            limit: 128
        })
    );
}

fn roundtrip(input: &[u8]) {
    let value = decode(input);
    assert!(value.is_ok(), "{input:?} did not decode: {value:?}");
    if let Ok(value) = value {
        assert_eq!(encode(&value), input);
    }
}
#[test]
fn encode_int() {
    assert_eq!(encode(&Value::Int(42)), b"i42e");
    assert_eq!(encode(&Value::Int(0)), b"i0e");
    assert_eq!(encode(&Value::Int(-7)), b"i-7e");
}
#[test]
fn encode_int_extremes() {
    assert_eq!(
        encode(&Value::Int(i64::MIN)),
        format!("i{}e", i64::MIN).as_bytes()
    );
    assert_eq!(
        encode(&Value::Int(i64::MAX)),
        format!("i{}e", i64::MAX).as_bytes()
    );
}
#[test]
fn encode_bytes() {
    assert_eq!(encode(&bytes(b"spam")), b"4:spam");
    assert_eq!(encode(&bytes(b"")), b"0:");
    assert_eq!(encode(&bytes(b"\x00\xff:e")), b"4:\x00\xff:e");
}
#[test]
fn encode_long_bytes() {
    let long = vec![b'x'; 1234];
    let mut expected = b"1234:".to_vec();
    expected.extend_from_slice(&long);
    assert_eq!(encode(&Value::Bytes(long)), expected);
}
#[test]
fn encode_list() {
    assert_eq!(encode(&Value::List(vec![])), b"le");
    assert_eq!(
        encode(&Value::List(vec![bytes(b"spam"), Value::Int(42)])),
        b"l4:spami42ee"
    );
}
#[test]
fn encode_dict() {
    assert_eq!(encode(&dict(vec![])), b"de");
    assert_eq!(
        encode(&dict(vec![
            (b"bar", bytes(b"spam")),
            (b"foo", Value::Int(42))
        ])),
        b"d3:bar4:spam3:fooi42ee"
    );
}
#[test]
fn encode_dict_sorts_keys() {
    assert_eq!(
        encode(&dict(vec![
            (b"\xff", Value::Int(3)),
            (b"a", Value::Int(2)),
            (b"Z", Value::Int(1))
        ])),
        b"d1:Zi1e1:ai2e1:\xffi3ee"
    );
}
#[test]
fn encode_nested() {
    assert_eq!(
        encode(&dict(vec![(
            b"a",
            Value::List(vec![dict(vec![(b"b", Value::Int(1))]), Value::List(vec![])])
        )])),
        b"d1:ald1:bi1eeleee"
    );
}
#[test]
fn roundtrip_valid_inputs() {
    for input in [
        &b"i0e"[..],
        b"i-9223372036854775808e",
        b"0:",
        b"4:spam",
        b"le",
        b"de",
        b"l4:spami42ee",
        b"d3:bar4:spam3:fooi42ee",
        b"d1:ad1:bi1eee",
        b"lli1eei2ee",
        b"d4:infod6:lengthi1024e4:name8:file.isoee",
    ] {
        roundtrip(input);
    }
}
#[test]
fn roundtrip_deep_nesting() {
    roundtrip(nested(128).as_bytes());
    roundtrip(nested_dicts(128).as_bytes());
}
#[test]
fn roundtrip_value() {
    let value = dict(vec![
        (b"announce", bytes(b"http://tracker.example/announce")),
        (
            b"list",
            Value::List(vec![Value::Int(-1), bytes(b""), dict(vec![])]),
        ),
    ]);
    assert_eq!(decode(&encode(&value)), Ok(value));
}
#[test]
fn encode_int_digit_boundaries() {
    for n in [
        1,
        9,
        10,
        99,
        100,
        305,
        1_000_000_007,
        i64::MAX - 1,
        -1,
        -9,
        -10,
        -305,
        i64::MIN + 1,
    ] {
        assert_eq!(encode(&Value::Int(n)), format!("i{n}e").as_bytes());
    }
}
#[test]
fn encode_int_powers_of_ten() {
    let mut n: i64 = 1;
    while let Some(next) = n.checked_mul(10) {
        assert_eq!(encode(&Value::Int(n)), format!("i{n}e").as_bytes());
        assert_eq!(
            encode(&Value::Int(n - 1)),
            format!("i{}e", n - 1).as_bytes()
        );
        assert_eq!(encode(&Value::Int(-n)), format!("i{}e", -n).as_bytes());
        n = next;
    }
}
#[test]
fn encode_length_boundaries() {
    for len in [9, 10, 99, 100, 1000] {
        let value = Value::Bytes(vec![b'x'; len]);
        let encoded = encode(&value);
        assert!(encoded.starts_with(format!("{len}:").as_bytes()));
        assert_eq!(decode(&encoded), Ok(value));
    }
}
#[test]
fn roundtrip_many_integers() {
    let mut n: u64 = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..10_000 {
        n ^= n << 13;
        n ^= n >> 7;
        n ^= n << 17;
        let value = Value::Int(n.cast_signed());
        assert_eq!(decode(&encode(&value)), Ok(value));
    }
}
#[test]
fn dict_many_keys() {
    let mut input = b"d".to_vec();
    let mut expected = Vec::new();
    for i in 0..500_i64 {
        let key = format!("k{i:04}");
        input.extend_from_slice(format!("5:{key}i{i}e").as_bytes());
        expected.push((key.into_bytes(), Value::Int(i)));
    }
    input.push(b'e');
    let expected = Value::Dict(expected.into_iter().collect());
    assert_eq!(decode(&input), Ok(expected.clone()));
    assert_eq!(encode(&expected), input);
}
#[test]
fn dict_unsorted_late_key() {
    let mut input = b"d".to_vec();
    for i in 0..300 {
        input.extend_from_slice(format!("5:k{i:04}i0e").as_bytes());
    }
    let pos = input.len();
    input.extend_from_slice(b"5:k0100i0ee");
    assert_eq!(decode(&input), Err(UnsortedDictKey { pos }));
}

fn raw<'a>(data: &'a str, key: &str) -> Result<Option<&'a [u8]>, super::DecodeError> {
    find_raw(data.as_bytes(), key.as_bytes())
}
#[test]
fn find_raw_info_dict() {
    assert_eq!(
        raw("d8:announce3:url4:infod6:lengthi5e4:name1:xee", "info"),
        Ok(Some(&b"d6:lengthi5e4:name1:xe"[..]))
    );
}
#[test]
fn find_raw_is_a_slice_of_the_input() {
    let data = b"d1:ai1e4:infod1:xi2eee";
    let found = find_raw(data, b"info");
    assert_eq!(found, Ok(data.get(13..21)));
}
#[test]
fn find_raw_matches_encoded_value() {
    let info = dict(vec![
        (b"length", Value::Int(1024)),
        (b"name", bytes(b"file.iso")),
        (b"piece length", Value::Int(262_144)),
        (b"pieces", Value::Bytes(vec![0xab; 40])),
    ]);
    let torrent = dict(vec![
        (b"announce", bytes(b"http://tracker.example/announce")),
        (b"comment", bytes(b"test")),
        (b"info", info.clone()),
    ]);
    let data = encode(&torrent);
    assert_eq!(find_raw(&data, b"info"), Ok(Some(&encode(&info)[..])));
}
#[test]
fn find_raw_value_types() {
    let data = "d1:ai42e1:b4:spam1:cli1ei2ee1:dd1:xi1eee";
    assert_eq!(raw(data, "a"), Ok(Some(&b"i42e"[..])));
    assert_eq!(raw(data, "b"), Ok(Some(&b"4:spam"[..])));
    assert_eq!(raw(data, "c"), Ok(Some(&b"li1ei2ee"[..])));
    assert_eq!(raw(data, "d"), Ok(Some(&b"d1:xi1ee"[..])));
}
#[test]
fn find_raw_skips_nested_values() {
    assert_eq!(raw("d1:ad1:bli1eee1:ci9ee", "c"), Ok(Some(&b"i9e"[..])));
}
#[test]
fn find_raw_missing_key() {
    assert_eq!(raw("d1:ai1e1:ci2ee", "b"), Ok(None));
    assert_eq!(raw("d1:ai1ee", "z"), Ok(None));
    assert_eq!(raw("de", "info"), Ok(None));
}
#[test]
fn find_raw_key_is_exact_not_prefix() {
    assert_eq!(raw("d4:infoi1ee", "inf"), Ok(None));
    assert_eq!(raw("d3:infi1ee", "info"), Ok(None));
}
#[test]
fn find_raw_empty_key() {
    assert_eq!(raw("d0:i7e1:ai1ee", ""), Ok(Some(&b"i7e"[..])));
}
#[test]
fn find_raw_ignores_nested_keys() {
    assert_eq!(raw("d1:ad4:infoi1eee", "info"), Ok(None));
}
#[test]
fn find_raw_stops_at_match() {
    assert_eq!(raw("d1:ai1e1:ai2ee", "a"), Ok(Some(&b"i1e"[..])));
    assert_eq!(raw("d1:ai1ex", "a"), Ok(Some(&b"i1e"[..])));
}
#[test]
fn find_raw_not_a_dict() {
    assert_eq!(
        raw("li1ee", "a"),
        Err(UnexpectedByte {
            pos: 0,
            expected: b'd',
            found: b'l'
        })
    );
    assert_eq!(
        raw("i1e", "a"),
        Err(UnexpectedByte {
            pos: 0,
            expected: b'd',
            found: b'i'
        })
    );
}
#[test]
fn find_raw_empty_input() {
    assert_eq!(raw("", "a"), Err(UnexpectedEof { pos: 0 }));
}
#[test]
fn find_raw_truncated() {
    assert_eq!(raw("d", "a"), Err(UnexpectedEof { pos: 1 }));
    assert_eq!(raw("d1:a", "a"), Err(UnexpectedEof { pos: 4 }));
    assert_eq!(raw("d1:ai1e", "b"), Err(UnexpectedEof { pos: 7 }));
    assert_eq!(raw("d1:ali1e", "a"), Err(UnexpectedEof { pos: 8 }));
}
#[test]
fn find_raw_invalid_key() {
    assert_eq!(raw("di1ei2ee", "a"), Err(InvalidDictKey { pos: 1 }));
}
#[test]
fn find_raw_unsorted_before_match() {
    assert_eq!(
        raw("d1:bi1e1:ai2e1:ci3ee", "c"),
        Err(UnsortedDictKey { pos: 7 })
    );
}
#[test]
fn find_raw_bad_value_before_match() {
    assert_eq!(raw("d1:ai-0e1:bi1ee", "b"), Err(NegativeZero { pos: 4 }));
    assert_eq!(
        raw("d1:ad1:bi1e1:ai2ee1:ci3ee", "c"),
        Err(UnsortedDictKey { pos: 11 })
    );
}
#[test]
fn find_raw_too_deep() {
    let data = format!("d1:a{}", "l".repeat(200));
    assert_eq!(
        raw(&data, "b"),
        Err(TooDeep {
            pos: 131,
            limit: 128
        })
    );
}
#[test]
fn find_raw_hostile_depth() {
    let data = format!("d1:a{}", "l".repeat(1_000_000));
    assert_eq!(
        raw(&data, "b"),
        Err(TooDeep {
            pos: 131,
            limit: 128
        })
    );
}
#[test]
fn find_raw_length_out_of_bounds() {
    assert_eq!(
        raw("d1:a9:abce", "a"),
        Err(LengthOutOfBounds {
            pos: 4,
            len: 9,
            remaining: 4
        })
    );
}
