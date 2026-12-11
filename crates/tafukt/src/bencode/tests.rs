use super::{DecodeError::*, Value, decode};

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
