use thiserror::Error;

use crate::bencode::DecodeError;

/// An error encountered while parsing a `.torrent` file.
///
/// Fields are named by their key in the torrent, such as `"piece length"` or `"info"`.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MetainfoError {
    /// The file is not valid bencode.
    #[error("invalid bencode")]
    Bencode(#[from] DecodeError),

    /// A required field is absent.
    #[error("missing field \"{0}\"")]
    MissingField(&'static str),

    /// A field holds a different bencode type than expected, such as a string instead of
    /// an integer.
    #[error("field \"{0}\" has the wrong type")]
    WrongType(&'static str),

    /// The `piece length` is zero or negative.
    #[error("piece length must be greater than zero")]
    InvalidPieceLength,

    /// The `pieces` string cannot be split into 20-byte SHA-1 hashes.
    #[error("pieces length {len} is not a multiple of 20")]
    PiecesNotMultipleOf20 {
        /// Length of the `pieces` string in bytes.
        len: usize,
    },

    /// The number of piece hashes does not match the total size of the files.
    #[error("expected {expected} piece hashes, found {found}")]
    PieceCountMismatch {
        /// Piece count implied by the total length and the piece length.
        expected: u64,
        /// Piece count found in `pieces`.
        found: u64,
    },

    /// A numeric field holds a value it may not take, such as a negative file length.
    #[error("field \"{0}\" has an invalid value")]
    InvalidLength(&'static str),

    /// The file lengths add up to more than 64 bits can hold.
    #[error("total length of the files overflows")]
    LengthOverflow,

    /// A multi-file torrent has an empty `files` list.
    #[error("torrent has no files")]
    NoFiles,

    /// A file name or path component could escape the download folder or is not valid on
    /// common file systems.
    #[error("unsafe file path")]
    UnsafePath,

    /// A text field is not valid UTF-8.
    #[error("field \"{0}\" is not valid UTF-8")]
    InvalidUtf8(&'static str),
}
