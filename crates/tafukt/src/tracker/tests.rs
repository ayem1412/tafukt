use super::{AnnounceRequest, AnnounceResponse, ClientError, Event, PeerId, TrackerError};
use crate::DecodeError;

mod peer_id {
    use super::PeerId;

    #[test]
    fn new_starts_with_client_prefix() {
        let id = PeerId::new([0; 12]);
        assert_eq!(id.as_bytes().get(..8), Some(&b"-TF0100-"[..]));
    }

    #[test]
    fn new_ends_with_random_bytes() {
        let random = *b"abcdefghijkl";
        let id = PeerId::new(random);
        assert_eq!(id.as_bytes().get(8..), Some(&random[..]));
    }

    #[test]
    fn new_builds_exact_id() {
        let id = PeerId::new(*b"0123456789ab");
        assert_eq!(id.as_bytes(), b"-TF0100-0123456789ab");
    }

    #[test]
    fn new_keeps_non_ascii_bytes() {
        let id = PeerId::new([0xff; 12]);
        assert_eq!(id.as_bytes().get(8..), Some(&[0xff; 12][..]));
    }

    #[test]
    fn same_random_gives_equal_ids() {
        assert_eq!(PeerId::new([7; 12]), PeerId::new([7; 12]));
        assert_ne!(PeerId::new([7; 12]), PeerId::new([8; 12]));
    }

    #[test]
    fn generate_keeps_prefix() {
        let id = PeerId::generate();
        assert_eq!(id.as_bytes().get(..8), Some(&b"-TF0100-"[..]));
    }

    #[test]
    fn generate_gives_different_ids() {
        let ids: std::collections::HashSet<PeerId> = (0..32).map(|_| PeerId::generate()).collect();
        assert_eq!(ids.len(), 32);
    }

    #[test]
    fn is_copy() {
        let id = PeerId::new([1; 12]);
        let copy = id;
        assert_eq!(id, copy);
    }
}

mod errors {
    use super::{ClientError, DecodeError, TrackerError};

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
}

mod request {
    use super::{AnnounceRequest, Event, PeerId};
    use crate::InfoHash;

    const BASE: &str = "http://t.example/announce";

    fn request() -> AnnounceRequest {
        AnnounceRequest {
            info_hash: InfoHash::from_bytes([0x12; 20]),
            peer_id: PeerId::new(*b"0123456789ab"),
            port: 6881,
            uploaded: 0,
            downloaded: 0,
            left: 0,
            event: None,
            num_want: None,
        }
    }

    fn query(url: &str) -> &str {
        url.split_once(['?', '&']).map_or("", |(_, query)| query)
    }

    #[test]
    fn builds_exact_url() {
        let expected = format!(
            "{BASE}?info_hash={}&peer_id=-TF0100-0123456789ab&port=6881\
             &uploaded=0&downloaded=0&left=0&compact=1",
            "%12".repeat(20)
        );
        assert_eq!(request().to_url(BASE), expected);
    }

    #[test]
    fn always_asks_for_compact_peers() {
        assert!(request().to_url(BASE).contains("&compact=1"));
    }

    #[test]
    fn parameters_come_in_order() {
        let url = request().to_url(BASE);
        let names: Vec<&str> = query(&url)
            .split('&')
            .filter_map(|pair| pair.split_once('=').map(|(name, _)| name))
            .collect();
        assert_eq!(
            names,
            [
                "info_hash",
                "peer_id",
                "port",
                "uploaded",
                "downloaded",
                "left",
                "compact"
            ]
        );
    }

    #[test]
    fn appends_to_existing_query_with_ampersand() {
        let url = request().to_url("http://t.example/announce?passkey=abc");
        assert!(url.starts_with("http://t.example/announce?passkey=abc&info_hash="));
        assert_eq!(url.matches('?').count(), 1);
    }

    #[test]
    fn base_ending_with_question_mark_gets_no_extra_separator() {
        let url = request().to_url("http://t.example/announce?");
        assert!(url.starts_with("http://t.example/announce?info_hash="));
    }

    #[test]
    fn base_ending_with_ampersand_gets_no_extra_separator() {
        let url = request().to_url("http://t.example/announce?passkey=abc&");
        assert!(url.starts_with("http://t.example/announce?passkey=abc&info_hash="));
    }

    #[test]
    fn empty_base_gives_bare_query() {
        assert!(request().to_url("").starts_with("?info_hash="));
    }

    #[test]
    fn encodes_every_reserved_byte() {
        let mut bytes = [0; 20];
        for (byte, value) in bytes.iter_mut().zip(b" !\"#$%&'()*+,/:;=?@[]") {
            *byte = *value;
        }
        let url = AnnounceRequest {
            info_hash: InfoHash::from_bytes(bytes),
            ..request()
        }
        .to_url(BASE);
        assert!(
            url.contains("info_hash=%20%21%22%23%24%25%26%27%28%29%2A%2B%2C%2F%3A%3B%3D%3F%40%5B&")
        );
    }

    #[test]
    fn keeps_unreserved_bytes() {
        let url = AnnounceRequest {
            info_hash: InfoHash::from_bytes(*b"azAZ09-_.~azAZ09-_.~"),
            ..request()
        }
        .to_url(BASE);
        assert!(url.contains("info_hash=azAZ09-_.~azAZ09-_.~&"));
    }

    #[test]
    fn encodes_high_and_control_bytes_in_uppercase_hex() {
        let url = AnnounceRequest {
            info_hash: InfoHash::from_bytes([
                0x00, 0x0a, 0x7f, 0x80, 0xab, 0xff, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ]),
            ..request()
        }
        .to_url(BASE);
        assert!(url.contains("info_hash=%00%0A%7F%80%AB%FF%00"));
    }

    #[test]
    fn every_byte_value_round_trips() {
        for value in 0..=u8::MAX {
            let url = AnnounceRequest {
                info_hash: InfoHash::from_bytes([value; 20]),
                ..request()
            }
            .to_url(BASE);
            let encoded = query(&url)
                .split('&')
                .find_map(|pair| pair.strip_prefix("info_hash="))
                .unwrap_or_default();
            let decoded: Vec<u8> = percent_encoding::percent_decode_str(encoded).collect();
            assert_eq!(decoded, [value; 20], "byte {value:#04x}");
        }
    }

    #[test]
    fn encodes_peer_id_bytes() {
        let url = AnnounceRequest {
            peer_id: PeerId::new([0xff; 12]),
            ..request()
        }
        .to_url(BASE);
        assert!(url.contains(&format!("&peer_id=-TF0100-{}&", "%FF".repeat(12))));
    }

    #[test]
    fn writes_counters_in_decimal() {
        let url = AnnounceRequest {
            port: 51413,
            uploaded: 1,
            downloaded: 22,
            left: 333,
            ..request()
        }
        .to_url(BASE);
        assert!(url.contains("&port=51413&uploaded=1&downloaded=22&left=333&"));
    }

    #[test]
    fn writes_largest_values() {
        let url = AnnounceRequest {
            port: u16::MAX,
            uploaded: u64::MAX,
            downloaded: u64::MAX,
            left: u64::MAX,
            num_want: Some(u32::MAX),
            ..request()
        }
        .to_url(BASE);
        assert!(url.contains(&format!(
            "&port=65535&uploaded={max}&downloaded={max}&left={max}&compact=1&numwant=4294967295",
            max = u64::MAX
        )));
    }

    #[test]
    fn leaves_out_event_and_num_want_when_unset() {
        let url = request().to_url(BASE);
        assert!(!url.contains("event="));
        assert!(!url.contains("numwant="));
        assert!(url.ends_with("&compact=1"));
    }

    #[test]
    fn adds_each_event() {
        for (event, name) in [
            (Event::Started, "started"),
            (Event::Stopped, "stopped"),
            (Event::Completed, "completed"),
        ] {
            let url = AnnounceRequest {
                event: Some(event),
                ..request()
            }
            .to_url(BASE);
            assert!(url.ends_with(&format!("&compact=1&event={name}")), "{url}");
        }
    }

    #[test]
    fn adds_num_want() {
        let url = AnnounceRequest {
            num_want: Some(50),
            ..request()
        }
        .to_url(BASE);
        assert!(url.ends_with("&compact=1&numwant=50"));
    }

    #[test]
    fn event_comes_before_num_want() {
        let url = AnnounceRequest {
            event: Some(Event::Started),
            num_want: Some(0),
            ..request()
        }
        .to_url(BASE);
        assert!(url.ends_with("&compact=1&event=started&numwant=0"));
    }

    #[test]
    fn event_names_match_the_spec() {
        assert_eq!(Event::Started.as_str(), "started");
        assert_eq!(Event::Stopped.as_str(), "stopped");
        assert_eq!(Event::Completed.as_str(), "completed");
    }

    #[test]
    fn url_fits_in_initial_capacity() {
        let url = AnnounceRequest {
            info_hash: InfoHash::from_bytes([0xff; 20]),
            peer_id: PeerId::new([0xff; 12]),
            port: u16::MAX,
            uploaded: u64::MAX,
            downloaded: u64::MAX,
            left: u64::MAX,
            event: Some(Event::Completed),
            num_want: Some(u32::MAX),
        }
        .to_url(BASE);
        assert!(url.len() <= BASE.len() + 272, "{} bytes", url.len());
    }
}

mod response {
    use std::net::{Ipv4Addr, SocketAddrV4};

    use super::{AnnounceResponse, TrackerError};

    fn parse(data: &[u8]) -> Result<AnnounceResponse, TrackerError> {
        AnnounceResponse::from_bytes(data)
    }

    fn peer(a: u8, b: u8, c: u8, d: u8, port: u16) -> SocketAddrV4 {
        SocketAddrV4::new(Ipv4Addr::new(a, b, c, d), port)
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
        let data =
            b"d8:intervali1800e5:peers0:6:peers66:\x00\x00\x00\x00\x00\x0010:zz unknownli1eee";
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
}
