//! Parsing of `.torrent` files and the info-hash.

mod error;
mod info_hash;

#[cfg(test)]
mod tests;

pub use error::MetainfoError;
pub use info_hash::{InfoHash, ParseInfoHashError};
