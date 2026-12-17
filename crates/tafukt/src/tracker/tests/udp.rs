//! Tests for building and reading UDP tracker packets.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};

use crate::tracker::udp::{
    announce_request, connect_request, parse_announce_reply, parse_connect_reply,
};
use crate::{AnnounceRequest, AnnounceResponse, Event, InfoHash, PeerId, TrackerError};

/// Connection id used by the announce tests.
const CONNECTION_ID: u64 = 0x0102_0304_0506_0708;

/// Transaction id used by every test.
const TRANSACTION_ID: u32 = 0xDEAD_BEEF;

/// Key used by the announce tests.
const KEY: u32 = 0x1122_3344;

/// Returns a request whose fields all hold different, easy-to-spot values.
fn request() -> AnnounceRequest {
    AnnounceRequest {
        info_hash: InfoHash::from_bytes([0xAA; 20]),
        peer_id: PeerId::new(*b"0123456789ab"),
        port: 6881,
        uploaded: 3,
        downloaded: 1,
        left: 2,
        event: None,
        num_want: None,
    }
}

/// Builds the announce packet for `request` with the shared test ids.
fn announce(request: &AnnounceRequest) -> Vec<u8> {
    announce_request(request, CONNECTION_ID, TRANSACTION_ID, KEY)
}

/// Returns the `len` bytes of `packet` that start at `start`.
fn field(packet: &[u8], start: usize, len: usize) -> &[u8] {
    packet.get(start..start + len).unwrap_or_default()
}

/// Reads the big-endian `u32` at `start`.
fn u32_at(packet: &[u8], start: usize) -> u32 {
    u32::from_be_bytes(field(packet, start, 4).try_into().unwrap())
}

/// Reads the big-endian `i32` at `start`.
fn i32_at(packet: &[u8], start: usize) -> i32 {
    i32::from_be_bytes(field(packet, start, 4).try_into().unwrap())
}

/// Reads the big-endian `u64` at `start`.
fn u64_at(packet: &[u8], start: usize) -> u64 {
    u64::from_be_bytes(field(packet, start, 8).try_into().unwrap())
}

#[test]
fn connect_request_is_16_bytes() {
    assert_eq!(connect_request(TRANSACTION_ID).len(), 16);
}

#[test]
fn connect_request_starts_with_protocol_id() {
    let packet = connect_request(TRANSACTION_ID);
    assert_eq!(
        field(&packet, 0, 8),
        [0x00, 0x00, 0x04, 0x17, 0x27, 0x10, 0x19, 0x80]
    );
}

#[test]
fn connect_request_has_connect_action() {
    assert_eq!(u32_at(&connect_request(TRANSACTION_ID), 8), 0);
}

#[test]
fn connect_request_ends_with_transaction_id() {
    assert_eq!(
        field(&connect_request(TRANSACTION_ID), 12, 4),
        [0xDE, 0xAD, 0xBE, 0xEF]
    );
}

#[test]
fn connect_request_exact_bytes() {
    let expected = [
        0x00, 0x00, 0x04, 0x17, 0x27, 0x10, 0x19, 0x80, // protocol id
        0x00, 0x00, 0x00, 0x00, // action: connect
        0x00, 0x00, 0x00, 0x2A, // transaction id
    ];
    assert_eq!(connect_request(42), expected);
}

#[test]
fn connect_request_does_not_reallocate() {
    let packet = connect_request(TRANSACTION_ID);
    assert_eq!(packet.capacity(), packet.len());
}

#[test]
fn announce_request_is_98_bytes() {
    assert_eq!(announce(&request()).len(), 98);
}

#[test]
fn announce_request_does_not_reallocate() {
    let packet = announce(&request());
    assert_eq!(packet.capacity(), packet.len());
}

#[test]
fn announce_request_header() {
    let packet = announce(&request());
    assert_eq!(u64_at(&packet, 0), CONNECTION_ID);
    assert_eq!(u32_at(&packet, 8), 1);
    assert_eq!(u32_at(&packet, 12), TRANSACTION_ID);
}

#[test]
fn announce_request_ids() {
    let request = request();
    let packet = announce(&request);
    assert_eq!(field(&packet, 16, 20), request.info_hash.as_bytes());
    assert_eq!(field(&packet, 36, 20), request.peer_id.as_bytes());
}

#[test]
fn announce_request_counters_are_downloaded_left_uploaded() {
    let packet = announce(&request());
    assert_eq!(u64_at(&packet, 56), 1, "downloaded");
    assert_eq!(u64_at(&packet, 64), 2, "left");
    assert_eq!(u64_at(&packet, 72), 3, "uploaded");
}

#[test]
fn announce_request_counters_use_all_64_bits() {
    let request = AnnounceRequest {
        downloaded: u64::MAX,
        left: u64::MAX - 1,
        uploaded: 1 << 40,
        ..request()
    };
    let packet = announce(&request);
    assert_eq!(u64_at(&packet, 56), u64::MAX);
    assert_eq!(u64_at(&packet, 64), u64::MAX - 1);
    assert_eq!(u64_at(&packet, 72), 1 << 40);
}

#[test]
fn announce_request_event_codes() {
    let cases = [
        (None, 0),
        (Some(Event::Completed), 1),
        (Some(Event::Started), 2),
        (Some(Event::Stopped), 3),
    ];
    for (event, code) in cases {
        let packet = announce(&AnnounceRequest { event, ..request() });
        assert_eq!(u32_at(&packet, 80), code, "{event:?}");
    }
}

#[test]
fn announce_request_ip_is_zero() {
    assert_eq!(u32_at(&announce(&request()), 84), 0);
}

#[test]
fn announce_request_key() {
    assert_eq!(u32_at(&announce(&request()), 88), KEY);
}

#[test]
fn announce_request_num_want_default_is_minus_one() {
    let packet = announce(&request());
    assert_eq!(i32_at(&packet, 92), -1);
    assert_eq!(field(&packet, 92, 4), [0xFF; 4]);
}

#[test]
fn announce_request_num_want_is_sent() {
    let packet = announce(&AnnounceRequest {
        num_want: Some(50),
        ..request()
    });
    assert_eq!(i32_at(&packet, 92), 50);
}

#[test]
fn announce_request_num_want_zero_is_sent() {
    let packet = announce(&AnnounceRequest {
        num_want: Some(0),
        ..request()
    });
    assert_eq!(i32_at(&packet, 92), 0);
}

#[test]
fn announce_request_num_want_at_i32_max_is_kept() {
    let packet = announce(&AnnounceRequest {
        num_want: Some(i32::MAX.unsigned_abs()),
        ..request()
    });
    assert_eq!(i32_at(&packet, 92), i32::MAX);
}

#[test]
fn announce_request_num_want_above_i32_max_is_capped() {
    for num_want in [i32::MAX.unsigned_abs() + 1, u32::MAX] {
        let packet = announce(&AnnounceRequest {
            num_want: Some(num_want),
            ..request()
        });
        assert_eq!(i32_at(&packet, 92), i32::MAX, "{num_want}");
    }
}

#[test]
fn announce_request_ends_with_port() {
    let packet = announce(&request());
    assert_eq!(field(&packet, 96, 2), 6881_u16.to_be_bytes());
}

#[test]
fn announce_request_port_extremes() {
    for port in [0, 1, u16::MAX] {
        let packet = announce(&AnnounceRequest { port, ..request() });
        assert_eq!(field(&packet, 96, 2), port.to_be_bytes(), "{port}");
    }
}

#[test]
fn announce_request_exact_bytes() {
    let request = AnnounceRequest {
        event: Some(Event::Started),
        num_want: Some(50),
        ..request()
    };
    let mut expected = Vec::new();
    expected.extend_from_slice(&[0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]); // connection id
    expected.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]); // action: announce
    expected.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]); // transaction id
    expected.extend_from_slice(&[0xAA; 20]); // info-hash
    expected.extend_from_slice(b"-TF0100-0123456789ab"); // peer id
    expected.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 1]); // downloaded
    expected.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 2]); // left
    expected.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 3]); // uploaded
    expected.extend_from_slice(&[0x00, 0x00, 0x00, 0x02]); // event: started
    expected.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]); // ip: sender's address
    expected.extend_from_slice(&[0x11, 0x22, 0x33, 0x44]); // key
    expected.extend_from_slice(&[0x00, 0x00, 0x00, 0x32]); // num_want: 50
    expected.extend_from_slice(&[0x1A, 0xE1]); // port: 6881
    assert_eq!(announce(&request), expected);
}

#[test]
fn announce_request_changes_only_with_its_inputs() {
    let request = request();
    assert_eq!(announce(&request), announce(&request));
    assert_ne!(
        announce_request(&request, CONNECTION_ID, TRANSACTION_ID, KEY),
        announce_request(&request, CONNECTION_ID, TRANSACTION_ID + 1, KEY)
    );
    assert_ne!(
        announce_request(&request, CONNECTION_ID, TRANSACTION_ID, KEY),
        announce_request(&request, CONNECTION_ID + 1, TRANSACTION_ID, KEY)
    );
}

/// Returns a reply header: `action` then `transaction_id`, both big-endian.
fn header(action: u32, transaction_id: u32) -> Vec<u8> {
    let mut packet = action.to_be_bytes().to_vec();
    packet.extend_from_slice(&transaction_id.to_be_bytes());
    packet
}

/// Returns a connect reply carrying `connection_id`.
fn connect_reply(transaction_id: u32, connection_id: u64) -> Vec<u8> {
    let mut packet = header(0, transaction_id);
    packet.extend_from_slice(&connection_id.to_be_bytes());
    packet
}

/// Returns an announce reply with an interval of 1800 s, 5 leechers, 7 seeders and `peers`
/// as the raw peer list.
fn announce_reply(transaction_id: u32, peers: &[u8]) -> Vec<u8> {
    let mut packet = header(1, transaction_id);
    packet.extend_from_slice(&1800_u32.to_be_bytes());
    packet.extend_from_slice(&5_u32.to_be_bytes());
    packet.extend_from_slice(&7_u32.to_be_bytes());
    packet.extend_from_slice(peers);
    packet
}

/// Returns an error reply carrying `message`.
fn error_reply(transaction_id: u32, message: &[u8]) -> Vec<u8> {
    let mut packet = header(3, transaction_id);
    packet.extend_from_slice(message);
    packet
}

/// Parses `packet` as an announce reply from an IPv4 tracker.
fn parse_v4(packet: &[u8]) -> Result<Option<AnnounceResponse>, TrackerError> {
    parse_announce_reply(packet, TRANSACTION_ID, false)
}

/// Parses `packet` as an announce reply from an IPv6 tracker.
fn parse_v6(packet: &[u8]) -> Result<Option<AnnounceResponse>, TrackerError> {
    parse_announce_reply(packet, TRANSACTION_ID, true)
}

#[test]
fn connect_reply_gives_connection_id() {
    let packet = connect_reply(TRANSACTION_ID, CONNECTION_ID);
    assert_eq!(
        parse_connect_reply(&packet, TRANSACTION_ID),
        Ok(Some(CONNECTION_ID))
    );
}

#[test]
fn connect_reply_exact_bytes() {
    let packet = [
        0x00, 0x00, 0x00, 0x00, // action: connect
        0xDE, 0xAD, 0xBE, 0xEF, // transaction id
        0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, // connection id
    ];
    assert_eq!(
        parse_connect_reply(&packet, TRANSACTION_ID),
        Ok(Some(CONNECTION_ID))
    );
}

#[test]
fn connect_reply_ignores_trailing_bytes() {
    let mut packet = connect_reply(TRANSACTION_ID, CONNECTION_ID);
    packet.extend_from_slice(&[0xFF; 10]);
    assert_eq!(
        parse_connect_reply(&packet, TRANSACTION_ID),
        Ok(Some(CONNECTION_ID))
    );
}

#[test]
fn connect_reply_extreme_connection_ids() {
    for id in [0, 1, u64::MAX] {
        let packet = connect_reply(TRANSACTION_ID, id);
        assert_eq!(
            parse_connect_reply(&packet, TRANSACTION_ID),
            Ok(Some(id)),
            "{id}"
        );
    }
}

#[test]
fn connect_reply_for_other_transaction_is_ignored() {
    let packet = connect_reply(TRANSACTION_ID + 1, CONNECTION_ID);
    assert_eq!(parse_connect_reply(&packet, TRANSACTION_ID), Ok(None));
}

#[test]
fn connect_reply_short_header_is_truncated() {
    let packet = connect_reply(TRANSACTION_ID, CONNECTION_ID);
    for len in 0..8 {
        assert_eq!(
            parse_connect_reply(field(&packet, 0, len), TRANSACTION_ID),
            Err(TrackerError::Truncated {
                needed: 8,
                got: len
            }),
            "{len}"
        );
    }
}

#[test]
fn connect_reply_short_body_is_truncated() {
    let packet = connect_reply(TRANSACTION_ID, CONNECTION_ID);
    for len in 8..16 {
        assert_eq!(
            parse_connect_reply(field(&packet, 0, len), TRANSACTION_ID),
            Err(TrackerError::Truncated {
                needed: 16,
                got: len
            }),
            "{len}"
        );
    }
}

#[test]
fn connect_reply_short_body_for_other_transaction_is_ignored() {
    let packet = header(0, TRANSACTION_ID + 1);
    assert_eq!(parse_connect_reply(&packet, TRANSACTION_ID), Ok(None));
}

#[test]
fn connect_reply_with_announce_action_is_rejected() {
    let mut packet = header(1, TRANSACTION_ID);
    packet.extend_from_slice(&CONNECTION_ID.to_be_bytes());
    assert_eq!(
        parse_connect_reply(&packet, TRANSACTION_ID),
        Err(TrackerError::UnexpectedAction {
            expected: 0,
            got: 1
        })
    );
}

#[test]
fn connect_reply_with_unknown_action_is_rejected() {
    for action in [2, 4, u32::MAX] {
        let packet = header(action, TRANSACTION_ID);
        assert_eq!(
            parse_connect_reply(&packet, TRANSACTION_ID),
            Err(TrackerError::UnexpectedAction {
                expected: 0,
                got: action
            }),
            "{action}"
        );
    }
}

#[test]
fn error_reply_gives_failure_message() {
    let packet = error_reply(TRANSACTION_ID, b"unregistered torrent");
    let failure = TrackerError::Failure("unregistered torrent".to_owned());
    assert_eq!(
        parse_connect_reply(&packet, TRANSACTION_ID),
        Err(failure.clone())
    );
    assert_eq!(parse_v4(&packet), Err(failure.clone()));
    assert_eq!(parse_v6(&packet), Err(failure));
}

#[test]
fn error_reply_with_empty_message() {
    let packet = error_reply(TRANSACTION_ID, b"");
    assert_eq!(
        parse_connect_reply(&packet, TRANSACTION_ID),
        Err(TrackerError::Failure(String::new()))
    );
}

#[test]
fn error_reply_with_invalid_utf8_is_kept_lossily() {
    let packet = error_reply(TRANSACTION_ID, b"bad \xFF byte");
    assert_eq!(
        parse_v4(&packet),
        Err(TrackerError::Failure("bad \u{FFFD} byte".to_owned()))
    );
}

#[test]
fn error_reply_for_other_transaction_is_ignored() {
    let packet = error_reply(TRANSACTION_ID + 1, b"not for you");
    assert_eq!(parse_connect_reply(&packet, TRANSACTION_ID), Ok(None));
    assert_eq!(parse_v4(&packet), Ok(None));
}

#[test]
fn announce_reply_without_peers() {
    let response = parse_v4(&announce_reply(TRANSACTION_ID, &[]))
        .unwrap()
        .unwrap();
    assert_eq!(response.interval(), 1800);
    assert_eq!(response.peers(), []);
}

#[test]
fn announce_reply_counts_leechers_then_seeders() {
    let response = parse_v4(&announce_reply(TRANSACTION_ID, &[]))
        .unwrap()
        .unwrap();
    assert_eq!(response.incomplete(), Some(5), "leechers");
    assert_eq!(response.complete(), Some(7), "seeders");
}

#[test]
fn announce_reply_has_no_http_only_fields() {
    let response = parse_v4(&announce_reply(TRANSACTION_ID, &[]))
        .unwrap()
        .unwrap();
    assert_eq!(response.min_interval(), None);
    assert_eq!(response.tracker_id(), None);
    assert_eq!(response.warning(), None);
}

#[test]
fn announce_reply_ipv4_peers() {
    let peers = [10, 0, 0, 1, 0x1A, 0xE1, 192, 168, 1, 2, 0x00, 0x50];
    let response = parse_v4(&announce_reply(TRANSACTION_ID, &peers))
        .unwrap()
        .unwrap();
    assert_eq!(
        response.peers(),
        [
            SocketAddr::from((Ipv4Addr::new(10, 0, 0, 1), 6881)),
            SocketAddr::from((Ipv4Addr::new(192, 168, 1, 2), 80)),
        ]
    );
}

#[test]
fn announce_reply_ipv6_peers() {
    let mut peers = Ipv6Addr::LOCALHOST.octets().to_vec();
    peers.extend_from_slice(&6881_u16.to_be_bytes());
    let response = parse_v6(&announce_reply(TRANSACTION_ID, &peers))
        .unwrap()
        .unwrap();
    assert_eq!(
        response.peers(),
        [SocketAddr::from((Ipv6Addr::LOCALHOST, 6881))]
    );
}

#[test]
fn announce_reply_many_peers() {
    let peers = [1_u8; 6 * 1000];
    let response = parse_v4(&announce_reply(TRANSACTION_ID, &peers))
        .unwrap()
        .unwrap();
    assert_eq!(response.peers().len(), 1000);
}

#[test]
fn announce_reply_bad_ipv4_peer_length() {
    for len in [1, 5, 7, 17] {
        let packet = announce_reply(TRANSACTION_ID, &vec![0; len]);
        assert_eq!(
            parse_v4(&packet),
            Err(TrackerError::InvalidPeers { len }),
            "{len}"
        );
    }
}

#[test]
fn announce_reply_bad_ipv6_peer_length() {
    for len in [1, 6, 12, 17, 19] {
        let packet = announce_reply(TRANSACTION_ID, &vec![0; len]);
        assert_eq!(
            parse_v6(&packet),
            Err(TrackerError::InvalidPeers6 { len }),
            "{len}"
        );
    }
}

#[test]
fn announce_reply_extreme_numbers() {
    let mut packet = header(1, TRANSACTION_ID);
    packet.extend_from_slice(&[0xFF; 12]);
    let response = parse_v4(&packet).unwrap().unwrap();
    assert_eq!(response.interval(), u32::MAX);
    assert_eq!(response.complete(), Some(u32::MAX));
    assert_eq!(response.incomplete(), Some(u32::MAX));
}

#[test]
fn announce_reply_for_other_transaction_is_ignored() {
    let packet = announce_reply(TRANSACTION_ID + 1, &[0; 6]);
    assert_eq!(parse_v4(&packet), Ok(None));
}

#[test]
fn short_announce_reply_for_other_transaction_is_ignored() {
    let packet = header(1, TRANSACTION_ID + 1);
    assert_eq!(parse_v4(&packet), Ok(None));
}

#[test]
fn announce_reply_short_header_is_truncated() {
    let packet = announce_reply(TRANSACTION_ID, &[]);
    for len in 0..8 {
        assert_eq!(
            parse_v4(field(&packet, 0, len)),
            Err(TrackerError::Truncated {
                needed: 8,
                got: len
            }),
            "{len}"
        );
    }
}

#[test]
fn announce_reply_short_body_is_truncated() {
    let packet = announce_reply(TRANSACTION_ID, &[]);
    for len in 8..20 {
        assert_eq!(
            parse_v4(field(&packet, 0, len)),
            Err(TrackerError::Truncated {
                needed: 20,
                got: len
            }),
            "{len}"
        );
    }
}

#[test]
fn announce_reply_with_connect_action_is_rejected() {
    let packet = connect_reply(TRANSACTION_ID, CONNECTION_ID);
    assert_eq!(
        parse_v4(&packet),
        Err(TrackerError::UnexpectedAction {
            expected: 1,
            got: 0
        })
    );
}

#[test]
fn parsers_never_panic_on_garbage() {
    let mut packet = Vec::new();
    for byte in 0..=255_u8 {
        packet.push(byte.wrapping_mul(37));
        for transaction_id in [0, TRANSACTION_ID] {
            let _ = parse_connect_reply(&packet, transaction_id);
            let _ = parse_announce_reply(&packet, transaction_id, false);
            let _ = parse_announce_reply(&packet, transaction_id, true);
        }
    }
}
