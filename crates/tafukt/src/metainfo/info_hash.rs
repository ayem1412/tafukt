//! The SHA-1 hash that identifies a torrent.

use std::fmt;

use sha1::{Digest, Sha1};
use thiserror::Error;

/// An error returned when a string is not a valid hex info-hash.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParseInfoHashError {
    /// The string is not exactly 40 bytes long.
    #[error("info-hash must be 40 hex digits, found {found} bytes")]
    InvalidLength {
        /// Length of the string in bytes.
        found: usize,
    },

    /// The string contains a byte that is not a hex digit.
    #[error("invalid hex digit at byte {index}")]
    InvalidDigit {
        /// Byte offset of the invalid digit.
        index: usize,
    },
}

/// The 20-byte SHA-1 hash of a torrent's `info` dictionary.
///
/// Peers, trackers and the DHT use it to identify a torrent. It displays as 40 lowercase hex
/// digits.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InfoHash([u8; 20]);

impl InfoHash {
    /// Creates an info-hash from its raw bytes.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 20]) -> Self {
        Self(bytes)
    }

    /// Returns the raw bytes of the info-hash.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 20] {
        &self.0
    }

    /// Parses an info-hash from 40 hex digits, in upper or lower case.
    ///
    /// # Errors
    ///
    /// Returns [`ParseInfoHashError::InvalidLength`] if `hex` is not 40 bytes long, or
    /// [`ParseInfoHashError::InvalidDigit`] if it contains a byte that is not a hex digit.
    pub fn from_hex(hex: &str) -> Result<Self, ParseInfoHashError> {
        let digits = hex.as_bytes();
        if digits.len() != 40 {
            return Err(ParseInfoHashError::InvalidLength {
                found: digits.len(),
            });
        }

        let mut bytes = [0; 20];
        let (pairs, _) = digits.as_chunks::<2>();
        for (i, (byte, &[high, low])) in bytes.iter_mut().zip(pairs).enumerate() {
            let index = i * 2;
            let high = hex_value(high).ok_or(ParseInfoHashError::InvalidDigit { index })?;
            let low =
                hex_value(low).ok_or(ParseInfoHashError::InvalidDigit { index: index + 1 })?;
            *byte = (high << 4) | low;
        }

        Ok(Self(bytes))
    }

    /// Computes the info-hash of the raw bencoded `info` dictionary.
    ///
    /// `raw` must be the exact bytes from the `.torrent` file, as returned by `find_raw`.
    /// Re-encoding a decoded value could change the bytes and so the hash.
    pub(crate) fn from_info_bytes(raw: &[u8]) -> Self {
        Self(Sha1::digest(raw).into())
    }
}

impl fmt::Display for InfoHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut hex = [0; 40];
        let (pairs, _) = hex.as_chunks_mut::<2>();
        for (pair, byte) in pairs.iter_mut().zip(self.0) {
            *pair = [hex_digit(byte >> 4), hex_digit(byte & 0x0f)];
        }
        f.write_str(str::from_utf8(&hex).map_err(|_| fmt::Error)?)
    }
}

impl fmt::Debug for InfoHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "InfoHash({self})")
    }
}

/// Returns the lowercase ASCII hex digit for a value from 0 to 15.
const fn hex_digit(value: u8) -> u8 {
    if value < 10 {
        b'0' + value
    } else {
        b'a' + value - 10
    }
}

/// Returns the value of an ASCII hex digit, or `None` if `digit` is not one.
const fn hex_value(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        b'A'..=b'F' => Some(digit - b'A' + 10),
        _ => None,
    }
}
