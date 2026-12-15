//! The parameters of an announce and the URL built from them.

use std::fmt::Write;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_encode};

use crate::{InfoHash, PeerId};

/// Bytes that go into a query string as they are. Every other byte is written as `%XX`.
const UNRESERVED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

/// Room for the query string after the base URL: the longest possible query is 268 bytes,
/// with every id byte encoded and every number at its maximum.
const QUERY_CAPACITY: usize = 272;

/// A change in the download that the client reports to the tracker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Event {
    /// The download has just started.
    Started,
    /// The client is shutting down or removing the torrent.
    Stopped,
    /// The download has finished. Not sent if the torrent was complete when it started.
    Completed,
}

impl Event {
    /// Returns the value of the `event` parameter for this event.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Stopped => "stopped",
            Self::Completed => "completed",
        }
    }
}

/// The parameters of an announce, which tells a tracker about this client and asks it for
/// peers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnounceRequest {
    /// The torrent being announced.
    pub info_hash: InfoHash,
    /// The id of this client.
    pub peer_id: PeerId,
    /// The port this client listens on for peer connections.
    pub port: u16,
    /// Bytes uploaded since the `started` event.
    pub uploaded: u64,
    /// Bytes downloaded since the `started` event.
    pub downloaded: u64,
    /// Bytes still needed to complete the download.
    pub left: u64,
    /// The change to report, or `None` for a regular announce.
    pub event: Option<Event>,
    /// How many peers to ask for, or `None` to let the tracker choose.
    pub num_want: Option<u32>,
}

impl AnnounceRequest {
    /// Builds the announce URL for an HTTP tracker at `base`.
    ///
    /// The parameters are appended with `&` if `base` already has a query, such as a private
    /// tracker's passkey, and with `?` otherwise. Compact peer lists are always requested.
    #[must_use]
    pub fn to_url(&self, base: &str) -> String {
        let mut url = String::with_capacity(base.len() + QUERY_CAPACITY);
        url.push_str(base);
        if !base.ends_with(['?', '&']) {
            url.push(if base.contains('?') { '&' } else { '?' });
        }

        url.push_str("info_hash=");
        url.extend(percent_encode(self.info_hash.as_bytes(), UNRESERVED));
        url.push_str("&peer_id=");
        url.extend(percent_encode(self.peer_id.as_bytes(), UNRESERVED));

        let _ = write!(
            url,
            "&port={}&uploaded={}&downloaded={}&left={}&compact=1",
            self.port, self.uploaded, self.downloaded, self.left
        );

        if let Some(event) = self.event {
            url.push_str("&event=");
            url.push_str(event.as_str());
        }
        if let Some(num_want) = self.num_want {
            let _ = write!(url, "&numwant={num_want}");
        }

        url
    }
}
