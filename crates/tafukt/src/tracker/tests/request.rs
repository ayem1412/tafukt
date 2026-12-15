//! Tests for building announce URLs.

use crate::{AnnounceRequest, Event, InfoHash, PeerId};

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
