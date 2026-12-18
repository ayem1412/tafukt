//! Tests for connecting to a peer and exchanging messages, against a fake peer on the local
//! machine.

use std::{net::SocketAddr, time::Duration};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

use crate::{
    BlockRequest, ConnectionError, Handshake, HandshakeError, InfoHash, Message, MessageError,
    PeerConnection, PeerId,
};

/// Info-hash of the torrent every test asks for.
const INFO_HASH: [u8; 20] = [0xaa; 20];

/// Peer id the fake peer answers with.
const REMOTE_ID: [u8; 20] = *b"-qB4650-012345678901";

/// Short time limit so that timeout tests finish fast.
const SHORT: Duration = Duration::from_millis(200);

/// Builds the handshake we send.
fn ours() -> Handshake {
    Handshake::new(InfoHash::from_bytes(INFO_HASH), PeerId::new([1; 12]))
}

/// Builds the handshake the fake peer answers with, for `info_hash`.
fn theirs(info_hash: [u8; 20]) -> Handshake {
    let mut handshake = Handshake::new(
        InfoHash::from_bytes(info_hash),
        PeerId::from_bytes(REMOTE_ID),
    );
    handshake.reserved = [0, 0, 0, 0, 0, 0x10, 0, 0x05];
    handshake
}

/// Starts a fake peer that accepts one connection and hands it to `peer`.
///
/// Returns the address to connect to, and a handle that yields what `peer` returns.
async fn fake_peer<F, Fut, T>(peer: F) -> (SocketAddr, tokio::task::JoinHandle<T>)
where
    F: FnOnce(TcpStream) -> Fut + Send + 'static,
    Fut: Future<Output = T> + Send,
    T: Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        peer(stream).await
    });
    (addr, handle)
}

/// Reads the 68-byte handshake a client sent on `stream`.
async fn read_handshake(stream: &mut TcpStream) -> [u8; Handshake::LEN] {
    let mut bytes = [0; Handshake::LEN];
    stream.read_exact(&mut bytes).await.unwrap();
    bytes
}

/// Returns an address on the local machine where nothing listens.
async fn closed_addr() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    listener.local_addr().unwrap()
}

#[tokio::test]
async fn connects_and_keeps_remote_handshake() {
    let (addr, _peer) = fake_peer(|mut stream| async move {
        read_handshake(&mut stream).await;
        stream.write_all(&theirs(INFO_HASH).encode()).await.unwrap();
        stream
    })
    .await;

    let connection = PeerConnection::connect(addr, ours()).await.unwrap();
    assert_eq!(connection.remote(), &theirs(INFO_HASH));
    assert_eq!(connection.remote().peer_id.as_bytes(), &REMOTE_ID);
    assert_eq!(connection.remote().reserved, [0, 0, 0, 0, 0, 0x10, 0, 0x05]);
}

#[tokio::test]
async fn sends_our_handshake_first() {
    let (addr, peer) = fake_peer(|mut stream| async move {
        let received = read_handshake(&mut stream).await;
        stream.write_all(&theirs(INFO_HASH).encode()).await.unwrap();
        received
    })
    .await;

    PeerConnection::connect(addr, ours()).await.unwrap();
    assert_eq!(peer.await.unwrap(), ours().encode());
}

#[tokio::test]
async fn accepts_answer_sent_before_reading_ours() {
    let (addr, _peer) = fake_peer(|mut stream| async move {
        stream.write_all(&theirs(INFO_HASH).encode()).await.unwrap();
        read_handshake(&mut stream).await;
        stream
    })
    .await;

    assert!(PeerConnection::connect(addr, ours()).await.is_ok());
}

#[tokio::test]
async fn accepts_answer_split_across_writes() {
    let (addr, _peer) = fake_peer(|mut stream| async move {
        read_handshake(&mut stream).await;
        let answer = theirs(INFO_HASH).encode();
        for chunk in answer.chunks(5) {
            stream.write_all(chunk).await.unwrap();
            stream.flush().await.unwrap();
            tokio::task::yield_now().await;
        }
        stream
    })
    .await;

    let connection = PeerConnection::connect(addr, ours()).await.unwrap();
    assert_eq!(connection.remote(), &theirs(INFO_HASH));
}

#[tokio::test]
async fn ignores_bytes_after_the_handshake() {
    let (addr, _peer) = fake_peer(|mut stream| async move {
        read_handshake(&mut stream).await;
        let mut answer = theirs(INFO_HASH).encode().to_vec();
        answer.extend_from_slice(&[0, 0, 0, 1, 2]);
        stream.write_all(&answer).await.unwrap();
        stream
    })
    .await;

    let connection = PeerConnection::connect(addr, ours()).await.unwrap();
    assert_eq!(connection.remote(), &theirs(INFO_HASH));
}

#[tokio::test]
async fn rejects_other_info_hash() {
    let (addr, _peer) = fake_peer(|mut stream| async move {
        read_handshake(&mut stream).await;
        stream
            .write_all(&theirs([0xbb; 20]).encode())
            .await
            .unwrap();
        stream
    })
    .await;

    let error = PeerConnection::connect(addr, ours()).await.unwrap_err();
    assert!(matches!(
        error,
        ConnectionError::Handshake(HandshakeError::InfoHashMismatch)
    ));
}

#[tokio::test]
async fn rejects_wrong_protocol_length() {
    let (addr, _peer) = fake_peer(|mut stream| async move {
        read_handshake(&mut stream).await;
        let mut answer = theirs(INFO_HASH).encode();
        answer[0] = 18;
        stream.write_all(&answer).await.unwrap();
        stream
    })
    .await;

    let error = PeerConnection::connect(addr, ours()).await.unwrap_err();
    assert!(matches!(
        error,
        ConnectionError::Handshake(HandshakeError::InvalidProtocolLength(18))
    ));
}

#[tokio::test]
async fn rejects_wrong_protocol_name() {
    let (addr, _peer) = fake_peer(|mut stream| async move {
        read_handshake(&mut stream).await;
        let mut answer = theirs(INFO_HASH).encode();
        answer[1] = b'b';
        stream.write_all(&answer).await.unwrap();
        stream
    })
    .await;

    let error = PeerConnection::connect(addr, ours()).await.unwrap_err();
    assert!(matches!(
        error,
        ConnectionError::Handshake(HandshakeError::InvalidProtocol)
    ));
}

#[tokio::test]
async fn fails_on_truncated_answer() {
    let (addr, _peer) = fake_peer(|mut stream| async move {
        read_handshake(&mut stream).await;
        let answer = theirs(INFO_HASH).encode();
        stream.write_all(&answer[..40]).await.unwrap();
    })
    .await;

    let error = PeerConnection::connect(addr, ours()).await.unwrap_err();
    match error {
        ConnectionError::Io(io) => assert_eq!(io.kind(), std::io::ErrorKind::UnexpectedEof),
        other => panic!("expected an I/O error, got {other:?}"),
    }
}

#[tokio::test]
async fn fails_when_peer_closes_without_answer() {
    let (addr, _peer) = fake_peer(|mut stream| async move {
        read_handshake(&mut stream).await;
    })
    .await;

    let error = PeerConnection::connect(addr, ours()).await.unwrap_err();
    assert!(matches!(error, ConnectionError::Io(_)));
}

#[tokio::test]
async fn fails_when_nothing_listens() {
    let addr = closed_addr().await;
    let error = PeerConnection::connect(addr, ours()).await.unwrap_err();
    assert!(matches!(
        error,
        ConnectionError::Io(_) | ConnectionError::Timeout
    ));
}

#[tokio::test]
async fn times_out_when_peer_stays_silent() {
    let (addr, _peer) = fake_peer(|mut stream| async move {
        read_handshake(&mut stream).await;
        tokio::time::sleep(Duration::from_secs(5)).await;
        stream
    })
    .await;

    let error = PeerConnection::connect_within(addr, ours(), SHORT)
        .await
        .unwrap_err();
    assert!(matches!(error, ConnectionError::Timeout));
}

#[tokio::test]
async fn times_out_when_answer_stops_halfway() {
    let (addr, _peer) = fake_peer(|mut stream| async move {
        read_handshake(&mut stream).await;
        let answer = theirs(INFO_HASH).encode();
        stream.write_all(&answer[..30]).await.unwrap();
        tokio::time::sleep(Duration::from_secs(5)).await;
        stream
    })
    .await;

    let error = PeerConnection::connect_within(addr, ours(), SHORT)
        .await
        .unwrap_err();
    assert!(matches!(error, ConnectionError::Timeout));
}

#[tokio::test]
async fn finishes_within_time_limit() {
    let (addr, _peer) = fake_peer(|mut stream| async move {
        read_handshake(&mut stream).await;
        stream.write_all(&theirs(INFO_HASH).encode()).await.unwrap();
        stream
    })
    .await;

    assert!(
        PeerConnection::connect_within(addr, ours(), SHORT)
            .await
            .is_ok()
    );
}

/// Starts a fake peer that answers the handshake, then hands the stream to `peer`.
async fn handshaken_peer<F, Fut, T>(peer: F) -> (PeerConnection, tokio::task::JoinHandle<T>)
where
    F: FnOnce(TcpStream) -> Fut + Send + 'static,
    Fut: Future<Output = T> + Send,
    T: Send + 'static,
{
    let (addr, handle) = fake_peer(|mut stream| async move {
        read_handshake(&mut stream).await;
        stream.write_all(&theirs(INFO_HASH).encode()).await.unwrap();
        peer(stream).await
    })
    .await;
    let connection = PeerConnection::connect(addr, ours()).await.unwrap();
    (connection, handle)
}

/// Encodes `messages` back to back.
fn encode_all(messages: &[Message]) -> Vec<u8> {
    let mut out = Vec::new();
    for message in messages {
        message.encode(&mut out).unwrap();
    }
    out
}

/// A block request used by the message tests.
const BLOCK: BlockRequest = BlockRequest {
    index: 3,
    begin: 0x4000,
    length: 0x4000,
};

#[tokio::test]
async fn sends_encoded_message() {
    let (mut connection, peer) = handshaken_peer(|mut stream| async move {
        let mut bytes = [0; 17];
        stream.read_exact(&mut bytes).await.unwrap();
        bytes
    })
    .await;

    connection.send(&Message::Request(BLOCK)).await.unwrap();
    assert_eq!(
        peer.await.unwrap().to_vec(),
        encode_all(&[Message::Request(BLOCK)])
    );
}

#[tokio::test]
async fn sends_several_messages_in_order() {
    let messages = [
        Message::Interested,
        Message::Request(BLOCK),
        Message::KeepAlive,
    ];
    let expected = encode_all(&messages);
    let len = expected.len();
    let (mut connection, peer) = handshaken_peer(move |mut stream| async move {
        let mut bytes = vec![0; len];
        stream.read_exact(&mut bytes).await.unwrap();
        bytes
    })
    .await;

    for message in &messages {
        connection.send(message).await.unwrap();
    }
    assert_eq!(peer.await.unwrap(), expected);
}

#[tokio::test]
async fn send_rejects_oversized_message() {
    let (mut connection, _peer) = handshaken_peer(|stream| async move { stream }).await;
    let bits = vec![0; Message::MAX_LEN as usize];
    let error = connection.send(&Message::Bitfield(bits)).await.unwrap_err();
    assert!(matches!(
        error,
        ConnectionError::Message(MessageError::TooLong { .. })
    ));
}

#[tokio::test]
async fn receives_one_message() {
    let (mut connection, _peer) = handshaken_peer(|mut stream| async move {
        stream
            .write_all(&encode_all(&[Message::Unchoke]))
            .await
            .unwrap();
        stream
    })
    .await;

    assert_eq!(connection.recv().await.unwrap(), Message::Unchoke);
}

#[tokio::test]
async fn receives_messages_sent_in_one_write() {
    let messages = vec![
        Message::Bitfield(vec![0xff, 0x80]),
        Message::Unchoke,
        Message::KeepAlive,
        Message::Have(7),
    ];
    let bytes = encode_all(&messages);
    let (mut connection, _peer) = handshaken_peer(move |mut stream| async move {
        stream.write_all(&bytes).await.unwrap();
        stream
    })
    .await;

    for message in messages {
        assert_eq!(connection.recv().await.unwrap(), message);
    }
}

#[tokio::test]
async fn receives_message_sent_with_the_handshake() {
    let (addr, _peer) = fake_peer(|mut stream| async move {
        read_handshake(&mut stream).await;
        let mut bytes = theirs(INFO_HASH).encode().to_vec();
        bytes.extend_from_slice(&encode_all(&[Message::Choke]));
        stream.write_all(&bytes).await.unwrap();
        stream
    })
    .await;

    let mut connection = PeerConnection::connect(addr, ours()).await.unwrap();
    assert_eq!(connection.recv().await.unwrap(), Message::Choke);
}

#[tokio::test]
async fn receives_block_split_across_writes() {
    let message = Message::Piece {
        index: 1,
        begin: 0,
        data: (0..=255u8).cycle().take(16 * 1024).collect(),
    };
    let bytes = encode_all(std::slice::from_ref(&message));
    let (mut connection, _peer) = handshaken_peer(move |mut stream| async move {
        for chunk in bytes.chunks(1000) {
            stream.write_all(chunk).await.unwrap();
            stream.flush().await.unwrap();
            tokio::task::yield_now().await;
        }
        stream
    })
    .await;

    assert_eq!(connection.recv().await.unwrap(), message);
}

#[tokio::test]
async fn receives_message_split_inside_length_prefix() {
    let (mut connection, _peer) = handshaken_peer(|mut stream| async move {
        let bytes = encode_all(&[Message::Have(9)]);
        for byte in bytes {
            stream.write_all(&[byte]).await.unwrap();
            stream.flush().await.unwrap();
            tokio::task::yield_now().await;
        }
        stream
    })
    .await;

    assert_eq!(connection.recv().await.unwrap(), Message::Have(9));
}

#[tokio::test]
async fn recv_reports_clean_close() {
    let (mut connection, _peer) = handshaken_peer(|mut stream| async move {
        stream
            .write_all(&encode_all(&[Message::Choke]))
            .await
            .unwrap();
    })
    .await;

    assert_eq!(connection.recv().await.unwrap(), Message::Choke);
    assert!(matches!(
        connection.recv().await,
        Err(ConnectionError::Closed)
    ));
}

#[tokio::test]
async fn recv_reports_close_mid_message() {
    let (mut connection, _peer) = handshaken_peer(|mut stream| async move {
        let bytes = encode_all(&[Message::Have(9)]);
        stream.write_all(&bytes[..6]).await.unwrap();
    })
    .await;

    match connection.recv().await {
        Err(ConnectionError::Io(io)) => assert_eq!(io.kind(), std::io::ErrorKind::UnexpectedEof),
        other => panic!("expected an UnexpectedEof error, got {other:?}"),
    }
}

#[tokio::test]
async fn recv_rejects_oversized_prefix_without_waiting() {
    let (mut connection, _peer) = handshaken_peer(|mut stream| async move {
        stream.write_all(&u32::MAX.to_be_bytes()).await.unwrap();
        tokio::time::sleep(Duration::from_secs(5)).await;
        stream
    })
    .await;

    let result = tokio::time::timeout(SHORT, connection.recv())
        .await
        .unwrap();
    assert!(matches!(
        result,
        Err(ConnectionError::Message(MessageError::TooLong { .. }))
    ));
}

#[tokio::test]
async fn recv_rejects_unknown_id() {
    let (mut connection, _peer) = handshaken_peer(|mut stream| async move {
        stream.write_all(&[0, 0, 0, 1, 20]).await.unwrap();
        stream
    })
    .await;

    assert!(matches!(
        connection.recv().await,
        Err(ConnectionError::Message(MessageError::UnknownId(20)))
    ));
}

#[tokio::test]
async fn recv_waits_for_silent_peer() {
    let (mut connection, _peer) = handshaken_peer(|stream| async move {
        tokio::time::sleep(Duration::from_secs(5)).await;
        stream
    })
    .await;

    assert!(
        tokio::time::timeout(SHORT, connection.recv())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn exchanges_messages_both_ways() {
    let (mut connection, peer) = handshaken_peer(|mut stream| async move {
        let mut request = [0; 17];
        stream.read_exact(&mut request).await.unwrap();
        let piece = Message::Piece {
            index: 3,
            begin: 0x4000,
            data: vec![1, 2, 3],
        };
        stream.write_all(&encode_all(&[piece])).await.unwrap();
        request
    })
    .await;

    connection.send(&Message::Request(BLOCK)).await.unwrap();
    let reply = connection.recv().await.unwrap();
    assert_eq!(
        reply,
        Message::Piece {
            index: 3,
            begin: 0x4000,
            data: vec![1, 2, 3]
        }
    );
    assert_eq!(
        peer.await.unwrap().to_vec(),
        encode_all(&[Message::Request(BLOCK)])
    );
}
