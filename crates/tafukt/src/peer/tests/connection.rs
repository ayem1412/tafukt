//! Tests for connecting to a peer and exchanging messages, against a fake peer on the local
//! machine.

use std::{net::SocketAddr, time::Duration};

use sha1::{Digest, Sha1};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

use crate::{
    BlockRequest, ConnectionError, Handshake, HandshakeError, Info, InfoHash, Message,
    MessageError, PeerConnection, PeerId, PieceError,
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

/// Size of a block in bytes.
const BLOCK_SIZE: usize = 16 * 1024;

/// Builds an `Info` for `data` cut into pieces of `piece_length` bytes, with the right hashes.
fn info_for(data: &[u8], piece_length: usize) -> Info {
    Info {
        name: "file".to_owned(),
        piece_length: piece_length as u64,
        pieces: data
            .chunks(piece_length)
            .map(|chunk| Sha1::digest(chunk).into())
            .collect(),
        files: Vec::new(),
        total_length: data.len() as u64,
        multi_file: false,
        private: false,
    }
}

/// Builds `len` bytes of recognisable data.
fn bytes(len: usize) -> Vec<u8> {
    (0..=255u8).cycle().take(len).collect()
}

/// Reads one message from a client on `stream`, keeping leftover bytes in `buf`.
async fn read_message(stream: &mut TcpStream, buf: &mut Vec<u8>) -> Message {
    loop {
        if let Some((message, used)) = Message::decode(buf).unwrap() {
            buf.drain(..used);
            return message;
        }
        assert_ne!(
            stream.read_buf(buf).await.unwrap(),
            0,
            "client closed the connection"
        );
    }
}

/// Builds the `piece` message that answers `request` with bytes from `piece_data`.
fn answer(request: BlockRequest, piece_data: &[u8]) -> Message {
    let start = request.begin as usize;
    let end = start + request.length as usize;
    Message::Piece {
        index: request.index,
        begin: request.begin,
        data: piece_data[start..end].to_vec(),
    }
}

/// Plays a well-behaved seeder of `piece_data`: waits for `interested`, unchokes, then answers
/// every request. Returns the largest number of requests that were in flight at once.
async fn seed(mut stream: TcpStream, piece_data: Vec<u8>) -> usize {
    let mut buf = Vec::new();
    assert_eq!(
        read_message(&mut stream, &mut buf).await,
        Message::Interested
    );
    stream
        .write_all(&encode_all(&[Message::Unchoke]))
        .await
        .unwrap();

    let blocks = piece_data.len().div_ceil(BLOCK_SIZE);
    let mut answered = 0;
    let mut most_in_flight = 0;
    let mut pending = Vec::new();
    while answered < blocks {
        if pending.is_empty() {
            pending.push(read_message(&mut stream, &mut buf).await);
        }
        let _ = stream.try_read_buf(&mut buf);
        while let Some((message, used)) = Message::decode(&buf).unwrap() {
            buf.drain(..used);
            pending.push(message);
        }
        most_in_flight = most_in_flight.max(pending.len());
        let Message::Request(request) = pending.remove(0) else {
            panic!("expected a request");
        };
        stream
            .write_all(&encode_all(&[answer(request, &piece_data)]))
            .await
            .unwrap();
        answered += 1;
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    most_in_flight
}

#[tokio::test]
async fn downloads_and_verifies_a_piece() {
    let data = bytes(300_000);
    let info = info_for(&data, 131_072);
    let piece_data = data[131_072..262_144].to_vec();
    let (mut connection, peer) =
        handshaken_peer(move |stream| async move { seed(stream, piece_data).await }).await;

    let downloaded = connection.download_piece(&info, 1).await.unwrap();
    assert_eq!(downloaded, &data[131_072..262_144]);
    let most_in_flight = peer.await.unwrap();
    assert!(most_in_flight > 1, "requests were not pipelined");
    assert!(most_in_flight <= 5, "{most_in_flight} requests in flight");
}

#[tokio::test]
async fn downloads_short_last_piece() {
    let data = bytes(300_000);
    let info = info_for(&data, 131_072);
    let piece_data = data[262_144..].to_vec();
    let (mut connection, _peer) =
        handshaken_peer(move |stream| async move { seed(stream, piece_data).await }).await;

    let downloaded = connection.download_piece(&info, 2).await.unwrap();
    assert_eq!(downloaded, &data[262_144..]);
}

#[tokio::test]
async fn downloads_one_block_piece() {
    let data = bytes(100);
    let info = info_for(&data, 100);
    let piece_data = data.clone();
    let (mut connection, _peer) =
        handshaken_peer(move |stream| async move { seed(stream, piece_data).await }).await;

    assert_eq!(connection.download_piece(&info, 0).await.unwrap(), data);
}

#[tokio::test]
async fn skips_messages_before_unchoke_and_between_blocks() {
    let data = bytes(BLOCK_SIZE * 2);
    let info = info_for(&data, data.len());
    let piece_data = data.clone();
    let (mut connection, _peer) = handshaken_peer(move |mut stream| async move {
        let mut buf = Vec::new();
        read_message(&mut stream, &mut buf).await;
        let before = [
            Message::Bitfield(vec![0x80]),
            Message::Have(0),
            Message::KeepAlive,
            Message::Choke,
            Message::Port(6881),
            Message::Unchoke,
        ];
        stream.write_all(&encode_all(&before)).await.unwrap();
        for _ in 0..2 {
            let Message::Request(request) = read_message(&mut stream, &mut buf).await else {
                panic!("expected a request");
            };
            let replies = [
                Message::KeepAlive,
                Message::Have(3),
                answer(request, &piece_data),
            ];
            stream.write_all(&encode_all(&replies)).await.unwrap();
        }
        stream
    })
    .await;

    assert_eq!(connection.download_piece(&info, 0).await.unwrap(), data);
}

#[tokio::test]
async fn ignores_blocks_of_other_pieces() {
    let data = bytes(BLOCK_SIZE);
    let info = info_for(&data, data.len());
    let piece_data = data.clone();
    let (mut connection, _peer) = handshaken_peer(move |mut stream| async move {
        let mut buf = Vec::new();
        read_message(&mut stream, &mut buf).await;
        stream
            .write_all(&encode_all(&[Message::Unchoke]))
            .await
            .unwrap();
        let Message::Request(request) = read_message(&mut stream, &mut buf).await else {
            panic!("expected a request");
        };
        let stray = Message::Piece {
            index: 9,
            begin: 0,
            data: vec![0; 10],
        };
        stream
            .write_all(&encode_all(&[stray, answer(request, &piece_data)]))
            .await
            .unwrap();
        stream
    })
    .await;

    assert_eq!(connection.download_piece(&info, 0).await.unwrap(), data);
}

#[tokio::test]
async fn sends_interested_then_requests_in_order() {
    let data = bytes(BLOCK_SIZE * 3);
    let info = info_for(&data, data.len());
    let (mut connection, peer) = handshaken_peer(|mut stream| async move {
        let mut buf = Vec::new();
        let mut seen = vec![read_message(&mut stream, &mut buf).await];
        stream
            .write_all(&encode_all(&[Message::Unchoke]))
            .await
            .unwrap();
        for _ in 0..3 {
            seen.push(read_message(&mut stream, &mut buf).await);
        }
        seen
    })
    .await;

    let result = connection.download_piece_within(&info, 0, SHORT).await;
    assert!(result.is_err());
    let seen = peer.await.unwrap();
    assert_eq!(seen[0], Message::Interested);
    for (i, message) in seen[1..].iter().enumerate() {
        let begin = u32::try_from(i * BLOCK_SIZE).unwrap();
        assert_eq!(
            *message,
            Message::Request(BlockRequest {
                index: 0,
                begin,
                length: 16_384
            })
        );
    }
}

#[tokio::test]
async fn fails_when_choked_mid_piece() {
    let data = bytes(BLOCK_SIZE * 2);
    let info = info_for(&data, data.len());
    let (mut connection, _peer) = handshaken_peer(|mut stream| async move {
        let mut buf = Vec::new();
        read_message(&mut stream, &mut buf).await;
        stream
            .write_all(&encode_all(&[Message::Unchoke, Message::Choke]))
            .await
            .unwrap();
        stream
    })
    .await;

    assert!(matches!(
        connection.download_piece(&info, 0).await,
        Err(ConnectionError::Choked)
    ));
}

#[tokio::test]
async fn fails_on_bad_hash() {
    let data = bytes(BLOCK_SIZE);
    let info = info_for(&data, data.len());
    let corrupt = vec![0xee; BLOCK_SIZE];
    let (mut connection, _peer) =
        handshaken_peer(move |stream| async move { seed(stream, corrupt).await }).await;

    assert!(matches!(
        connection.download_piece(&info, 0).await,
        Err(ConnectionError::Piece(PieceError::HashMismatch(0)))
    ));
}

#[tokio::test]
async fn fails_on_block_of_wrong_size() {
    let data = bytes(BLOCK_SIZE);
    let info = info_for(&data, data.len());
    let (mut connection, _peer) = handshaken_peer(|mut stream| async move {
        let mut buf = Vec::new();
        read_message(&mut stream, &mut buf).await;
        stream
            .write_all(&encode_all(&[Message::Unchoke]))
            .await
            .unwrap();
        read_message(&mut stream, &mut buf).await;
        let short = Message::Piece {
            index: 0,
            begin: 0,
            data: vec![0; 10],
        };
        stream.write_all(&encode_all(&[short])).await.unwrap();
        stream
    })
    .await;

    assert!(matches!(
        connection.download_piece(&info, 0).await,
        Err(ConnectionError::Piece(PieceError::UnexpectedBlock {
            begin: 0,
            len: 10
        }))
    ));
}

#[tokio::test]
async fn fails_on_invalid_index_without_sending() {
    let data = bytes(BLOCK_SIZE);
    let info = info_for(&data, data.len());
    let (mut connection, peer) = handshaken_peer(|mut stream| async move {
        let mut buf = [0; 1];
        tokio::time::timeout(SHORT, stream.read(&mut buf))
            .await
            .is_err()
    })
    .await;

    assert!(matches!(
        connection.download_piece(&info, 1).await,
        Err(ConnectionError::Piece(PieceError::InvalidIndex(1)))
    ));
    assert!(peer.await.unwrap(), "something was sent to the peer");
}

#[tokio::test]
async fn times_out_when_never_unchoked() {
    let data = bytes(BLOCK_SIZE);
    let info = info_for(&data, data.len());
    let (mut connection, _peer) = handshaken_peer(|stream| async move {
        tokio::time::sleep(Duration::from_secs(5)).await;
        stream
    })
    .await;

    assert!(matches!(
        connection.download_piece_within(&info, 0, SHORT).await,
        Err(ConnectionError::Timeout)
    ));
}

#[tokio::test]
async fn times_out_when_blocks_stop_coming() {
    let data = bytes(BLOCK_SIZE * 2);
    let info = info_for(&data, data.len());
    let (mut connection, _peer) = handshaken_peer(|mut stream| async move {
        let mut buf = Vec::new();
        read_message(&mut stream, &mut buf).await;
        stream
            .write_all(&encode_all(&[Message::Unchoke]))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_secs(5)).await;
        stream
    })
    .await;

    assert!(matches!(
        connection.download_piece_within(&info, 0, SHORT).await,
        Err(ConnectionError::Timeout)
    ));
}

#[tokio::test]
async fn fails_when_peer_closes_mid_download() {
    let data = bytes(BLOCK_SIZE * 2);
    let info = info_for(&data, data.len());
    let (mut connection, _peer) = handshaken_peer(|mut stream| async move {
        let mut buf = Vec::new();
        read_message(&mut stream, &mut buf).await;
        stream
            .write_all(&encode_all(&[Message::Unchoke]))
            .await
            .unwrap();
    })
    .await;

    assert!(matches!(
        connection.download_piece(&info, 0).await,
        Err(ConnectionError::Closed | ConnectionError::Io(_))
    ));
}
