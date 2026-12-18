//! Errors from reading what a peer sends and from talking to a peer.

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

/// An error found in a message a peer sent after the handshake.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MessageError {
    /// The length prefix announces a message larger than we accept.
    #[error("message length {len} is larger than the limit of {max} bytes")]
    TooLong {
        /// Length announced by the prefix, in bytes.
        len: u32,
        /// Largest length accepted, in bytes.
        max: u32,
    },

    /// The message id is not one we know.
    #[error("unknown message id {0}")]
    UnknownId(u8),

    /// The payload size does not fit the message id, such as a `have` that is not 4 bytes.
    #[error("message id {id} cannot be {len} bytes long")]
    WrongLength {
        /// The message id.
        id: u8,
        /// Length announced by the prefix, in bytes, including the id.
        len: u32,
    },
}

/// An error encountered while talking to a peer.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ConnectionError {
    /// The peer answered, but its handshake could not be used.
    #[error(transparent)]
    Handshake(#[from] HandshakeError),

    /// The peer sent a message that could not be read.
    #[error(transparent)]
    Message(#[from] MessageError),

    /// The TCP connection could not be opened, written to or read from.
    #[error("peer connection failed")]
    Io(#[from] std::io::Error),

    /// The peer did not connect or answer in time.
    #[error("peer did not answer in time")]
    Timeout,

    /// The peer closed the connection between two messages.
    #[error("peer closed the connection")]
    Closed,
}
