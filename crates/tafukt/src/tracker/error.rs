//! Errors from reading tracker responses and from announcing.

use thiserror::Error;

use crate::bencode::DecodeError;

/// An error encountered while reading a tracker's announce response.
///
/// Fields are named by their key in the response, such as `"interval"` or `"peers"`.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TrackerError {
    /// The response is not valid bencode.
    #[error("invalid bencode")]
    Bencode(#[from] DecodeError),

    /// A required field is absent.
    #[error("missing field \"{0}\"")]
    MissingField(&'static str),

    /// A field holds a different bencode type than expected, such as a string instead of
    /// an integer.
    #[error("field \"{0}\" has the wrong type")]
    WrongType(&'static str),

    /// A numeric field holds a value it may not take, such as a negative interval.
    #[error("field \"{0}\" has an invalid value")]
    InvalidValue(&'static str),

    /// The tracker refused the announce and explained why.
    #[error("tracker refused the announce: {0}")]
    Failure(String),

    /// The compact `peers` string cannot be split into 6-byte peer entries.
    #[error("peers length {len} is not a multiple of 6")]
    InvalidPeers {
        /// Length of the `peers` string in bytes.
        len: usize,
    },

    /// The compact `peers6` string cannot be split into 18-byte peer entries.
    #[error("peers6 length {len} is not a multiple of 18")]
    InvalidPeers6 {
        /// Length of the `peers6` string in bytes.
        len: usize,
    },

    /// The tracker sent peers as a list of dictionaries instead of the compact form.
    #[error("tracker sent a non-compact peer list")]
    UnsupportedPeerList,
}

/// An error encountered while announcing to an HTTP tracker.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ClientError {
    /// The tracker answered, but its response could not be used.
    #[error(transparent)]
    Tracker(#[from] TrackerError),

    /// The request failed: the tracker could not be reached, timed out or returned an
    /// HTTP error status.
    #[error("HTTP request failed")]
    Http(#[from] reqwest::Error),

    /// The response body is larger than the client accepts.
    #[error("response is larger than {limit} bytes")]
    ResponseTooLarge {
        /// Largest body size accepted, in bytes.
        limit: usize,
    },
}
