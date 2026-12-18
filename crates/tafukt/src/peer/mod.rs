//! Talking to other peers over the BitTorrent peer wire protocol ([BEP 3]).
//!
//! [BEP 3]: https://www.bittorrent.org/beps/bep_0003.html

mod connection;
mod error;
mod handshake;
mod message;

pub use connection::PeerConnection;
pub use error::{ConnectionError, HandshakeError, MessageError};
pub use handshake::Handshake;
pub use message::{BlockRequest, Message};

#[cfg(test)]
mod tests;
