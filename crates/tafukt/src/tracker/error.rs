//! Errors from reading tracker responses and from announcing.

use thiserror::Error;

use crate::bencode::DecodeError;

/// An error encountered while reading a tracker's announce response.
///
/// For HTTP trackers, fields are named by their key in the response, such as `"interval"` or
/// `"peers"`. For UDP trackers, the errors describe the packet as a whole.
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

    /// A UDP packet is shorter than its type requires.
    #[error("packet has {got} bytes but at least {needed} are required")]
    Truncated {
        /// Smallest size in bytes that the packet type can have.
        needed: usize,
        /// Size in bytes of the packet that arrived.
        got: usize,
    },

    /// A UDP packet carries an action other than the one that was expected, such as a connect
    /// reply where an announce reply should be.
    #[error("packet has action {got}, expected {expected}")]
    UnexpectedAction {
        /// The action the reply should have carried.
        expected: u32,
        /// The action the packet carries.
        got: u32,
    },
}

/// An error encountered while announcing to a tracker.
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

    /// The UDP socket could not be bound, connected, written to or read from.
    #[error("UDP socket failed")]
    Io(#[from] std::io::Error),

    /// A UDP tracker did not answer, even after every retry.
    #[error("tracker did not answer in time")]
    Timeout,

    /// The tracker URL is not a `udp://` URL with a host and a port.
    #[error("not a valid udp:// tracker URL")]
    InvalidUrl,

    /// The tracker URL does not start with `http://`, `https://` or `udp://`.
    #[error("unsupported tracker URL scheme")]
    UnsupportedScheme,
}

/// An error encountered while announcing to a list of trackers.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum AnnounceError {
    /// The list holds no tracker to try.
    #[error("no tracker to announce to")]
    NoTrackers,

    /// Every tracker in the list failed. The failures are in the order the trackers were tried.
    #[error("all {} trackers failed", .0.len())]
    AllFailed(Vec<TrackerFailure>),
}

/// A tracker that failed to answer an announce, and why.
#[derive(Debug)]
pub struct TrackerFailure {
    /// The URL of the tracker that failed.
    pub url: String,
    /// The reason it failed.
    pub error: ClientError,
}
