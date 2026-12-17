//! Tests for announcing to a UDP tracker, against a fake tracker on a local socket.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::net::UdpSocket;

use crate::tracker::udp_client::announce_udp_with;
use crate::{AnnounceRequest, ClientError, Event, InfoHash, PeerId, TrackerError, announce_udp};

/// Short waits so that timeout tests finish quickly.
const FAST: [Duration; 2] = [Duration::from_millis(50), Duration::from_millis(50)];

/// Connection id that the fake tracker hands out.
const CONNECTION_ID: u64 = 0x0A0B_0C0D_0E0F_1011;

/// A reply from the fake tracker.
struct Reply {
    /// The bytes to send.
    bytes: Vec<u8>,
    /// Whether to send it from a second socket, as a stranger would.
    from_stranger: bool,
}

impl Reply {
    /// A reply sent from the tracker's own socket.
    fn normal(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            from_stranger: false,
        }
    }

    /// A reply sent from another socket, which the client must never see.
    fn stranger(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            from_stranger: true,
        }
    }
}

/// Returns a request with simple, recognisable values.
fn request() -> AnnounceRequest {
    AnnounceRequest {
        info_hash: InfoHash::from_bytes([0x42; 20]),
        peer_id: PeerId::new(*b"0123456789ab"),
        port: 6881,
        uploaded: 3,
        downloaded: 1,
        left: 2,
        event: Some(Event::Started),
        num_want: Some(50),
    }
}

/// Returns the transaction id of a request packet, found at bytes 12 to 15.
fn transaction_id(packet: &[u8]) -> u32 {
    u32::from_be_bytes(packet.get(12..16).unwrap().try_into().unwrap())
}

/// Returns a reply with `action`, the transaction id of `request` and `body`.
fn reply(action: u32, request: &[u8], body: &[u8]) -> Vec<u8> {
    let mut packet = action.to_be_bytes().to_vec();
    packet.extend_from_slice(&transaction_id(request).to_be_bytes());
    packet.extend_from_slice(body);
    packet
}

/// Returns the connect reply to `request`.
fn connect_reply(request: &[u8]) -> Vec<u8> {
    reply(0, request, &CONNECTION_ID.to_be_bytes())
}

/// Returns an announce reply to `request` with an interval of 1800 s, 5 leechers, 7 seeders
/// and `peers` as the raw peer list.
fn announce_reply(request: &[u8], peers: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    for number in [1800_u32, 5, 7] {
        body.extend_from_slice(&number.to_be_bytes());
    }
    body.extend_from_slice(peers);
    reply(1, request, &body)
}

/// Returns `reply` with its transaction id changed, so the client must ignore it.
fn stale(mut reply: Vec<u8>) -> Vec<u8> {
    if let Some(byte) = reply.get_mut(7) {
        *byte ^= 0xFF;
    }
    reply
}

/// Answers connect requests with [`connect_reply`] and announce requests with an announce
/// reply that lists one peer, 10.0.0.1:6881.
fn honest(packet: &[u8]) -> Vec<Reply> {
    match packet.len() {
        16 => vec![Reply::normal(connect_reply(packet))],
        98 => vec![Reply::normal(announce_reply(
            packet,
            &[10, 0, 0, 1, 0x1A, 0xE1],
        ))],
        _ => Vec::new(),
    }
}

/// Starts a fake tracker on `ip` that answers each packet with what `handler` returns, and
/// gives the URL to reach it. Returns `None` if `ip` cannot be bound on this machine.
async fn tracker<F>(ip: SocketAddr, handler: F) -> Option<String>
where
    F: Fn(&[u8]) -> Vec<Reply> + Send + 'static,
{
    let socket = UdpSocket::bind(ip).await.ok()?;
    let stranger = UdpSocket::bind(ip).await.ok()?;
    let addr = socket.local_addr().ok()?;
    tokio::spawn(async move {
        let mut buffer = vec![0; 2048];
        while let Ok((len, client)) = socket.recv_from(&mut buffer).await {
            for reply in handler(buffer.get(..len).unwrap_or_default()) {
                let from = if reply.from_stranger {
                    &stranger
                } else {
                    &socket
                };
                let _ = from.send_to(&reply.bytes, client).await;
            }
        }
    });
    Some(format!("udp://{addr}/announce"))
}

/// Starts a fake tracker on 127.0.0.1.
async fn tracker_v4<F>(handler: F) -> String
where
    F: Fn(&[u8]) -> Vec<Reply> + Send + 'static,
{
    tracker(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)), handler)
        .await
        .unwrap()
}

#[tokio::test]
async fn announces_to_ipv4_tracker() {
    let url = tracker_v4(honest).await;
    let response = announce_udp_with(&url, &request(), &FAST).await.unwrap();
    assert_eq!(response.interval(), 1800);
    assert_eq!(response.incomplete(), Some(5));
    assert_eq!(response.complete(), Some(7));
    assert_eq!(
        response.peers(),
        [SocketAddr::from((Ipv4Addr::new(10, 0, 0, 1), 6881))]
    );
}

#[tokio::test]
async fn public_function_announces() {
    let url = tracker_v4(honest).await;
    let response = announce_udp(&url, &request()).await.unwrap();
    assert_eq!(response.peers().len(), 1);
}

#[tokio::test]
async fn announces_to_ipv6_tracker_with_ipv6_peers() {
    let handler = |packet: &[u8]| match packet.len() {
        16 => vec![Reply::normal(connect_reply(packet))],
        98 => {
            let mut peer = Ipv6Addr::LOCALHOST.octets().to_vec();
            peer.extend_from_slice(&6881_u16.to_be_bytes());
            vec![Reply::normal(announce_reply(packet, &peer))]
        }
        _ => Vec::new(),
    };
    let Some(url) = tracker(SocketAddr::from((Ipv6Addr::LOCALHOST, 0)), handler).await else {
        return;
    };
    assert!(url.starts_with("udp://[::1]:"), "{url}");
    let response = announce_udp_with(&url, &request(), &FAST).await.unwrap();
    assert_eq!(
        response.peers(),
        [SocketAddr::from((Ipv6Addr::LOCALHOST, 6881))]
    );
}

#[tokio::test]
async fn sends_the_request_fields_and_connection_id() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_by_tracker = Arc::clone(&seen);
    let url = tracker_v4(move |packet: &[u8]| {
        if packet.len() == 98 {
            seen_by_tracker.lock().unwrap().extend_from_slice(packet);
        }
        honest(packet)
    })
    .await;
    announce_udp_with(&url, &request(), &FAST).await.unwrap();

    let packet = seen.lock().unwrap().clone();
    assert_eq!(packet.get(0..8).unwrap(), CONNECTION_ID.to_be_bytes());
    assert_eq!(packet.get(16..36).unwrap(), [0x42; 20]);
    assert_eq!(packet.get(36..56).unwrap(), b"-TF0100-0123456789ab");
    assert_eq!(
        packet.get(80..84).unwrap(),
        2_u32.to_be_bytes(),
        "event: started"
    );
    assert_eq!(
        packet.get(92..96).unwrap(),
        50_i32.to_be_bytes(),
        "num_want"
    );
    assert_eq!(packet.get(96..98).unwrap(), 6881_u16.to_be_bytes(), "port");
}

#[tokio::test]
async fn connect_and_announce_use_different_transaction_ids() {
    let ids = Arc::new(Mutex::new(Vec::new()));
    let ids_seen = Arc::clone(&ids);
    let url = tracker_v4(move |packet: &[u8]| {
        ids_seen.lock().unwrap().push(transaction_id(packet));
        honest(packet)
    })
    .await;
    announce_udp_with(&url, &request(), &FAST).await.unwrap();
    let ids = ids.lock().unwrap();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids.first(), ids.get(1));
}

#[tokio::test]
async fn silent_tracker_times_out_after_every_attempt() {
    let received = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&received);
    let url = tracker_v4(move |_: &[u8]| {
        counter.fetch_add(1, Ordering::SeqCst);
        Vec::new()
    })
    .await;
    let started = tokio::time::Instant::now();
    let result = announce_udp_with(&url, &request(), &FAST).await;
    assert!(matches!(result, Err(ClientError::Timeout)), "{result:?}");
    assert!(started.elapsed() >= Duration::from_millis(100));
    assert_eq!(
        received.load(Ordering::SeqCst),
        2,
        "one connect per attempt"
    );
}

#[tokio::test]
async fn retries_when_a_reply_is_lost() {
    let received = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&received);
    let url = tracker_v4(move |packet: &[u8]| {
        if counter.fetch_add(1, Ordering::SeqCst) == 0 {
            return Vec::new();
        }
        honest(packet)
    })
    .await;
    let response = announce_udp_with(&url, &request(), &FAST).await.unwrap();
    assert_eq!(response.interval(), 1800);
    assert_eq!(
        received.load(Ordering::SeqCst),
        3,
        "lost connect, connect, announce"
    );
}

#[tokio::test]
async fn announce_is_retried_too() {
    let announces = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&announces);
    let url = tracker_v4(move |packet: &[u8]| {
        if packet.len() == 98 && counter.fetch_add(1, Ordering::SeqCst) == 0 {
            return Vec::new();
        }
        honest(packet)
    })
    .await;
    announce_udp_with(&url, &request(), &FAST).await.unwrap();
    assert_eq!(announces.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn ignores_replies_for_other_transactions() {
    let url = tracker_v4(|packet: &[u8]| {
        let mut replies = Vec::new();
        for good in honest(packet) {
            replies.push(Reply::normal(stale(good.bytes.clone())));
            replies.push(good);
        }
        replies
    })
    .await;
    let response = announce_udp_with(&url, &request(), &FAST).await.unwrap();
    assert_eq!(response.peers().len(), 1);
}

#[tokio::test]
async fn ignores_errors_for_other_transactions() {
    let url = tracker_v4(|packet: &[u8]| {
        let mut replies = vec![Reply::normal(stale(reply(3, packet, b"not for you")))];
        replies.extend(honest(packet));
        replies
    })
    .await;
    assert!(announce_udp_with(&url, &request(), &FAST).await.is_ok());
}

#[tokio::test]
async fn ignores_replies_from_other_addresses() {
    let url = tracker_v4(|packet: &[u8]| {
        let mut replies = Vec::new();
        if packet.len() == 16 {
            replies.push(Reply::stranger(reply(3, packet, b"spoofed")));
        }
        replies.extend(honest(packet));
        replies
    })
    .await;
    assert!(announce_udp_with(&url, &request(), &FAST).await.is_ok());
}

#[tokio::test]
async fn stale_packets_do_not_extend_the_wait() {
    let url = tracker_v4(|packet: &[u8]| {
        (0..20)
            .map(|_| Reply::normal(stale(connect_reply(packet))))
            .collect()
    })
    .await;
    let started = tokio::time::Instant::now();
    let result = announce_udp_with(&url, &request(), &FAST).await;
    assert!(matches!(result, Err(ClientError::Timeout)), "{result:?}");
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn tracker_error_on_connect() {
    let url = tracker_v4(|packet: &[u8]| vec![Reply::normal(reply(3, packet, b"go away"))]).await;
    let result = announce_udp_with(&url, &request(), &FAST).await;
    assert!(
        matches!(
            &result,
            Err(ClientError::Tracker(TrackerError::Failure(message))) if message == "go away"
        ),
        "{result:?}"
    );
}

#[tokio::test]
async fn tracker_error_on_announce() {
    let url = tracker_v4(|packet: &[u8]| match packet.len() {
        16 => vec![Reply::normal(connect_reply(packet))],
        _ => vec![Reply::normal(reply(3, packet, b"unregistered torrent"))],
    })
    .await;
    let result = announce_udp_with(&url, &request(), &FAST).await;
    assert!(
        matches!(
            &result,
            Err(ClientError::Tracker(TrackerError::Failure(message)))
                if message == "unregistered torrent"
        ),
        "{result:?}"
    );
}

#[tokio::test]
async fn wrong_action_is_an_error() {
    let url = tracker_v4(|packet: &[u8]| vec![Reply::normal(reply(1, packet, &[0; 12]))]).await;
    let result = announce_udp_with(&url, &request(), &FAST).await;
    assert!(
        matches!(
            result,
            Err(ClientError::Tracker(TrackerError::UnexpectedAction {
                expected: 0,
                got: 1
            }))
        ),
        "{result:?}"
    );
}

#[tokio::test]
async fn truncated_reply_is_an_error() {
    let url = tracker_v4(|packet: &[u8]| vec![Reply::normal(reply(0, packet, &[1, 2, 3]))]).await;
    let result = announce_udp_with(&url, &request(), &FAST).await;
    assert!(
        matches!(
            result,
            Err(ClientError::Tracker(TrackerError::Truncated {
                needed: 16,
                got: 11
            }))
        ),
        "{result:?}"
    );
}

#[tokio::test]
async fn bad_peer_list_is_an_error() {
    let url = tracker_v4(|packet: &[u8]| match packet.len() {
        16 => vec![Reply::normal(connect_reply(packet))],
        _ => vec![Reply::normal(announce_reply(packet, &[1, 2, 3, 4, 5]))],
    })
    .await;
    let result = announce_udp_with(&url, &request(), &FAST).await;
    assert!(
        matches!(
            result,
            Err(ClientError::Tracker(TrackerError::InvalidPeers { len: 5 }))
        ),
        "{result:?}"
    );
}

#[tokio::test]
async fn invalid_urls_are_rejected() {
    for url in [
        "",
        "not a url",
        "http://127.0.0.1:6969/announce",
        "https://127.0.0.1:6969/announce",
        "udp://127.0.0.1/announce",
        "udp:///announce",
        "udp://:6969",
        "udp://127.0.0.1:99999",
        "udp:127.0.0.1:6969",
    ] {
        let result = announce_udp_with(url, &request(), &FAST).await;
        assert!(
            matches!(result, Err(ClientError::InvalidUrl)),
            "{url}: {result:?}"
        );
    }
}

#[tokio::test]
async fn closed_port_fails_quickly() {
    let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let addr = socket.local_addr().unwrap();
    drop(socket);
    let result = announce_udp_with(&format!("udp://{addr}"), &request(), &FAST).await;
    assert!(
        matches!(result, Err(ClientError::Io(_) | ClientError::Timeout)),
        "{result:?}"
    );
}
