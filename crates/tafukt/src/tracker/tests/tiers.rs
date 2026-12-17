//! Tests for building, shuffling and reordering announce-list tiers.

use rand::{SeedableRng, rngs::StdRng};

use crate::Tiers;

/// Turns string slices into an owned announce-list.
fn list(tiers: &[&[&str]]) -> Vec<Vec<String>> {
    tiers
        .iter()
        .map(|tier| tier.iter().map(|url| (*url).to_owned()).collect())
        .collect()
}

/// Builds tiers with a fixed seed so that the shuffle is repeatable.
fn seeded(announce: Option<&str>, announce_list: &[Vec<String>], seed: u64) -> Tiers {
    Tiers::with_rng(announce, announce_list, &mut StdRng::seed_from_u64(seed))
}

/// Returns a copy of every tier with its URLs sorted, to compare tiers ignoring the shuffle.
fn sorted(tiers: &Tiers) -> Vec<Vec<String>> {
    tiers
        .tiers()
        .iter()
        .map(|tier| {
            let mut tier = tier.clone();
            tier.sort();
            tier
        })
        .collect()
}

#[test]
fn default_is_empty() {
    let tiers = Tiers::default();
    assert!(tiers.is_empty());
    assert_eq!(tiers.tiers(), &[] as &[Vec<String>]);
}

#[test]
fn nothing_gives_empty_tiers() {
    assert!(Tiers::new(None, &[]).is_empty());
}

#[test]
fn empty_announce_gives_empty_tiers() {
    assert!(Tiers::new(Some(""), &[]).is_empty());
}

#[test]
fn announce_alone_is_one_tier() {
    let tiers = Tiers::new(Some("http://a/announce"), &[]);
    assert_eq!(tiers.tiers(), list(&[&["http://a/announce"]]));
}

#[test]
fn announce_list_wins_over_announce() {
    let tiers = Tiers::new(Some("http://main/announce"), &list(&[&["udp://b:80"]]));
    assert_eq!(tiers.tiers(), list(&[&["udp://b:80"]]));
}

#[test]
fn announce_used_when_list_has_only_empty_tiers() {
    let tiers = Tiers::new(Some("http://main/announce"), &list(&[&[], &[]]));
    assert_eq!(tiers.tiers(), list(&[&["http://main/announce"]]));
}

#[test]
fn announce_used_when_list_has_only_empty_urls() {
    let tiers = Tiers::new(Some("http://main/announce"), &list(&[&["", ""]]));
    assert_eq!(tiers.tiers(), list(&[&["http://main/announce"]]));
}

#[test]
fn empty_list_and_empty_announce_give_empty_tiers() {
    assert!(Tiers::new(Some(""), &list(&[&[""], &[]])).is_empty());
}

#[test]
fn empty_urls_are_dropped() {
    let tiers = Tiers::new(None, &list(&[&["", "http://a", ""]]));
    assert_eq!(tiers.tiers(), list(&[&["http://a"]]));
}

#[test]
fn empty_tiers_are_dropped() {
    let tiers = Tiers::new(None, &list(&[&[], &["http://a"], &[""], &["udp://b:1"]]));
    assert_eq!(tiers.tiers(), list(&[&["http://a"], &["udp://b:1"]]));
}

#[test]
fn tier_order_is_kept() {
    let input = list(&[&["http://1"], &["http://2"], &["http://3"]]);
    for seed in 0..20 {
        assert_eq!(seeded(None, &input, seed).tiers(), input);
    }
}

#[test]
fn shuffle_keeps_every_url_in_its_tier() {
    let input = list(&[
        &["http://a", "http://b", "http://c"],
        &["udp://d:1", "udp://e:1"],
    ]);
    for seed in 0..20 {
        let mut expected = input.clone();
        for tier in &mut expected {
            tier.sort();
        }
        assert_eq!(sorted(&seeded(None, &input, seed)), expected);
    }
}

#[test]
fn shuffle_never_mixes_tiers() {
    let input = list(&[&["http://a", "http://b"], &["http://c", "http://d"]]);
    for seed in 0..20 {
        let tiers = seeded(None, &input, seed);
        let first = tiers.tiers().first().cloned().unwrap_or_default();
        assert!(
            first
                .iter()
                .all(|url| url == "http://a" || url == "http://b")
        );
    }
}

#[test]
fn same_seed_gives_same_order() {
    let input = list(&[&["1", "2", "3", "4", "5", "6", "7", "8"]]);
    assert_eq!(seeded(None, &input, 7), seeded(None, &input, 7));
}

#[test]
fn shuffle_changes_order_for_some_seed() {
    let input = list(&[&["1", "2", "3", "4", "5", "6", "7", "8"]]);
    assert!((0..20).any(|seed| seeded(None, &input, seed).tiers() != input));
}

#[test]
fn duplicate_urls_are_kept() {
    let tiers = Tiers::new(None, &list(&[&["http://a", "http://a"]]));
    assert_eq!(tiers.tiers(), list(&[&["http://a", "http://a"]]));
}

#[test]
fn input_is_not_modified() {
    let input = list(&[&["1", "2", "3", "4"]]);
    let copy = input.clone();
    let _tiers = seeded(None, &input, 3);
    assert_eq!(input, copy);
}

#[test]
fn promote_moves_url_to_front() {
    let mut tiers = Tiers(list(&[&["a", "b", "c"]]));
    tiers.promote(0, 2);
    assert_eq!(tiers.tiers(), list(&[&["c", "a", "b"]]));
}

#[test]
fn promote_front_is_unchanged() {
    let mut tiers = Tiers(list(&[&["a", "b", "c"]]));
    tiers.promote(0, 0);
    assert_eq!(tiers.tiers(), list(&[&["a", "b", "c"]]));
}

#[test]
fn promote_only_touches_its_tier() {
    let mut tiers = Tiers(list(&[&["a", "b"], &["c", "d"]]));
    tiers.promote(1, 1);
    assert_eq!(tiers.tiers(), list(&[&["a", "b"], &["d", "c"]]));
}

#[test]
fn promote_out_of_range_tier_does_nothing() {
    let mut tiers = Tiers(list(&[&["a", "b"]]));
    tiers.promote(1, 0);
    tiers.promote(usize::MAX, 0);
    assert_eq!(tiers.tiers(), list(&[&["a", "b"]]));
}

#[test]
fn promote_out_of_range_index_does_nothing() {
    let mut tiers = Tiers(list(&[&["a", "b"]]));
    tiers.promote(0, 2);
    tiers.promote(0, usize::MAX);
    assert_eq!(tiers.tiers(), list(&[&["a", "b"]]));
}

#[test]
fn promote_on_empty_does_nothing() {
    let mut tiers = Tiers::default();
    tiers.promote(0, 0);
    assert!(tiers.is_empty());
}
