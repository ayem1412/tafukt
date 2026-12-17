//! Errors from reading a peer's handshake and from connecting to a peer.

use thiserror::Error;

/// An error found in the handshake a peer sent.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum HandshakeError {
    /// The first byte, which gives the length of the protocol name, is not 19.
    #[error("protocol name length is {0}, expected 19")]
    InvalidProtocolLength(u8),

    /// The protocol name is not `BitTorrent protocol`.
    #[error("protocol name is not \"BitTorrent protocol\"")]
    InvalidProtocol,

    /// The peer answered for a different torrent than the one we asked for.
    #[error("peer sent a different info-hash")]
    InfoHashMismatch,
}

/// An error encountered while connecting to a peer and exchanging handshakes.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ConnectionError {
    /// The peer answered, but its handshake could not be used.
    #[error(transparent)]
    Handshake(#[from] HandshakeError),

    /// The TCP connection could not be opened, written to or read from.
    #[error("peer connection failed")]
    Io(#[from] std::io::Error),

    /// The peer did not connect or answer in time.
    #[error("peer did not answer in time")]
    Timeout,
}
