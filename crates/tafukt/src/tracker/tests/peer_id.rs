//! Tests for building and generating peer ids.

use crate::PeerId;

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

#[test]
fn from_bytes_keeps_all_bytes() {
    let id = PeerId::from_bytes(*b"-qB4650-abcdefghijkl");
    assert_eq!(id.as_bytes(), b"-qB4650-abcdefghijkl");
}

#[test]
fn from_bytes_matches_new() {
    assert_eq!(
        PeerId::from_bytes(*b"-TF0100-0123456789ab"),
        PeerId::new(*b"0123456789ab")
    );
}

#[test]
fn from_bytes_keeps_non_ascii_bytes() {
    let id = PeerId::from_bytes([0xff; 20]);
    assert_eq!(id.as_bytes(), &[0xff; 20]);
}
