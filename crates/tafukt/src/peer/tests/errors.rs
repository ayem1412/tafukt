//! Tests for the messages of the peer errors.

use crate::{ConnectionError, HandshakeError, MessageError};

#[test]
fn invalid_protocol_length_message() {
    assert_eq!(
        HandshakeError::InvalidProtocolLength(18).to_string(),
        "protocol name length is 18, expected 19"
    );
}

#[test]
fn invalid_protocol_message() {
    assert_eq!(
        HandshakeError::InvalidProtocol.to_string(),
        "protocol name is not \"BitTorrent protocol\""
    );
}

#[test]
fn info_hash_mismatch_message() {
    assert_eq!(
        HandshakeError::InfoHashMismatch.to_string(),
        "peer sent a different info-hash"
    );
}

#[test]
fn connection_error_shows_handshake_error() {
    let error = ConnectionError::from(HandshakeError::InvalidProtocol);
    assert_eq!(
        error.to_string(),
        "protocol name is not \"BitTorrent protocol\""
    );
}

#[test]
fn connection_error_wraps_io_error() {
    let io = std::io::Error::from(std::io::ErrorKind::ConnectionRefused);
    let error = ConnectionError::from(io);
    assert!(matches!(error, ConnectionError::Io(_)));
    assert_eq!(error.to_string(), "peer connection failed");
}

#[test]
fn timeout_message() {
    assert_eq!(
        ConnectionError::Timeout.to_string(),
        "peer did not answer in time"
    );
}

#[test]
fn too_long_message() {
    let error = MessageError::TooLong {
        len: 200_000,
        max: 131_072,
    };
    assert_eq!(
        error.to_string(),
        "message length 200000 is larger than the limit of 131072 bytes"
    );
}

#[test]
fn unknown_id_message() {
    assert_eq!(
        MessageError::UnknownId(20).to_string(),
        "unknown message id 20"
    );
}

#[test]
fn wrong_length_message() {
    let error = MessageError::WrongLength { id: 4, len: 3 };
    assert_eq!(error.to_string(), "message id 4 cannot be 3 bytes long");
}

#[test]
fn connection_error_shows_message_error() {
    let error = ConnectionError::from(MessageError::UnknownId(20));
    assert_eq!(error.to_string(), "unknown message id 20");
}

#[test]
fn closed_message() {
    assert_eq!(
        ConnectionError::Closed.to_string(),
        "peer closed the connection"
    );
}
