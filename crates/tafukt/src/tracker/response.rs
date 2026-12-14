use std::{
    collections::BTreeMap,
    net::{Ipv4Addr, SocketAddrV4},
};

use crate::bencode::{self, Value};

use super::TrackerError;

/// A bencode dictionary as decoded from a tracker response.
type Dict = BTreeMap<Vec<u8>, Value>;

/// A tracker's answer to an announce: when to announce again, and peers to connect to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnounceResponse {
    pub(crate) interval: u32,
    pub(crate) min_interval: Option<u32>,
    pub(crate) complete: Option<u32>,
    pub(crate) incomplete: Option<u32>,
    pub(crate) tracker_id: Option<Vec<u8>>,
    pub(crate) warning: Option<String>,
    pub(crate) peers: Vec<SocketAddrV4>,
}

impl AnnounceResponse {
    /// Parses the body of an HTTP tracker's announce response.
    ///
    /// Peers must be in the compact form. Keys this parser does not know are ignored.
    ///
    /// # Errors
    ///
    /// Returns [`TrackerError::Failure`] if the tracker refused the announce, and another
    /// [`TrackerError`] if the body is not valid bencode, `interval` is missing, a field has
    /// the wrong type or an out-of-range value, or the peer list is not compact.
    pub fn from_bytes(data: &[u8]) -> Result<Self, TrackerError> {
        let Value::Dict(mut dict) = bencode::decode(data)? else {
            return Err(TrackerError::WrongType("response"));
        };

        if let Some(reason) = take_text(&mut dict, "failure reason")? {
            return Err(TrackerError::Failure(reason));
        }

        Ok(Self {
            interval: take_u32(&mut dict, "interval")?
                .ok_or(TrackerError::MissingField("interval"))?,
            min_interval: take_u32(&mut dict, "min interval")?,
            complete: take_u32(&mut dict, "complete")?,
            incomplete: take_u32(&mut dict, "incomplete")?,
            tracker_id: take_bytes(&mut dict, "tracker id")?,
            warning: take_text(&mut dict, "warning message")?,
            peers: take_peers(&mut dict)?,
        })
    }

    /// Returns how many seconds the client should wait before announcing again.
    #[must_use]
    pub const fn interval(&self) -> u32 {
        self.interval
    }

    /// Returns the shortest wait in seconds the tracker allows between announces, if it set
    /// one.
    #[must_use]
    pub const fn min_interval(&self) -> Option<u32> {
        self.min_interval
    }

    /// Returns the number of peers with the whole torrent (seeders), if the tracker said.
    #[must_use]
    pub const fn complete(&self) -> Option<u32> {
        self.complete
    }

    /// Returns the number of peers still downloading (leechers), if the tracker said.
    #[must_use]
    pub const fn incomplete(&self) -> Option<u32> {
        self.incomplete
    }

    /// Returns the id the tracker wants back on the next announce, if it sent one.
    #[must_use]
    pub fn tracker_id(&self) -> Option<&[u8]> {
        self.tracker_id.as_deref()
    }

    /// Returns the tracker's warning, if it sent one. The announce still succeeded.
    #[must_use]
    pub fn warning(&self) -> Option<&str> {
        self.warning.as_deref()
    }

    /// Returns the peers the tracker handed out, in the order it sent them.
    #[must_use]
    pub fn peers(&self) -> &[SocketAddrV4] {
        &self.peers
    }
}

/// Removes `key` from `dict` and returns it as a `u32`, or `None` if it is absent.
///
/// # Errors
///
/// Returns [`TrackerError::WrongType`] if the value is not an integer, and
/// [`TrackerError::InvalidValue`] if it is negative or does not fit in a `u32`.
fn take_u32(dict: &mut Dict, key: &'static str) -> Result<Option<u32>, TrackerError> {
    match dict.remove(key.as_bytes()) {
        None => Ok(None),
        Some(Value::Int(n)) => u32::try_from(n)
            .map(Some)
            .map_err(|_| TrackerError::InvalidValue(key)),
        Some(_) => Err(TrackerError::WrongType(key)),
    }
}

/// Removes `key` from `dict` and returns its bytes, or `None` if it is absent.
///
/// # Errors
///
/// Returns [`TrackerError::WrongType`] if the value is not a byte string.
fn take_bytes(dict: &mut Dict, key: &'static str) -> Result<Option<Vec<u8>>, TrackerError> {
    match dict.remove(key.as_bytes()) {
        None => Ok(None),
        Some(Value::Bytes(bytes)) => Ok(Some(bytes)),
        Some(_) => Err(TrackerError::WrongType(key)),
    }
}

/// Removes `key` from `dict` and returns it as text, or `None` if it is absent.
///
/// Invalid UTF-8 is replaced rather than rejected, since the text is only shown to people.
///
/// # Errors
///
/// Returns [`TrackerError::WrongType`] if the value is not a byte string.
fn take_text(dict: &mut Dict, key: &'static str) -> Result<Option<String>, TrackerError> {
    Ok(take_bytes(dict, key)?.map(|bytes| {
        String::from_utf8(bytes)
            .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
    }))
}

/// Removes `peers` from `dict` and parses it as a compact peer list.
///
/// A missing `peers` key gives an empty list, since some trackers leave it out when they
/// have no IPv4 peers.
///
/// # Errors
///
/// Returns [`TrackerError::UnsupportedPeerList`] for the non-compact list form,
/// [`TrackerError::InvalidPeers`] if the length is not a multiple of 6, and
/// [`TrackerError::WrongType`] for any other type.
fn take_peers(dict: &mut Dict) -> Result<Vec<SocketAddrV4>, TrackerError> {
    match dict.remove(&b"peers"[..]) {
        None => Ok(Vec::new()),
        Some(Value::Bytes(bytes)) => parse_compact_peers(&bytes),
        Some(Value::List(_)) => Err(TrackerError::UnsupportedPeerList),
        Some(_) => Err(TrackerError::WrongType("peers")),
    }
}

/// Parses compact peers: 6 bytes each, a 4-byte IPv4 address then a big-endian port.
///
/// # Errors
///
/// Returns [`TrackerError::InvalidPeers`] if the length is not a multiple of 6.
fn parse_compact_peers(bytes: &[u8]) -> Result<Vec<SocketAddrV4>, TrackerError> {
    let (chunks, rest) = bytes.as_chunks::<6>();
    if !rest.is_empty() {
        return Err(TrackerError::InvalidPeers { len: bytes.len() });
    }
    Ok(chunks
        .iter()
        .map(|&[a, b, c, d, p1, p2]| {
            SocketAddrV4::new(Ipv4Addr::new(a, b, c, d), u16::from_be_bytes([p1, p2]))
        })
        .collect())
}
