//! Encoding and decoding of the bencode format used by BitTorrent.

mod decoder;
mod encoder;
mod error;
mod value;

#[cfg(test)]
mod tests;

pub(crate) use decoder::{decode, find_raw};
pub(crate) use encoder::encode;
pub(crate) use error::DecodeError;
pub(crate) use value::Value;
