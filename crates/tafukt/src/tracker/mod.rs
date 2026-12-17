//! Announcing to trackers to find peers for a torrent.

mod client;
mod error;
mod peer_id;
mod request;
mod response;
pub(crate) mod udp;
mod udp_client;

pub use client::announce;
pub use error::{ClientError, TrackerError};
pub use peer_id::PeerId;
pub use request::{AnnounceRequest, Event};
pub use response::AnnounceResponse;
pub use udp_client::announce_udp;

#[cfg(test)]
mod tests;
