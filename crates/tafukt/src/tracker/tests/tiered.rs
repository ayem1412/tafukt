//! Tests for announcing tier by tier, against fake HTTP and UDP trackers on local sockets.

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, UdpSocket},
};

use crate::{
    AnnounceError, AnnounceRequest, AnnounceResponse, ClientError, InfoHash, PeerId, Tiers,
    TrackerError, announce,
};

/// A valid announce response with an interval of 1800 s and no peers.
const OK_BODY: &[u8] = b"d8:intervali1800e5:peers0:e";

/// A response in which the tracker refuses the announce.
const REFUSED_BODY: &[u8] = b"d14:failure reason3:bade";

/// Returns a request with simple, recognisable values.
fn request() -> AnnounceRequest {
    AnnounceRequest {
        info_hash: InfoHash::from_bytes([0xab; 20]),
        peer_id: PeerId::new(*b"0123456789ab"),
        port: 6881,
        uploaded: 0,
        downloaded: 0,
        left: 100,
        event: None,
        num_want: None,
    }
}

/// Builds tiers in exactly the given order, with no shuffle.
fn tiers(list: &[&[&str]]) -> Tiers {
    Tiers(
        list.iter()
            .map(|tier| tier.iter().map(|url| (*url).to_owned()).collect())
            .collect(),
    )
}

/// Starts a fake HTTP tracker that answers every connection with `body`, and returns its URL.
async fn http_tracker(body: &'static [u8]) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/announce", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut received = Vec::new();
            let mut buffer = [0; 1024];
            while !received.windows(4).any(|window| window == b"\r\n\r\n") {
                match socket.read(&mut buffer).await {
                    Ok(0) | Err(_) => break,
                    Ok(read) => received.extend_from_slice(buffer.get(..read).unwrap()),
                }
            }
            let mut response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .into_bytes();
            response.extend_from_slice(body);
            let _ = socket.write_all(&response).await;
            let _ = socket.shutdown().await;
        }
    });
    url
}

/// Returns an HTTP URL on a local port where nothing listens, so connecting fails at once.
async fn dead_http_tracker() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/announce", listener.local_addr().unwrap());
    drop(listener);
    url
}

/// Starts a fake UDP tracker that answers connect and announce requests, and returns its URL.
///
/// The announce reply has an interval of 900 s and lists one peer, 10.0.0.1:6881.
async fn udp_tracker() -> String {
    let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let url = format!("udp://{}/announce", socket.local_addr().unwrap());
    tokio::spawn(async move {
        let mut buffer = vec![0; 2048];
        while let Ok((len, client)) = socket.recv_from(&mut buffer).await {
            let packet = buffer.get(..len).unwrap();
            let transaction = packet.get(12..16).unwrap();
            let mut reply = Vec::new();
            if len == 16 {
                reply.extend_from_slice(&0_u32.to_be_bytes());
                reply.extend_from_slice(transaction);
                reply.extend_from_slice(&7_u64.to_be_bytes());
            } else {
                reply.extend_from_slice(&1_u32.to_be_bytes());
                reply.extend_from_slice(transaction);
                for number in [900_u32, 0, 0] {
                    reply.extend_from_slice(&number.to_be_bytes());
                }
                reply.extend_from_slice(&[10, 0, 0, 1, 0x1A, 0xE1]);
            }
            let _ = socket.send_to(&reply, client).await;
        }
    });
    url
}

/// Announces to `tiers` with a fresh HTTP client.
async fn run(tiers: &mut Tiers) -> Result<AnnounceResponse, AnnounceError> {
    announce(&reqwest::Client::new(), tiers, &request()).await
}

/// Returns the failures of an [`AnnounceError::AllFailed`], panicking on anything else.
fn failures(result: Result<AnnounceResponse, AnnounceError>) -> Vec<(String, ClientError)> {
    match result {
        Err(AnnounceError::AllFailed(failures)) => failures
            .into_iter()
            .map(|failure| (failure.url, failure.error))
            .collect(),
        other => panic!("expected AllFailed, got {other:?}"),
    }
}

#[tokio::test]
async fn empty_tiers_have_no_trackers() {
    let result = run(&mut Tiers::default()).await;
    assert!(matches!(result, Err(AnnounceError::NoTrackers)));
}

#[tokio::test]
async fn http_tracker_answers() {
    let url = http_tracker(OK_BODY).await;
    let response = run(&mut tiers(&[&[&url]])).await.unwrap();
    assert_eq!(response.interval(), 1800);
}

#[tokio::test]
async fn udp_tracker_answers() {
    let url = udp_tracker().await;
    let response = run(&mut tiers(&[&[&url]])).await.unwrap();
    assert_eq!(response.interval(), 900);
    assert_eq!(response.peers(), &["10.0.0.1:6881".parse().unwrap()]);
}

#[tokio::test]
async fn scheme_is_case_insensitive() {
    let url = http_tracker(OK_BODY).await.replacen("http", "HtTp", 1);
    assert!(run(&mut tiers(&[&[&url]])).await.is_ok());
}

#[tokio::test]
async fn unsupported_scheme_fails() {
    let found = failures(run(&mut tiers(&[&["ftp://tracker.example/announce"]])).await);
    assert_eq!(found.len(), 1);
    assert!(matches!(
        found.first(),
        Some((_, ClientError::UnsupportedScheme))
    ));
}

#[tokio::test]
async fn url_without_scheme_fails() {
    let found = failures(run(&mut tiers(&[&["tracker.example/announce", ""]])).await);
    assert_eq!(found.len(), 2);
    assert!(
        found
            .iter()
            .all(|(_, error)| matches!(error, ClientError::UnsupportedScheme))
    );
}

#[tokio::test]
async fn first_answer_wins_and_keeps_order() {
    let first = http_tracker(OK_BODY).await;
    let second = http_tracker(OK_BODY).await;
    let mut list = tiers(&[&[&first, &second]]);
    run(&mut list).await.unwrap();
    assert_eq!(list, tiers(&[&[&first, &second]]));
}

#[tokio::test]
async fn working_tracker_moves_to_front_of_its_tier() {
    let dead = dead_http_tracker().await;
    let good = http_tracker(OK_BODY).await;
    let mut list = tiers(&[&["ftp://a", &dead, &good, "ftp://b"]]);
    run(&mut list).await.unwrap();
    assert_eq!(list, tiers(&[&[&good, "ftp://a", &dead, "ftp://b"]]));
}

#[tokio::test]
async fn next_tier_is_tried_when_a_tier_fails() {
    let dead = dead_http_tracker().await;
    let good = http_tracker(OK_BODY).await;
    let mut list = tiers(&[&["ftp://a", &dead], &["ftp://b", &good]]);
    run(&mut list).await.unwrap();
    assert_eq!(list, tiers(&[&["ftp://a", &dead], &[&good, "ftp://b"]]));
}

#[tokio::test]
async fn later_tiers_are_not_touched_on_success() {
    let good = http_tracker(OK_BODY).await;
    let mut list = tiers(&[&[&good], &["ftp://never", "ftp://tried"]]);
    run(&mut list).await.unwrap();
    assert_eq!(list, tiers(&[&[&good], &["ftp://never", "ftp://tried"]]));
}

#[tokio::test]
async fn refusal_counts_as_failure() {
    let refused = http_tracker(REFUSED_BODY).await;
    let good = http_tracker(OK_BODY).await;
    let mut list = tiers(&[&[&refused, &good]]);
    run(&mut list).await.unwrap();
    assert_eq!(list, tiers(&[&[&good, &refused]]));
}

#[tokio::test]
async fn all_failures_are_returned_in_order() {
    let dead = dead_http_tracker().await;
    let refused = http_tracker(REFUSED_BODY).await;
    let mut list = tiers(&[&["ftp://a", &dead], &[&refused]]);
    let found = failures(run(&mut list).await);

    let urls: Vec<&str> = found.iter().map(|(url, _)| url.as_str()).collect();
    assert_eq!(urls, ["ftp://a", dead.as_str(), refused.as_str()]);

    let mut errors = found.iter().map(|(_, error)| error);
    assert!(matches!(
        errors.next(),
        Some(ClientError::UnsupportedScheme)
    ));
    assert!(matches!(errors.next(), Some(ClientError::Http(_))));
    assert!(matches!(
        errors.next(),
        Some(ClientError::Tracker(TrackerError::Failure(reason))) if reason == "bad"
    ));
}

#[tokio::test]
async fn failed_announce_keeps_order() {
    let mut list = tiers(&[&["ftp://a", "ftp://b"], &["ftp://c"]]);
    let _ = run(&mut list).await;
    assert_eq!(list, tiers(&[&["ftp://a", "ftp://b"], &["ftp://c"]]));
}

#[tokio::test]
async fn all_failed_message_counts_trackers() {
    let result = run(&mut tiers(&[&["ftp://a", "ftp://b"]])).await;
    assert_eq!(result.unwrap_err().to_string(), "all 2 trackers failed");
}
