use thiserror::Error;

/// An error encountered while decoding bencode.
///
/// Every variant carries `pos`, the byte offset in the input where the error was detected.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DecodeError {
    /// The input ended in the middle of a value.
    #[error("unexpected end of input at byte {pos}")]
    UnexpectedEof { pos: usize },

    /// A specific byte was required but a different one was found.
    #[error("expected byte {expected:#04x} at byte {pos}, found {found:#04x}")]
    UnexpectedByte { pos: usize, expected: u8, found: u8 },

    /// A value started with a byte that is not `i`, `l`, `d` or a digit.
    #[error("unknown value type {found:#04x} at byte {pos}, expected 'i', 'l', 'd' or a digit")]
    UnknownType { pos: usize, found: u8 },

    /// A number contained a non-digit byte.
    #[error("invalid digit {found:#04x} at byte {pos}")]
    InvalidDigit { pos: usize, found: u8 },

    /// A number had no digits, as in `ie` or `:`.
    #[error("empty number at byte {pos}")]
    EmptyNumber { pos: usize },

    /// A number other than `0` started with `0`.
    #[error("number at byte {pos} has a leading zero")]
    LeadingZero { pos: usize },

    /// The integer `i-0e`, which bencode forbids.
    #[error("negative zero at byte {pos}")]
    NegativeZero { pos: usize },

    /// A number does not fit in 64 bits.
    #[error("number at byte {pos} does not fit in 64 bits")]
    NumberOverflow { pos: usize },

    /// A byte string's declared length runs past the end of the input.
    #[error("byte string at byte {pos} claims {len} bytes but only {remaining} remain")]
    LengthOutOfBounds {
        pos: usize,
        len: u64,
        remaining: usize,
    },

    /// A dictionary key was not a byte string.
    #[error("dict key at byte {pos} is not a byte string")]
    InvalidDictKey { pos: usize },

    /// A dictionary key was not strictly greater than the previous one.
    #[error("dict key at byte {pos} is out of order or duplicated")]
    UnsortedDictKey { pos: usize },

    /// Bytes remained after the top-level value.
    #[error("trailing data after the top-level value, starting at byte {pos}")]
    TrailingData { pos: usize },

    /// Lists and dictionaries were nested deeper than allowed.
    #[error("nesting deeper than {limit} levels at byte {pos}")]
    TooDeep { pos: usize, limit: usize },
}
