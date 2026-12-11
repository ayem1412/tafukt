use super::{DecodeError, Value};

/// The deepest nesting of lists and dictionaries the decoder accepts.
///
/// Each level of nesting costs a recursive call, so without a limit a hostile input
/// such as `llll...` could overflow the stack.
const MAX_DEPTH: usize = 128;

/// The result of every decoding step.
type DecoderResult<T> = Result<T, DecodeError>;

/// Decodes a single bencode value that spans the whole of `data`.
///
/// # Errors
///
/// Returns a [`DecodeError`] if `data` is not valid bencode or has bytes left over after the value.
pub(crate) fn decode(data: &[u8]) -> DecoderResult<Value> {
    let mut decoder = Decoder::new(data);
    let value = decoder.decode_value()?;

    if decoder.pos != data.len() {
        return Err(DecodeError::TrailingData { pos: decoder.pos });
    }

    Ok(value)
}

/// Finds `key` in the top-level dictionary of `data` and returns its value's raw bytes.
///
/// The returned slice is exactly the bytes of the value as they appear in `data`, without
/// decoding or re-encoding, which is what the info-hash of a torrent is computed from.
/// Values before the match are validated as they are skipped; the scan stops at the match,
/// so anything after it is not checked.
///
/// Returns `Ok(None)` if the dictionary has no such key.
///
/// # Errors
///
/// Returns a [`DecodeError`] if `data` does not start with a dictionary, or if the
/// dictionary is malformed up to and including the matching value.
pub(crate) fn find_raw<'a>(data: &'a [u8], key: &[u8]) -> DecoderResult<Option<&'a [u8]>> {
    let mut decoder = Decoder::new(data);
    decoder.expect(b'd')?;
    decoder.enter_nested(0)?;

    let mut prev_key = None;
    while decoder.peek()? != b'e' {
        let found = decoder.next_dict_key(&mut prev_key)?;
        let value_start = decoder.pos;
        decoder.skip_value()?;

        if found == key {
            return Ok(data.get(value_start..decoder.pos));
        }
    }

    Ok(None)
}

/// A forward-only cursor over bencoded input.
struct Decoder<'a> {
    /// The input being decoded.
    data: &'a [u8],
    /// Offset of the next byte to read.
    pos: usize,
    /// How many lists and dictionaries are currently open.
    depth: usize,
}

impl<'a> Decoder<'a> {
    /// Creates a decoder positioned at the start of `data`.
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            depth: 0,
        }
    }

    /// Returns the next byte without consuming it.
    fn peek(&self) -> DecoderResult<u8> {
        self.data
            .get(self.pos)
            .copied()
            .ok_or(DecodeError::UnexpectedEof { pos: self.pos })
    }

    /// Consumes and returns the next byte.
    fn bump(&mut self) -> DecoderResult<u8> {
        let byte = self.peek()?;
        self.pos += 1;
        Ok(byte)
    }

    /// Consumes the next byte, failing if it is not `expected`.
    fn expect(&mut self, expected: u8) -> DecoderResult<()> {
        let pos = self.pos;
        let found = self.bump()?;
        if found == expected {
            Ok(())
        } else {
            Err(DecodeError::UnexpectedByte {
                pos,
                expected,
                found,
            })
        }
    }

    /// Consumes the next `len` bytes and returns them as a slice of the input.
    ///
    /// Returns `None` without moving the cursor if fewer than `len` bytes remain.
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(len)?;
        let slice = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }

    /// Opens one level of list or dictionary nesting.
    ///
    /// `start` is the offset of the opening byte, reported if the limit is hit.
    fn enter_nested(&mut self, start: usize) -> DecoderResult<()> {
        if self.depth >= MAX_DEPTH {
            return Err(DecodeError::TooDeep {
                pos: start,
                limit: MAX_DEPTH,
            });
        }
        self.depth += 1;
        Ok(())
    }

    /// Closes the level of nesting opened by the matching [`Self::enter_nested`].
    fn leave_nested(&mut self) {
        self.depth -= 1;
    }

    /// Decodes the value starting at the current position, dispatching on its first byte.
    fn decode_value(&mut self) -> DecoderResult<Value> {
        match self.peek()? {
            b'i' => self.decode_int(),
            b'0'..=b'9' => self.decode_bytes(),
            b'l' => self.decode_list(),
            b'd' => self.decode_dict(),
            found => Err(DecodeError::UnknownType {
                pos: self.pos,
                found,
            }),
        }
    }

    /// Decodes a byte string such as `4:spam` into an owned [`Value::Bytes`].
    fn decode_bytes(&mut self) -> DecoderResult<Value> {
        let bytes = self.decode_byte_string()?;
        Ok(Value::Bytes(bytes.to_vec()))
    }

    /// Reads a byte string such as `4:spam` and returns its contents as a slice of the input.
    ///
    /// The length is checked against the remaining input before anything is allocated,
    /// so a huge declared length fails fast instead of reserving memory.
    fn decode_byte_string(&mut self) -> DecoderResult<&'a [u8]> {
        let start = self.pos;
        let len = self.decode_digits(b':')?;
        let remaining = self.data.len().saturating_sub(self.pos);

        usize::try_from(len)
            .ok()
            .and_then(|len| self.take(len))
            .ok_or(DecodeError::LengthOutOfBounds {
                pos: start,
                len,
                remaining,
            })
    }

    /// Decodes a list such as `li1e4:spame`.
    ///
    /// Nested lists and dictionaries count towards [`MAX_DEPTH`].
    fn decode_list(&mut self) -> DecoderResult<Value> {
        let start = self.pos;
        self.expect(b'l')?;
        self.enter_nested(start)?;

        let mut items = Vec::new();
        while self.peek()? != b'e' {
            items.push(self.decode_value()?);
        }
        self.pos += 1;

        self.leave_nested();
        Ok(Value::List(items))
    }

    /// Decodes a dictionary such as `d3:bar4:spam3:fooi42ee`.
    ///
    /// Keys must be byte strings in strictly increasing byte order, so duplicates are
    /// rejected too. Because they arrive sorted, entries are collected first and the map
    /// is built in one pass instead of searching the tree for every insert. Nested lists
    /// and dictionaries count towards [`MAX_DEPTH`].
    fn decode_dict(&mut self) -> DecoderResult<Value> {
        let start = self.pos;
        self.expect(b'd')?;
        self.enter_nested(start)?;

        let mut entries = Vec::new();
        let mut prev_key = None;

        while self.peek()? != b'e' {
            let key = self.next_dict_key(&mut prev_key)?;
            let value = self.decode_value()?;
            entries.push((key.to_vec(), value));
        }
        self.pos += 1;

        self.leave_nested();
        Ok(Value::Dict(entries.into_iter().collect()))
    }

    /// Reads the next dictionary key and checks it against the previous one.
    ///
    /// Keys must be byte strings, each strictly greater than the one before it, which also
    /// rules out duplicates. On success `prev_key` is updated to the key just read.
    fn next_dict_key(&mut self, prev_key: &mut Option<&'a [u8]>) -> DecoderResult<&'a [u8]> {
        let key_pos = self.pos;
        if !self.peek()?.is_ascii_digit() {
            return Err(DecodeError::InvalidDictKey { pos: key_pos });
        }

        let key = self.decode_byte_string()?;
        if prev_key.is_some_and(|prev| key <= prev) {
            return Err(DecodeError::UnsortedDictKey { pos: key_pos });
        }

        *prev_key = Some(key);
        Ok(key)
    }

    /// Moves past the value at the current position without building it.
    ///
    /// Applies the same checks as [`Self::decode_value`], including [`MAX_DEPTH`], but allocates nothing.
    fn skip_value(&mut self) -> DecoderResult<()> {
        match self.peek()? {
            b'i' => self.decode_int().map(drop),
            b'0'..=b'9' => self.decode_byte_string().map(drop),
            b'l' => self.skip_list(),
            b'd' => self.skip_dict(),
            found => Err(DecodeError::UnknownType {
                pos: self.pos,
                found,
            }),
        }
    }

    /// Moves past a list, skipping each of its items.
    fn skip_list(&mut self) -> DecoderResult<()> {
        let start = self.pos;
        self.expect(b'l')?;
        self.enter_nested(start)?;

        while self.peek()? != b'e' {
            self.skip_value()?;
        }
        self.pos += 1;

        self.leave_nested();
        Ok(())
    }

    /// Moves past a dictionary, checking its keys and skipping its values.
    fn skip_dict(&mut self) -> DecoderResult<()> {
        let start = self.pos;
        self.expect(b'd')?;
        self.enter_nested(start)?;

        let mut prev_key = None;
        while self.peek()? != b'e' {
            self.next_dict_key(&mut prev_key)?;
            self.skip_value()?;
        }
        self.pos += 1;

        self.leave_nested();
        Ok(())
    }

    /// Decodes an integer such as `i42e` or `i-7e`.
    ///
    /// Negative values are computed as `0 - magnitude` so that `i64::MIN` can be represented.
    fn decode_int(&mut self) -> DecoderResult<Value> {
        let start = self.pos;
        self.expect(b'i')?;

        let negative = self.peek()? == b'-';
        if negative {
            self.pos += 1;
        }

        let digits_start = self.pos;
        let magnitude = self.decode_digits(b'e')?;

        let value = if negative {
            if magnitude == 0 {
                return Err(DecodeError::NegativeZero { pos: start });
            }
            0i64.checked_sub_unsigned(magnitude)
        } else {
            i64::try_from(magnitude).ok()
        };

        value
            .map(Value::Int)
            .ok_or(DecodeError::NumberOverflow { pos: digits_start })
    }

    /// Reads decimal digits up to and including `terminator` and returns their value.
    ///
    /// Shared by integers (terminated by `e`) and byte-string lengths (terminated by `:`).
    fn decode_digits(&mut self, terminator: u8) -> DecoderResult<u64> {
        let start = self.pos;
        let mut n: u64 = 0;
        let mut count = 0usize;
        let mut leading_zero = false;

        loop {
            let pos = self.pos;
            let byte = self.bump()?;
            if byte == terminator {
                break;
            }

            let digit = match byte {
                b'0'..=b'9' => u64::from(byte - b'0'),
                found => return Err(DecodeError::InvalidDigit { pos, found }),
            };

            if count == 0 {
                leading_zero = digit == 0;
            }

            n = n
                .checked_mul(10)
                .and_then(|n| n.checked_add(digit))
                .ok_or(DecodeError::NumberOverflow { pos: start })?;

            count += 1;
        }

        if count == 0 {
            return Err(DecodeError::EmptyNumber { pos: start });
        }

        if leading_zero && count > 1 {
            return Err(DecodeError::LeadingZero { pos: start });
        }

        Ok(n)
    }
}
