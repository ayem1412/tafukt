//! Announce-list tiers, as defined by BEP 12.

use rand::{Rng, seq::SliceRandom};

use crate::Metainfo;

/// The trackers of a torrent, grouped in tiers and in the order to try them.
///
/// Tiers are tried first to last. Inside a tier the trackers are shuffled once when the list is
/// built, and a tracker that answers moves to the front of its tier so it is tried first next
/// time.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tiers(
    /// Tracker URLs, one inner list per tier. No tier and no URL is empty.
    pub(crate) Vec<Vec<String>>,
);

impl Tiers {
    /// Builds the tiers from a torrent's `announce` URL and `announce-list`, shuffling each tier.
    ///
    /// Empty URLs and empty tiers are dropped. When no tier is left, `announce` becomes the only
    /// tier, unless it is missing or empty too.
    #[must_use]
    pub fn new(announce: Option<&str>, announce_list: &[Vec<String>]) -> Self {
        Self::with_rng(announce, announce_list, &mut rand::rng())
    }

    /// Builds the tiers like [`Tiers::new`], shuffling with `rng`.
    pub(crate) fn with_rng<R: Rng + ?Sized>(
        announce: Option<&str>,
        announce_list: &[Vec<String>],
        rng: &mut R,
    ) -> Self {
        let mut tiers: Vec<Vec<String>> = announce_list
            .iter()
            .map(|tier| {
                tier.iter()
                    .filter(|url| !url.is_empty())
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .filter(|tier| !tier.is_empty())
            .collect();

        if tiers.is_empty()
            && let Some(url) = announce
            && !url.is_empty()
        {
            tiers.push(vec![url.to_owned()]);
        }

        for tier in &mut tiers {
            tier.shuffle(rng);
        }

        Self(tiers)
    }

    /// Builds the tiers of `metainfo`, shuffling each tier.
    #[must_use]
    pub fn from_metainfo(metainfo: &Metainfo) -> Self {
        Self::new(metainfo.announce(), metainfo.announce_list())
    }

    /// Returns `true` if there is no tracker to announce to.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns the tiers in the order they are tried.
    #[must_use]
    pub fn tiers(&self) -> &[Vec<String>] {
        &self.0
    }

    /// Moves the tracker at `index` in tier `tier` to the front of that tier.
    ///
    /// Does nothing if either position is out of range.
    pub(crate) fn promote(&mut self, tier: usize, index: usize) {
        let Some(urls) = self.0.get_mut(tier) else {
            return;
        };
        if index >= urls.len() {
            return;
        }

        let url = urls.remove(index);
        urls.insert(0, url);
    }
}
