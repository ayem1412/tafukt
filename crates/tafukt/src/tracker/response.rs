//! Parsing an HTTP tracker's answer to an announce.

use std::{
    collections::BTreeMap,
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
};

use crate::bencode::{self, Value};

use super::TrackerError;

/// A bencode dictionary as decoded from a tracker response.
type Dict = BTreeMap<Vec<u8>, Value>;

/// A tracker's answer to an announce: when to announce again, and peers to connect to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnounceResponse {
    /// Seconds to wait before the next regular announce.
    pub(crate) interval: u32,
    /// Shortest wait in seconds the tracker allows between announces, if it set one.
    pub(crate) min_interval: Option<u32>,
    /// Number of seeders, if the tracker said.
    pub(crate) complete: Option<u32>,
    /// Number of leechers, if the tracker said.
    pub(crate) incomplete: Option<u32>,
    /// Id to send back on later announces, if the tracker sent one.
    pub(crate) tracker_id: Option<Vec<u8>>,
    /// The tracker's warning, if it sent one.
    pub(crate) warning: Option<String>,
    /// Peers to connect to: IPv4 first, then IPv6.
    pub(crate) peers: Vec<SocketAddr>,
}

impl AnnounceResponse {
    /// Parses the body of an HTTP tracker's announce response.
    ///
    /// Peers must be in the compact form, IPv4 in `peers` and IPv6 in `peers6`. Keys this
    /// parser does not know are ignored.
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

    /// Returns the peers the tracker handed out: IPv4 peers first, then IPv6 peers, each in
    /// the order the tracker sent them.
    #[must_use]
    pub fn peers(&self) -> &[SocketAddr] {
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

/// Removes `peers` and `peers6` from `dict` and parses them as compact peer lists.
///
/// A missing key gives no peers of that family, since trackers leave out a family they have
/// no peers for.
///
/// # Errors
///
/// Returns [`TrackerError::UnsupportedPeerList`] for the non-compact list form,
/// [`TrackerError::InvalidPeers`] or [`TrackerError::InvalidPeers6`] if a length does not
/// split into whole entries, and [`TrackerError::WrongType`] for any other type.
fn take_peers(dict: &mut Dict) -> Result<Vec<SocketAddr>, TrackerError> {
    let v4 = take_compact(dict, "peers")?;
    let v6 = take_compact(dict, "peers6")?;
    let mut peers = Vec::with_capacity(v4.len() / 6 + v6.len() / 18);
    push_compact_peers(&v4, &mut peers)?;
    push_compact_peers6(&v6, &mut peers)?;
    Ok(peers)
}

/// Removes `key` from `dict` and returns its compact peer bytes, empty if it is absent.
///
/// # Errors
///
/// Returns [`TrackerError::UnsupportedPeerList`] for a list, and
/// [`TrackerError::WrongType`] for any other type that is not a byte string.
fn take_compact(dict: &mut Dict, key: &'static str) -> Result<Vec<u8>, TrackerError> {
    match dict.remove(key.as_bytes()) {
        None => Ok(Vec::new()),
        Some(Value::Bytes(bytes)) => Ok(bytes),
        Some(Value::List(_)) => Err(TrackerError::UnsupportedPeerList),
        Some(_) => Err(TrackerError::WrongType(key)),
    }
}

/// Appends compact IPv4 peers to `peers`: 6 bytes each, a 4-byte address then a big-endian
/// port.
///
/// # Errors
///
/// Returns [`TrackerError::InvalidPeers`] if the length is not a multiple of 6.
pub(crate) fn push_compact_peers(
    bytes: &[u8],
    peers: &mut Vec<SocketAddr>,
) -> Result<(), TrackerError> {
    let (chunks, rest) = bytes.as_chunks::<6>();
    if !rest.is_empty() {
        return Err(TrackerError::InvalidPeers { len: bytes.len() });
    }
    peers.extend(chunks.iter().map(|&[a, b, c, d, p1, p2]| {
        SocketAddr::from((Ipv4Addr::new(a, b, c, d), u16::from_be_bytes([p1, p2])))
    }));
    Ok(())
}

/// Appends compact IPv6 peers to `peers`: 18 bytes each, a 16-byte address then a
/// big-endian port.
///
/// # Errors
///
/// Returns [`TrackerError::InvalidPeers6`] if the length is not a multiple of 18.
pub(crate) fn push_compact_peers6(
    bytes: &[u8],
    peers: &mut Vec<SocketAddr>,
) -> Result<(), TrackerError> {
    let (chunks, rest) = bytes.as_chunks::<18>();
    if !rest.is_empty() {
        return Err(TrackerError::InvalidPeers6 { len: bytes.len() });
    }
    peers.extend(chunks.iter().map(|&[address @ .., p1, p2]| {
        SocketAddr::from((Ipv6Addr::from(address), u16::from_be_bytes([p1, p2])))
    }));
    Ok(())
}
