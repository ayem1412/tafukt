//! Encoding and decoding of the bencode format used by BitTorrent.

mod decoder;
#[cfg(any(test, feature = "bench"))]
mod encoder;
mod error;
mod value;

#[cfg(test)]
mod tests;

pub(crate) use decoder::{decode, find_raw};
#[cfg(any(test, feature = "bench"))]
pub(crate) use encoder::encode;
pub use error::DecodeError;
pub(crate) use value::Value;
