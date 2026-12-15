//! Tests for the tracker error types and their messages.

use crate::{ClientError, DecodeError, TrackerError};

#[test]
fn tracker_error_messages() {
    assert_eq!(
        TrackerError::MissingField("interval").to_string(),
        "missing field \"interval\""
    );
    assert_eq!(
        TrackerError::WrongType("peers").to_string(),
        "field \"peers\" has the wrong type"
    );
    assert_eq!(
        TrackerError::InvalidValue("interval").to_string(),
        "field \"interval\" has an invalid value"
    );
    assert_eq!(
        TrackerError::Failure("unregistered torrent".to_owned()).to_string(),
        "tracker refused the announce: unregistered torrent"
    );
    assert_eq!(
        TrackerError::InvalidPeers { len: 7 }.to_string(),
        "peers length 7 is not a multiple of 6"
    );
    assert_eq!(
        TrackerError::InvalidPeers6 { len: 17 }.to_string(),
        "peers6 length 17 is not a multiple of 18"
    );
    assert_eq!(
        TrackerError::UnsupportedPeerList.to_string(),
        "tracker sent a non-compact peer list"
    );
}

#[test]
fn tracker_error_from_decode_error() {
    let decode = DecodeError::UnexpectedEof { pos: 0 };
    let error = TrackerError::from(decode);
    assert_eq!(error, TrackerError::Bencode(decode));
    assert_eq!(error.to_string(), "invalid bencode");
}

#[test]
fn tracker_error_source_is_decode_error() {
    let error = TrackerError::from(DecodeError::UnexpectedEof { pos: 0 });
    assert!(std::error::Error::source(&error).is_some());
}

#[test]
fn client_error_from_tracker_error_is_transparent() {
    let error = ClientError::from(TrackerError::UnsupportedPeerList);
    assert!(matches!(
        error,
        ClientError::Tracker(TrackerError::UnsupportedPeerList)
    ));
    assert_eq!(error.to_string(), "tracker sent a non-compact peer list");
}

#[test]
fn client_error_too_large_message() {
    let error = ClientError::ResponseTooLarge { limit: 1_048_576 };
    assert_eq!(error.to_string(), "response is larger than 1048576 bytes");
}
