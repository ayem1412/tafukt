//! Announcing to UDP trackers over the network.
//!
//! The packets themselves are built and read in the `udp` module. This module resolves the
//! tracker's address, sends the packets and waits for the replies, sending a packet again
//! when no reply comes in time.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use tokio::net::UdpSocket;
use tokio::time::Instant;
use url::{Host, Url};

use crate::tracker::udp::{
    announce_request, connect_request, parse_announce_reply, parse_connect_reply,
};
use crate::{AnnounceRequest, AnnounceResponse, ClientError, TrackerError};

/// How long to wait for a reply before each new attempt.
///
/// BEP 15 asks for `15 * 2^n` seconds with `n` up to 8, which can stall a torrent for more
/// than an hour on a dead tracker. Three shorter attempts give up after 35 seconds per
/// round trip.
const RETRY_TIMEOUTS: [Duration; 3] = [
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(20),
];

/// Size of the buffer that replies are read into: the largest possible UDP payload.
const RECV_BUFFER_LEN: usize = 65_536;

/// Announces `request` to the UDP tracker at `url`, such as `udp://tracker.example:6969`,
/// and returns its reply.
///
/// This takes two round trips: one to get a connection id and one for the announce itself.
/// Each is sent up to three times, after 5, 10 and 20 seconds without a reply.
///
/// # Errors
///
/// Returns [`ClientError::InvalidUrl`] if `url` is not a `udp://` URL with a host and a port
/// or its host does not resolve to an address, [`ClientError::Io`] if the socket fails,
/// [`ClientError::Timeout`] if the tracker never answers, and [`ClientError::Tracker`] if it
/// answers with an error or a malformed reply.
pub async fn announce_udp(
    url: &str,
    request: &AnnounceRequest,
) -> Result<AnnounceResponse, ClientError> {
    announce_udp_with(url, request, &RETRY_TIMEOUTS).await
}

/// Announces like [`announce_udp`], but waits `timeouts` for the replies, one entry per
/// attempt.
///
/// # Errors
///
/// Returns the same errors as [`announce_udp`].
pub(crate) async fn announce_udp_with(
    url: &str,
    request: &AnnounceRequest,
    timeouts: &[Duration],
) -> Result<AnnounceResponse, ClientError> {
    let (host, port) = parse_url(url)?;
    let addr = tokio::net::lookup_host((host, port))
        .await?
        .next()
        .ok_or(ClientError::InvalidUrl)?;

    let local = if addr.is_ipv6() {
        SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0))
    } else {
        SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0))
    };
    let socket = UdpSocket::bind(local).await?;
    socket.connect(addr).await?;

    let connect_id = rand::random::<u32>();
    let connection_id = exchange(&socket, &connect_request(connect_id), timeouts, |reply| {
        parse_connect_reply(reply, connect_id)
    })
    .await?;

    let announce_id = rand::random::<u32>();
    let key = rand::random::<u32>();
    let packet = announce_request(request, connection_id, announce_id, key);
    exchange(&socket, &packet, timeouts, |reply| {
        parse_announce_reply(reply, announce_id, addr.is_ipv6())
    })
    .await
}

/// Splits a `udp://host:port` URL into the host, without brackets for IPv6, and the port.
///
/// # Errors
///
/// Returns [`ClientError::InvalidUrl`] if `url` does not parse, is not a `udp` URL, or has no
/// host or no port.
fn parse_url(url: &str) -> Result<(String, u16), ClientError> {
    let url = Url::parse(url).map_err(|_| ClientError::InvalidUrl)?;
    if url.scheme() != "udp" {
        return Err(ClientError::InvalidUrl);
    }
    let port = url.port().ok_or(ClientError::InvalidUrl)?;
    let host = match url.host() {
        Some(Host::Domain(domain)) if !domain.is_empty() => domain.to_owned(),
        Some(Host::Ipv4(ip)) => ip.to_string(),
        Some(Host::Ipv6(ip)) => ip.to_string(),
        _ => return Err(ClientError::InvalidUrl),
    };
    Ok((host, port))
}

/// Sends `packet` and waits for the reply that `parse` accepts, sending it again after each
/// timeout in `timeouts`.
///
/// Replies for which `parse` returns `Ok(None)` are ignored, and waiting goes on until the
/// same deadline, so a stream of stray packets cannot make the wait longer.
///
/// # Errors
///
/// Returns [`ClientError::Io`] if the socket fails, [`ClientError::Tracker`] if `parse`
/// rejects a reply, and [`ClientError::Timeout`] once every attempt has timed out.
async fn exchange<T>(
    socket: &UdpSocket,
    packet: &[u8],
    timeouts: &[Duration],
    parse: impl Fn(&[u8]) -> Result<Option<T>, TrackerError>,
) -> Result<T, ClientError> {
    let mut buffer = vec![0; RECV_BUFFER_LEN];

    for &timeout in timeouts {
        socket.send(packet).await?;
        let deadline = Instant::now() + timeout;

        loop {
            match tokio::time::timeout_at(deadline, socket.recv(&mut buffer)).await {
                Err(_elapsed) => break,
                Ok(Err(error)) => return Err(error.into()),
                Ok(Ok(len)) => {
                    let Some(reply) = buffer.get(..len) else {
                        continue;
                    };
                    if let Some(value) = parse(reply)? {
                        return Ok(value);
                    }
                }
            }
        }
    }

    Err(ClientError::Timeout)
}
