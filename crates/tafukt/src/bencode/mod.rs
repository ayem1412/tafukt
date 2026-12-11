//! Encoding and decoding of the bencode format used by BitTorrent.

mod decoder;
mod error;
mod value;

#[cfg(test)]
mod tests;

pub(crate) use decoder::decode;
pub(crate) use error::DecodeError;
pub(crate) use value::Value;
