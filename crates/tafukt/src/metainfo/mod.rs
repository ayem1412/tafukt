//! Parsing of `.torrent` files and the info-hash.

mod error;
mod info_hash;
mod parser;
mod torrent;

#[cfg(test)]
mod parser_tests;
#[cfg(test)]
mod tests;

pub use error::MetainfoError;
pub use info_hash::{InfoHash, ParseInfoHashError};
pub use torrent::{FileEntry, Info, Metainfo};
