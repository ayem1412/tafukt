use super::Value;

/// Encodes `value` as bencode.
///
/// Dictionary keys come out in sorted byte order, so equal values always encode to the
/// same bytes.
pub(crate) fn encode(value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    encode_into(value, &mut out);
    out
}

/// Appends the encoding of `value` to `out`.
fn encode_into(value: &Value, out: &mut Vec<u8>) {
    match value {
        Value::Int(n) => {
            out.push(b'i');
            if *n < 0 {
                out.push(b'-');
            }
            push_decimal(n.unsigned_abs(), out);
            out.push(b'e');
        }
        Value::Bytes(bytes) => encode_bytes(bytes, out),
        Value::List(items) => {
            out.push(b'l');
            for item in items {
                encode_into(item, out);
            }
            out.push(b'e');
        }
        Value::Dict(dict) => {
            out.push(b'd');
            for (key, value) in dict {
                encode_bytes(key, out);
                encode_into(value, out);
            }
            out.push(b'e');
        }
    }
}

/// Appends `bytes` to `out` as a length-prefixed byte string such as `4:spam`.
fn encode_bytes(bytes: &[u8], out: &mut Vec<u8>) {
    push_decimal(bytes.len() as u64, out);
    out.push(b':');
    out.extend_from_slice(bytes);
}

/// Appends the decimal digits of `n` to `out` without allocating.
///
/// Digits are produced last-first, so they are written right to left into a stack
/// buffer sized for the longest `u64`, then copied out in one go.
fn push_decimal(mut n: u64, out: &mut Vec<u8>) {
    let mut buf = [0u8; 20];
    let mut start = buf.len();

    loop {
        start -= 1;
        if let Some(slot) = buf.get_mut(start) {
            *slot = b'0' + (n % 10) as u8;
        }
        n /= 10;
        if n == 0 {
            break;
        }
    }

    out.extend_from_slice(buf.get(start..).unwrap_or_default());
}
