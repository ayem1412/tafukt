//! Announcing to trackers to find peers for a torrent.

mod client;
mod error;
mod peer_id;
mod request;
mod response;
mod tiered;
mod tiers;
pub(crate) mod udp;
mod udp_client;

pub use client::announce_http;
pub use error::{AnnounceError, ClientError, TrackerError, TrackerFailure};
pub use peer_id::PeerId;
pub use request::{AnnounceRequest, Event};
pub use response::AnnounceResponse;
pub use tiered::announce;
pub use tiers::Tiers;
pub use udp_client::announce_udp;

#[cfg(test)]
mod tests;
