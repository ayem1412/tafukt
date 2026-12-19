//! A headless BitTorrent engine with a gRPC API.
mod bencode;
pub use bencode::DecodeError;

mod metainfo;
pub use metainfo::{FileEntry, Info, InfoHash, Metainfo, MetainfoError, ParseInfoHashError};

mod tracker;
pub use tracker::{
    AnnounceError, AnnounceRequest, AnnounceResponse, ClientError, Event, PeerId, Tiers,
    TrackerError, TrackerFailure, announce, announce_http, announce_udp,
};

mod peer;
pub use peer::{
    BlockRequest, ConnectionError, Handshake, HandshakeError, Message, MessageError,
    PeerConnection, PieceDownload, PieceError,
};

/// Entry points exposed only so the benchmarks can reach crate-private code.
///
/// Enabled by the `bench` feature. Not part of the public API.
#[cfg(feature = "bench")]
#[doc(hidden)]
pub mod bench {
    use crate::bencode;

    /// An opaque decoded bencode value.
    #[derive(Debug)]
    pub struct Value(bencode::Value);

    /// Decodes `data`, returning `None` if it is not valid bencode.
    #[inline]
    #[must_use]
    pub fn decode(data: &[u8]) -> Option<Value> {
        bencode::decode(data).ok().map(Value)
    }

    /// Encodes `value` back into bencode.
    #[inline]
    #[must_use]
    pub fn encode(value: &Value) -> Vec<u8> {
        bencode::encode(&value.0)
    }

    /// Finds `key` in the top-level dictionary of `data` and returns its raw bytes.
    ///
    /// Returns `None` if the key is missing or `data` is not valid bencode.
    #[inline]
    #[must_use]
    pub fn find_raw<'a>(data: &'a [u8], key: &[u8]) -> Option<&'a [u8]> {
        bencode::find_raw(data, key).ok().flatten()
    }

    /// Computes the info-hash of the raw bytes of an `info` dictionary.
    #[inline]
    #[must_use]
    pub fn info_hash(raw_info: &[u8]) -> crate::InfoHash {
        crate::InfoHash::from_info_bytes(raw_info)
    }

    /// Builds a UDP tracker connect request.
    #[inline]
    #[must_use]
    pub fn udp_connect_request(transaction_id: u32) -> Vec<u8> {
        crate::tracker::udp::connect_request(transaction_id)
    }

    /// Builds a UDP tracker announce request.
    #[inline]
    #[must_use]
    pub fn udp_announce_request(
        request: &crate::AnnounceRequest,
        connection_id: u64,
        transaction_id: u32,
        key: u32,
    ) -> Vec<u8> {
        crate::tracker::udp::announce_request(request, connection_id, transaction_id, key)
    }

    /// Reads a UDP tracker connect reply.
    ///
    /// # Errors
    ///
    /// Returns the parser's error for a malformed or refused reply.
    #[inline]
    pub fn udp_parse_connect_reply(
        packet: &[u8],
        transaction_id: u32,
    ) -> Result<Option<u64>, crate::TrackerError> {
        crate::tracker::udp::parse_connect_reply(packet, transaction_id)
    }

    /// Reads a UDP tracker announce reply.
    ///
    /// # Errors
    ///
    /// Returns the parser's error for a malformed or refused reply.
    #[inline]
    pub fn udp_parse_announce_reply(
        packet: &[u8],
        transaction_id: u32,
        ipv6: bool,
    ) -> Result<Option<crate::AnnounceResponse>, crate::TrackerError> {
        crate::tracker::udp::parse_announce_reply(packet, transaction_id, ipv6)
    }

    /// Moves the tracker at `index` in tier `tier` to the front of that tier.
    #[inline]
    pub fn tiers_promote(tiers: &mut crate::Tiers, tier: usize, index: usize) {
        tiers.promote(tier, index);
    }
}
