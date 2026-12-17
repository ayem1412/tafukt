//! Tests for announcing to a local HTTP server.

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    task::JoinHandle,
};

use crate::{
    AnnounceRequest, AnnounceResponse, ClientError, InfoHash, PeerId, TrackerError, announce_http,
};

const LIMIT: usize = 1024 * 1024;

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

/// Serves `response` to one connection. Returns the base URL and a handle that yields the
/// request line the client sent.
async fn serve(response: Vec<u8>) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/announce", listener.local_addr().unwrap());
    let handle = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut received = Vec::new();
        let mut buffer = [0; 1024];
        while !received.windows(4).any(|window| window == b"\r\n\r\n") {
            let read = socket.read(&mut buffer).await.unwrap();
            if read == 0 {
                break;
            }
            received.extend_from_slice(buffer.get(..read).unwrap());
        }
        let _ = socket.write_all(&response).await;
        let _ = socket.shutdown().await;
        String::from_utf8_lossy(&received)
            .lines()
            .next()
            .unwrap_or_default()
            .to_owned()
    });
    (base, handle)
}

fn http(status: &str, body: &[u8]) -> Vec<u8> {
    let mut response = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    response.extend_from_slice(body);
    response
}

fn http_without_length(body: &[u8]) -> Vec<u8> {
    let mut response = b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".to_vec();
    response.extend_from_slice(body);
    response
}

/// Builds a valid announce response of exactly `total` bytes, padded with an unknown key.
fn response_of_size(total: usize) -> Vec<u8> {
    let fixed = b"d8:intervali1e3:pad".len() + b":e".len();
    let pad = (1..=20)
        .map(|digits| total - fixed - digits)
        .find(|pad| pad.to_string().len() == total - fixed - pad)
        .unwrap();
    let mut body = format!("d8:intervali1e3:pad{pad}:").into_bytes();
    body.resize(body.len() + pad, b'x');
    body.push(b'e');
    assert_eq!(body.len(), total);
    body
}

async fn announce_to(response: Vec<u8>) -> Result<AnnounceResponse, ClientError> {
    let (base, server) = serve(response).await;
    let result = announce_http(&reqwest::Client::new(), &base, &request()).await;
    server.abort();
    result
}

#[tokio::test]
async fn parses_successful_announce() {
    let body = b"d8:intervali900e5:peers6:\x7f\x00\x00\x01\x1a\xe1e";
    let response = announce_to(http("200 OK", body)).await.unwrap();
    assert_eq!(response.interval(), 900);
    assert_eq!(
        response.peers(),
        ["127.0.0.1:6881".parse::<std::net::SocketAddr>().unwrap()]
    );
}

#[tokio::test]
async fn sends_announce_query() {
    let (base, server) = serve(http("200 OK", b"d8:intervali1ee")).await;
    announce_http(&reqwest::Client::new(), &base, &request())
        .await
        .unwrap();
    let line = server.await.unwrap();
    assert!(
        line.starts_with(&format!("GET /announce?info_hash={}&", "%AB".repeat(20))),
        "{line}"
    );
    assert!(line.contains("&peer_id=-TF0100-0123456789ab&"), "{line}");
    assert!(line.contains("&left=100&compact=1 "), "{line}");
}

#[tokio::test]
async fn keeps_passkey_in_base() {
    let (base, server) = serve(http("200 OK", b"d8:intervali1ee")).await;
    let base = format!("{base}?passkey=abc");
    announce_http(&reqwest::Client::new(), &base, &request())
        .await
        .unwrap();
    let line = server.await.unwrap();
    assert!(
        line.starts_with("GET /announce?passkey=abc&info_hash="),
        "{line}"
    );
}

#[tokio::test]
async fn failure_reason_with_ok_status() {
    let result = announce_to(http("200 OK", b"d14:failure reason6:bannede")).await;
    assert!(matches!(
        result,
        Err(ClientError::Tracker(TrackerError::Failure(reason))) if reason == "banned"
    ));
}

#[tokio::test]
async fn failure_reason_with_error_status() {
    let body = b"d14:failure reason20:unregistered torrente";
    let result = announce_to(http("400 Bad Request", body)).await;
    assert!(matches!(
        result,
        Err(ClientError::Tracker(TrackerError::Failure(reason)))
            if reason == "unregistered torrent"
    ));
}

#[tokio::test]
async fn error_status_without_reason_is_http_error() {
    let result = announce_to(http("404 Not Found", b"<html>not found</html>")).await;
    let Err(ClientError::Http(error)) = result else {
        panic!("expected an HTTP error, got {result:?}");
    };
    assert_eq!(error.status(), Some(reqwest::StatusCode::NOT_FOUND));
}

#[tokio::test]
async fn error_status_with_valid_body_is_http_error() {
    let result = announce_to(http("503 Service Unavailable", b"d8:intervali1ee")).await;
    assert!(matches!(result, Err(ClientError::Http(_))), "{result:?}");
}

#[tokio::test]
async fn invalid_body_is_tracker_error() {
    let result = announce_to(http("200 OK", b"<html>hello</html>")).await;
    assert!(
        matches!(result, Err(ClientError::Tracker(TrackerError::Bencode(_)))),
        "{result:?}"
    );
}

#[tokio::test]
async fn empty_body_is_tracker_error() {
    let result = announce_to(http("200 OK", b"")).await;
    assert!(
        matches!(result, Err(ClientError::Tracker(TrackerError::Bencode(_)))),
        "{result:?}"
    );
}

#[tokio::test]
async fn rejects_declared_length_over_limit() {
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        LIMIT + 1
    );
    let result = announce_to(header.into_bytes()).await;
    assert!(
        matches!(result, Err(ClientError::ResponseTooLarge { limit: LIMIT })),
        "{result:?}"
    );
}

#[tokio::test]
async fn accepts_body_exactly_at_limit() {
    let result = announce_to(http_without_length(&response_of_size(LIMIT))).await;
    assert_eq!(result.unwrap().interval(), 1);
}

#[tokio::test]
async fn accepts_declared_body_exactly_at_limit() {
    let result = announce_to(http("200 OK", &response_of_size(LIMIT))).await;
    assert_eq!(result.unwrap().interval(), 1);
}

#[tokio::test]
async fn rejects_body_one_byte_over_limit() {
    let result = announce_to(http_without_length(&response_of_size(LIMIT + 1))).await;
    assert!(
        matches!(result, Err(ClientError::ResponseTooLarge { limit: LIMIT })),
        "{result:?}"
    );
}

#[tokio::test]
async fn rejects_large_body_without_length() {
    let result = announce_to(http_without_length(&vec![b'x'; 2 * LIMIT])).await;
    assert!(
        matches!(result, Err(ClientError::ResponseTooLarge { limit: LIMIT })),
        "{result:?}"
    );
}

#[tokio::test]
async fn truncated_body_is_http_error() {
    let response = b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\nd8:inter";
    let result = announce_to(response.to_vec()).await;
    assert!(matches!(result, Err(ClientError::Http(_))), "{result:?}");
}

#[tokio::test]
async fn unreachable_tracker_is_http_error() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/announce", listener.local_addr().unwrap());
    drop(listener);
    let result = announce_http(&reqwest::Client::new(), &base, &request()).await;
    assert!(matches!(result, Err(ClientError::Http(_))), "{result:?}");
}

#[tokio::test]
async fn invalid_url_is_http_error() {
    let result = announce_http(&reqwest::Client::new(), "not a url", &request()).await;
    assert!(matches!(result, Err(ClientError::Http(_))), "{result:?}");
}
