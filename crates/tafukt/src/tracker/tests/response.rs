//! Tests for parsing tracker responses, valid and malformed.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};

use crate::{AnnounceResponse, TrackerError};

fn parse(data: &[u8]) -> Result<AnnounceResponse, TrackerError> {
    AnnounceResponse::from_bytes(data)
}

fn peer(a: u8, b: u8, c: u8, d: u8, port: u16) -> SocketAddr {
    SocketAddr::from((Ipv4Addr::new(a, b, c, d), port))
}

fn peer6(address: &str, port: u16) -> SocketAddr {
    SocketAddr::from((address.parse::<Ipv6Addr>().unwrap(), port))
}

fn compact6(address: &str, port: u16) -> [u8; 18] {
    let mut entry = [0; 18];
    let bytes = address.parse::<Ipv6Addr>().unwrap().octets();
    for (slot, value) in entry
        .iter_mut()
        .zip(bytes.iter().chain(&port.to_be_bytes()))
    {
        *slot = *value;
    }
    entry
}

fn push_bytes(data: &mut Vec<u8>, bytes: &[u8]) {
    data.extend_from_slice(bytes.len().to_string().as_bytes());
    data.push(b':');
    data.extend_from_slice(bytes);
}

fn with_peers6(peers6: &[u8]) -> Vec<u8> {
    let mut data = b"d8:intervali1800e6:peers6".to_vec();
    push_bytes(&mut data, peers6);
    data.push(b'e');
    data
}

fn with_both(peers: &[u8], peers6: &[u8]) -> Vec<u8> {
    let mut data = b"d8:intervali1800e5:peers".to_vec();
    push_bytes(&mut data, peers);
    data.extend_from_slice(b"6:peers6");
    push_bytes(&mut data, peers6);
    data.push(b'e');
    data
}

fn with_peers(peers: &[u8]) -> Vec<u8> {
    let mut data = b"d8:intervali1800e5:peers".to_vec();
    data.extend_from_slice(peers.len().to_string().as_bytes());
    data.push(b':');
    data.extend_from_slice(peers);
    data.push(b'e');
    data
}

#[test]
fn parses_minimal_response() {
    let response = parse(b"d8:intervali1800e5:peers0:e").unwrap();
    assert_eq!(response.interval(), 1800);
    assert_eq!(response.min_interval(), None);
    assert_eq!(response.complete(), None);
    assert_eq!(response.incomplete(), None);
    assert_eq!(response.tracker_id(), None);
    assert_eq!(response.warning(), None);
    assert_eq!(response.peers(), []);
}

#[test]
fn parses_full_response() {
    let data = b"d8:completei12e10:incompletei34e8:intervali1800e12:min intervali60e\
        5:peers12:\xc0\xa8\x01\x02\x1a\xe1\x0a\x00\x00\x01\xc8\xd5\
        10:tracker id3:abc15:warning message4:slowe";
    let response = parse(data).unwrap();
    assert_eq!(response.interval(), 1800);
    assert_eq!(response.min_interval(), Some(60));
    assert_eq!(response.complete(), Some(12));
    assert_eq!(response.incomplete(), Some(34));
    assert_eq!(response.tracker_id(), Some(&b"abc"[..]));
    assert_eq!(response.warning(), Some("slow"));
    assert_eq!(
        response.peers(),
        [peer(192, 168, 1, 2, 6881), peer(10, 0, 0, 1, 51413)]
    );
}

#[test]
fn ignores_unknown_keys() {
    let data = b"d8:intervali1800e5:peers0:5:peerx3:abc10:zz unknownli1eee";
    assert_eq!(parse(data).unwrap().interval(), 1800);
}

#[test]
fn missing_peers_gives_empty_list() {
    assert_eq!(parse(b"d8:intervali1800ee").unwrap().peers(), []);
}

#[test]
fn peer_port_is_big_endian() {
    let response = parse(&with_peers(&[1, 2, 3, 4, 0x01, 0x02])).unwrap();
    assert_eq!(response.peers(), [peer(1, 2, 3, 4, 0x0102)]);
}

#[test]
fn peer_extremes() {
    let response = parse(&with_peers(&[
        0, 0, 0, 0, 0, 0, 255, 255, 255, 255, 255, 255,
    ]))
    .unwrap();
    assert_eq!(
        response.peers(),
        [peer(0, 0, 0, 0, 0), peer(255, 255, 255, 255, u16::MAX)]
    );
}

#[test]
fn keeps_peer_order_and_duplicates() {
    let response = parse(&with_peers(&[
        9, 9, 9, 9, 0, 1, 1, 1, 1, 1, 0, 2, 9, 9, 9, 9, 0, 1,
    ]))
    .unwrap();
    assert_eq!(
        response.peers(),
        [
            peer(9, 9, 9, 9, 1),
            peer(1, 1, 1, 1, 2),
            peer(9, 9, 9, 9, 1)
        ]
    );
}

#[test]
fn rejects_peers_not_multiple_of_six() {
    for len in [1, 5, 7, 11, 13] {
        assert_eq!(
            parse(&with_peers(&vec![0; len])),
            Err(TrackerError::InvalidPeers { len })
        );
    }
}

#[test]
fn parses_ipv6_peer() {
    let response = parse(&with_peers6(&compact6("2001:db8::1", 6881))).unwrap();
    assert_eq!(response.peers(), [peer6("2001:db8::1", 6881)]);
}

#[test]
fn ipv6_port_is_big_endian() {
    let response = parse(&with_peers6(&compact6("::1", 0x0102))).unwrap();
    assert_eq!(response.peers(), [peer6("::1", 0x0102)]);
}

#[test]
fn ipv6_peer_extremes() {
    let mut bytes = compact6("::", 0).to_vec();
    bytes.extend_from_slice(&[0xff; 18]);
    let response = parse(&with_peers6(&bytes)).unwrap();
    assert_eq!(
        response.peers(),
        [
            peer6("::", 0),
            peer6("ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", u16::MAX)
        ]
    );
}

#[test]
fn ipv4_mapped_ipv6_peer_stays_ipv6() {
    let response = parse(&with_peers6(&compact6("::ffff:1.2.3.4", 80))).unwrap();
    assert_eq!(response.peers(), [peer6("::ffff:1.2.3.4", 80)]);
    assert!(response.peers().iter().all(SocketAddr::is_ipv6));
}

#[test]
fn ipv4_peers_come_before_ipv6_peers() {
    let mut v6 = compact6("2001:db8::2", 2).to_vec();
    v6.extend_from_slice(&compact6("2001:db8::1", 1));
    let response = parse(&with_both(&[1, 1, 1, 1, 0, 1, 2, 2, 2, 2, 0, 2], &v6)).unwrap();
    assert_eq!(
        response.peers(),
        [
            peer(1, 1, 1, 1, 1),
            peer(2, 2, 2, 2, 2),
            peer6("2001:db8::2", 2),
            peer6("2001:db8::1", 1)
        ]
    );
}

#[test]
fn empty_peers6_gives_no_peers() {
    assert_eq!(parse(&with_peers6(&[])).unwrap().peers(), []);
    assert_eq!(parse(&with_both(&[], &[])).unwrap().peers(), []);
}

#[test]
fn peers6_alone_is_enough() {
    let response = parse(&with_peers6(&compact6("fe80::1", 51413))).unwrap();
    assert_eq!(response.peers().len(), 1);
}

#[test]
fn rejects_peers6_not_multiple_of_eighteen() {
    for len in [1, 6, 12, 17, 19, 35] {
        assert_eq!(
            parse(&with_peers6(&vec![0; len])),
            Err(TrackerError::InvalidPeers6 { len })
        );
    }
}

#[test]
fn bad_peers_fail_even_with_good_peers6() {
    assert_eq!(
        parse(&with_both(&[0; 7], &compact6("::1", 1))),
        Err(TrackerError::InvalidPeers { len: 7 })
    );
}

#[test]
fn bad_peers6_fail_even_with_good_peers() {
    assert_eq!(
        parse(&with_both(&[1, 2, 3, 4, 0, 1], &[0; 17])),
        Err(TrackerError::InvalidPeers6 { len: 17 })
    );
}

#[test]
fn rejects_dictionary_peers6_list() {
    let data = b"d8:intervali1800e6:peers6ld2:ip3:::14:porti6881eeee";
    assert_eq!(parse(data), Err(TrackerError::UnsupportedPeerList));
}

#[test]
fn rejects_peers6_of_wrong_type() {
    assert_eq!(
        parse(b"d8:intervali1800e6:peers6i3ee"),
        Err(TrackerError::WrongType("peers6"))
    );
    assert_eq!(
        parse(b"d8:intervali1800e6:peers6dee"),
        Err(TrackerError::WrongType("peers6"))
    );
}

#[test]
fn parses_many_ipv6_peers() {
    let bytes: Vec<u8> = (0..10_000u16)
        .flat_map(|i| compact6(&format!("2001:db8::{i:x}"), i))
        .collect();
    let response = parse(&with_peers6(&bytes)).unwrap();
    assert_eq!(response.peers().len(), 10_000);
    assert_eq!(
        response.peers().last(),
        Some(&peer6("2001:db8::270f", 9999))
    );
}

#[test]
fn rejects_dictionary_peer_list() {
    let data = b"d8:intervali1800e5:peersld2:ip7:1.2.3.44:porti6881eeee";
    assert_eq!(parse(data), Err(TrackerError::UnsupportedPeerList));
}

#[test]
fn rejects_empty_peer_list_form() {
    assert_eq!(
        parse(b"d8:intervali1800e5:peerslee"),
        Err(TrackerError::UnsupportedPeerList)
    );
}

#[test]
fn rejects_peers_of_wrong_type() {
    assert_eq!(
        parse(b"d8:intervali1800e5:peersi3ee"),
        Err(TrackerError::WrongType("peers"))
    );
    assert_eq!(
        parse(b"d8:intervali1800e5:peersdee"),
        Err(TrackerError::WrongType("peers"))
    );
}

#[test]
fn failure_reason_is_returned() {
    assert_eq!(
        parse(b"d14:failure reason20:unregistered torrente"),
        Err(TrackerError::Failure("unregistered torrent".to_owned()))
    );
}

#[test]
fn failure_wins_over_other_fields() {
    let data = b"d14:failure reason6:banned8:intervali-1e5:peers1:xe";
    assert_eq!(parse(data), Err(TrackerError::Failure("banned".to_owned())));
}

#[test]
fn failure_reason_with_invalid_utf8_is_replaced() {
    assert_eq!(
        parse(b"d14:failure reason3:a\xffbe"),
        Err(TrackerError::Failure("a\u{fffd}b".to_owned()))
    );
}

#[test]
fn empty_failure_reason_is_still_a_failure() {
    assert_eq!(
        parse(b"d14:failure reason0:e"),
        Err(TrackerError::Failure(String::new()))
    );
}

#[test]
fn rejects_failure_reason_of_wrong_type() {
    assert_eq!(
        parse(b"d14:failure reasoni1ee"),
        Err(TrackerError::WrongType("failure reason"))
    );
}

#[test]
fn requires_interval() {
    assert_eq!(
        parse(b"d5:peers0:e"),
        Err(TrackerError::MissingField("interval"))
    );
    assert_eq!(parse(b"de"), Err(TrackerError::MissingField("interval")));
}

#[test]
fn interval_limits() {
    assert_eq!(parse(b"d8:intervali0ee").unwrap().interval(), 0);
    assert_eq!(
        parse(b"d8:intervali4294967295ee").unwrap().interval(),
        u32::MAX
    );
    assert_eq!(
        parse(b"d8:intervali4294967296ee"),
        Err(TrackerError::InvalidValue("interval"))
    );
    assert_eq!(
        parse(b"d8:intervali-1ee"),
        Err(TrackerError::InvalidValue("interval"))
    );
    assert_eq!(
        parse(b"d8:intervali-9223372036854775808ee"),
        Err(TrackerError::InvalidValue("interval"))
    );
}

#[test]
fn rejects_interval_of_wrong_type() {
    assert_eq!(
        parse(b"d8:interval4:1800e"),
        Err(TrackerError::WrongType("interval"))
    );
    assert_eq!(
        parse(b"d8:intervalli1eee"),
        Err(TrackerError::WrongType("interval"))
    );
}

#[test]
fn rejects_bad_optional_integers() {
    assert_eq!(
        parse(b"d8:intervali1e12:min intervali-5ee"),
        Err(TrackerError::InvalidValue("min interval"))
    );
    assert_eq!(
        parse(b"d8:completei-1e8:intervali1ee"),
        Err(TrackerError::InvalidValue("complete"))
    );
    assert_eq!(
        parse(b"d10:incomplete1:x8:intervali1ee"),
        Err(TrackerError::WrongType("incomplete"))
    );
}

#[test]
fn warning_with_invalid_utf8_is_replaced() {
    let response = parse(b"d8:intervali1e15:warning message2:\xc3\x28e").unwrap();
    assert_eq!(response.warning(), Some("\u{fffd}("));
}

#[test]
fn rejects_warning_of_wrong_type() {
    assert_eq!(
        parse(b"d8:intervali1e15:warning messagei1ee"),
        Err(TrackerError::WrongType("warning message"))
    );
}

#[test]
fn tracker_id_keeps_raw_bytes() {
    let response = parse(b"d8:intervali1e10:tracker id3:\x00\xff\x80e").unwrap();
    assert_eq!(response.tracker_id(), Some(&[0x00, 0xff, 0x80][..]));
}

#[test]
fn rejects_tracker_id_of_wrong_type() {
    assert_eq!(
        parse(b"d8:intervali1e10:tracker idi1ee"),
        Err(TrackerError::WrongType("tracker id"))
    );
}

#[test]
fn rejects_non_dictionary_top_level() {
    for data in [&b"i1e"[..], b"4:spam", b"le", b"li1ee"] {
        assert_eq!(parse(data), Err(TrackerError::WrongType("response")));
    }
}

#[test]
fn rejects_malformed_bencode() {
    for data in [
        &b""[..],
        b"d",
        b"d8:interval",
        b"d8:intervali1800",
        b"d8:intervali1800e5:peers6:abce",
        b"d8:intervali1800eextra",
        b"d8:intervali1800eee",
        b"d5:peers0:8:intervali1ee",
        b"d8:intervali01ee",
        b"<html>404</html>",
    ] {
        assert!(
            matches!(parse(data), Err(TrackerError::Bencode(_))),
            "{:?}",
            String::from_utf8_lossy(data)
        );
    }
}

#[test]
fn rejects_huge_declared_length() {
    assert!(matches!(
        parse(b"d8:intervali1e5:peers99999999999:e"),
        Err(TrackerError::Bencode(_))
    ));
}

#[test]
fn rejects_deep_nesting() {
    let mut data = b"d8:intervali1e1:z".to_vec();
    data.extend(std::iter::repeat_n(b'l', 10_000));
    data.extend(std::iter::repeat_n(b'e', 10_000));
    data.push(b'e');
    assert!(matches!(parse(&data), Err(TrackerError::Bencode(_))));
}

#[test]
fn parses_many_peers() {
    let bytes: Vec<u8> = (0..10_000u32)
        .flat_map(|i| {
            let [_, _, hi, lo] = i.to_be_bytes();
            [10, 0, hi, lo, hi, lo]
        })
        .collect();
    let response = parse(&with_peers(&bytes)).unwrap();
    assert_eq!(response.peers().len(), 10_000);
    assert_eq!(
        response.peers().last(),
        Some(&peer(10, 0, 0x27, 0x0f, 0x270f))
    );
}
