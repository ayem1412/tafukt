//! Talking to other peers over the BitTorrent peer wire protocol ([BEP 3]).
//!
//! [BEP 3]: https://www.bittorrent.org/beps/bep_0003.html

mod error;
mod handshake;

pub use error::{ConnectionError, HandshakeError};
pub use handshake::Handshake;

#[cfg(test)]
mod tests;
