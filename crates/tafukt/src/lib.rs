//! A headless BitTorrent engine with a gRPC API.
#[allow(
    dead_code,
    unused_imports,
    reason = "nothing reads bencode yet; metainfo parsing will"
)]
mod bencode;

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
}
