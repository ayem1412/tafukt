//! Tests for the messages of the peer errors.

use crate::{ConnectionError, HandshakeError};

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
