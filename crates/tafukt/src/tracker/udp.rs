//! Packets of the UDP tracker protocol ([BEP 15]).
//!
//! An announce over UDP takes two round trips. The client first sends a connect request and
//! gets back a connection id, then sends the announce itself with that id. Every number in
//! a packet is big-endian.
//!
//! This module only builds and reads bytes. Sending them is the job of the UDP client.
//!
//! [BEP 15]: https://www.bittorrent.org/beps/bep_0015.html

use crate::tracker::response::{push_compact_peers, push_compact_peers6};
use crate::{AnnounceRequest, AnnounceResponse, Event, TrackerError};

/// Magic number that opens every connect request, so a tracker can tell the protocol apart
/// from stray UDP traffic.
const PROTOCOL_ID: u64 = 0x0417_2710_1980;

/// Action of a connect request and of its reply.
const ACTION_CONNECT: u32 = 0;

/// Action of an announce request and of its reply.
const ACTION_ANNOUNCE: u32 = 1;

/// Action of a reply in which the tracker reports an error instead of answering.
const ACTION_ERROR: u32 = 3;

/// Size of a connect request in bytes.
const CONNECT_REQUEST_LEN: usize = 16;

/// Size of an announce request in bytes.
const ANNOUNCE_REQUEST_LEN: usize = 98;

/// Size of the header that every reply starts with: the action and the transaction id.
const REPLY_HEADER_LEN: usize = 8;

/// Size of a connect reply in bytes.
const CONNECT_REPLY_LEN: usize = 16;

/// Smallest size of an announce reply in bytes: the header, the interval and the two peer
/// counts, with no peers.
const ANNOUNCE_REPLY_MIN_LEN: usize = 20;

/// IP address sent in an announce. Zero asks the tracker to use the address the packet came
/// from.
const DEFAULT_IP: u32 = 0;

/// Value of `num_want` that lets the tracker choose how many peers to return.
const DEFAULT_NUM_WANT: i32 = -1;

/// Builds the connect request that opens an exchange with a UDP tracker.
///
/// The reply carries the same `transaction_id` and the connection id needed by
/// [`announce_request`].
pub(crate) fn connect_request(transaction_id: u32) -> Vec<u8> {
    let mut packet = Vec::with_capacity(CONNECT_REQUEST_LEN);
    packet.extend_from_slice(&PROTOCOL_ID.to_be_bytes());
    packet.extend_from_slice(&ACTION_CONNECT.to_be_bytes());
    packet.extend_from_slice(&transaction_id.to_be_bytes());
    packet
}

/// Builds the announce request for `request`.
///
/// `connection_id` comes from the tracker's connect reply. `key` is a number that stays the
/// same for the whole session, so the tracker can recognise this client if its IP address
/// changes.
pub(crate) fn announce_request(
    request: &AnnounceRequest,
    connection_id: u64,
    transaction_id: u32,
    key: u32,
) -> Vec<u8> {
    let mut packet = Vec::with_capacity(ANNOUNCE_REQUEST_LEN);
    packet.extend_from_slice(&connection_id.to_be_bytes());
    packet.extend_from_slice(&ACTION_ANNOUNCE.to_be_bytes());
    packet.extend_from_slice(&transaction_id.to_be_bytes());
    packet.extend_from_slice(request.info_hash.as_bytes());
    packet.extend_from_slice(request.peer_id.as_bytes());
    packet.extend_from_slice(&request.downloaded.to_be_bytes());
    packet.extend_from_slice(&request.left.to_be_bytes());
    packet.extend_from_slice(&request.uploaded.to_be_bytes());
    packet.extend_from_slice(&event_code(request.event).to_be_bytes());
    packet.extend_from_slice(&DEFAULT_IP.to_be_bytes());
    packet.extend_from_slice(&key.to_be_bytes());
    packet.extend_from_slice(&num_want_code(request.num_want).to_be_bytes());
    packet.extend_from_slice(&request.port.to_be_bytes());
    packet
}

/// Reads the connection id from a tracker's reply to [`connect_request`].
///
/// Returns `Ok(None)` if the reply belongs to another transaction, so the caller can ignore
/// it and keep waiting. Bytes after the connection id are ignored.
///
/// # Errors
///
/// Returns an error if the tracker reported one, if the reply is not a connect reply, or if
/// it is too short.
pub(crate) fn parse_connect_reply(
    packet: &[u8],
    transaction_id: u32,
) -> Result<Option<u64>, TrackerError> {
    let Some(mut body) = read_header(packet, transaction_id, ACTION_CONNECT)? else {
        return Ok(None);
    };
    let connection_id = read_u64(&mut body).ok_or(truncated(CONNECT_REPLY_LEN, packet))?;
    Ok(Some(connection_id))
}

/// Reads a tracker's reply to [`announce_request`].
///
/// Returns `Ok(None)` if the reply belongs to another transaction, so the caller can ignore
/// it and keep waiting. Peers are 6 bytes each if the tracker was reached over IPv4, and 18
/// bytes each if it was reached over IPv6, as `ipv6` says.
///
/// # Errors
///
/// Returns an error if the tracker reported one, if the reply is not an announce reply, if it
/// is too short, or if the peer list does not split into whole entries.
pub(crate) fn parse_announce_reply(
    packet: &[u8],
    transaction_id: u32,
    ipv6: bool,
) -> Result<Option<AnnounceResponse>, TrackerError> {
    let Some(mut body) = read_header(packet, transaction_id, ACTION_ANNOUNCE)? else {
        return Ok(None);
    };
    let (Some(interval), Some(leechers), Some(seeders)) = (
        read_u32(&mut body),
        read_u32(&mut body),
        read_u32(&mut body),
    ) else {
        return Err(truncated(ANNOUNCE_REPLY_MIN_LEN, packet));
    };

    let mut peers = Vec::new();
    if ipv6 {
        push_compact_peers6(body, &mut peers)?;
    } else {
        push_compact_peers(body, &mut peers)?;
    }

    Ok(Some(AnnounceResponse {
        interval,
        min_interval: None,
        complete: Some(seeders),
        incomplete: Some(leechers),
        tracker_id: None,
        warning: None,
        peers,
    }))
}

/// Checks the header of a reply and returns the bytes after it.
///
/// Returns `Ok(None)` if the transaction id is not `transaction_id`. This is checked before
/// the action, so a stray packet is ignored whatever it carries, even an error.
///
/// # Errors
///
/// Returns [`TrackerError::Truncated`] if the header is incomplete,
/// [`TrackerError::Failure`] with the tracker's message if the reply is an error, and
/// [`TrackerError::UnexpectedAction`] if its action is not `expected_action`.
fn read_header(
    packet: &[u8],
    transaction_id: u32,
    expected_action: u32,
) -> Result<Option<&[u8]>, TrackerError> {
    let mut body = packet;
    let (Some(action), Some(got_transaction_id)) = (read_u32(&mut body), read_u32(&mut body))
    else {
        return Err(truncated(REPLY_HEADER_LEN, packet));
    };

    if got_transaction_id != transaction_id {
        return Ok(None);
    }
    if action == ACTION_ERROR {
        return Err(TrackerError::Failure(
            String::from_utf8_lossy(body).into_owned(),
        ));
    }
    if action != expected_action {
        return Err(TrackerError::UnexpectedAction {
            expected: expected_action,
            got: action,
        });
    }
    Ok(Some(body))
}

/// Returns the error for a `packet` shorter than the `needed` bytes its type requires.
const fn truncated(needed: usize, packet: &[u8]) -> TrackerError {
    TrackerError::Truncated {
        needed,
        got: packet.len(),
    }
}

/// Reads a big-endian `u32` from the front of `bytes` and moves `bytes` past it.
///
/// Returns `None`, and leaves `bytes` as it is, if fewer than 4 bytes are left.
fn read_u32(bytes: &mut &[u8]) -> Option<u32> {
    let (head, rest) = bytes.split_first_chunk::<4>()?;
    *bytes = rest;
    Some(u32::from_be_bytes(*head))
}

/// Reads a big-endian `u64` from the front of `bytes` and moves `bytes` past it.
///
/// Returns `None`, and leaves `bytes` as it is, if fewer than 8 bytes are left.
fn read_u64(bytes: &mut &[u8]) -> Option<u64> {
    let (head, rest) = bytes.split_first_chunk::<8>()?;
    *bytes = rest;
    Some(u64::from_be_bytes(*head))
}

/// Returns the number that stands for `event` in an announce request.
///
/// The order differs from the one the HTTP events are usually listed in: `completed` is 1
/// and `started` is 2.
const fn event_code(event: Option<Event>) -> u32 {
    match event {
        None => 0,
        Some(Event::Completed) => 1,
        Some(Event::Started) => 2,
        Some(Event::Stopped) => 3,
    }
}

/// Returns the `num_want` field of an announce request.
///
/// `None` lets the tracker choose. A count above `i32::MAX` is lowered to `i32::MAX`, since
/// the field is signed.
fn num_want_code(num_want: Option<u32>) -> i32 {
    num_want.map_or(DEFAULT_NUM_WANT, |n| i32::try_from(n).unwrap_or(i32::MAX))
}
