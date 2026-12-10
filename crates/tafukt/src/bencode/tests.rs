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
