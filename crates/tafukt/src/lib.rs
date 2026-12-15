//! A headless BitTorrent engine with a gRPC API.
mod bencode;
pub use bencode::DecodeError;

mod metainfo;
pub use metainfo::{FileEntry, Info, InfoHash, Metainfo, MetainfoError, ParseInfoHashError};

mod tracker;
pub use tracker::{
    AnnounceRequest, AnnounceResponse, ClientError, Event, PeerId, TrackerError, announce,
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
}
