//! The handshake that opens every peer connection.

use super::HandshakeError;
use crate::{InfoHash, PeerId};

/// Name of the protocol, sent right after its length.
const PROTOCOL: &[u8; 19] = b"BitTorrent protocol";

/// Length of [`PROTOCOL`], sent as the first byte.
const PROTOCOL_LEN: u8 = 19;

/// Offset where the reserved bytes start.
const RESERVED: usize = 20;

/// Offset where the info-hash starts.
const INFO_HASH: usize = 28;

/// Offset where the peer id starts.
const PEER_ID: usize = 48;

/// The first message both sides send on a new peer connection.
///
/// It names the protocol, the extensions the sender supports, the torrent the connection is
/// for, and who the sender is. On the wire it is always [`Handshake::LEN`] bytes long:
///
/// ```text
/// 0      1                       20         28           48           68
/// ┌──────┬───────────────────────┬──────────┬────────────┬────────────┐
/// │  19  │ "BitTorrent protocol" │ reserved │ info-hash  │  peer id   │
/// └──────┴───────────────────────┴──────────┴────────────┴────────────┘
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handshake {
    /// Bits announcing protocol extensions, such as the extension protocol of BEP 10.
    pub reserved: [u8; 8],
    /// The torrent the connection is for.
    pub info_hash: InfoHash,
    /// The id of the peer that sent the handshake.
    pub peer_id: PeerId,
}

impl Handshake {
    /// Size in bytes of an encoded handshake.
    pub const LEN: usize = 68;

    /// Creates a handshake for `info_hash`, sent by `peer_id`, that announces no extension.
    #[must_use]
    pub const fn new(info_hash: InfoHash, peer_id: PeerId) -> Self {
        Self {
            reserved: [0; 8],
            info_hash,
            peer_id,
        }
    }

    /// Encodes the handshake into the bytes sent on the wire.
    #[must_use]
    pub fn encode(&self) -> [u8; Self::LEN] {
        let mut bytes = [0; Self::LEN];
        bytes[0] = PROTOCOL_LEN;
        bytes[1..RESERVED].copy_from_slice(PROTOCOL);
        bytes[RESERVED..INFO_HASH].copy_from_slice(&self.reserved);
        bytes[INFO_HASH..PEER_ID].copy_from_slice(self.info_hash.as_bytes());
        bytes[PEER_ID..].copy_from_slice(self.peer_id.as_bytes());
        bytes
    }

    /// Decodes a handshake received from a peer.
    ///
    /// The info-hash is not compared with any torrent here: the caller decides whether it is
    /// the one it asked for.
    ///
    /// # Errors
    ///
    /// Returns [`HandshakeError::InvalidProtocolLength`] if the first byte is not 19, and
    /// [`HandshakeError::InvalidProtocol`] if the protocol name is not `BitTorrent protocol`.
    pub fn decode(bytes: &[u8; Self::LEN]) -> Result<Self, HandshakeError> {
        if bytes[0] != PROTOCOL_LEN {
            return Err(HandshakeError::InvalidProtocolLength(bytes[0]));
        }
        if bytes[1..RESERVED] != PROTOCOL[..] {
            return Err(HandshakeError::InvalidProtocol);
        }

        let mut reserved = [0; 8];
        let mut info_hash = [0; 20];
        let mut peer_id = [0; 20];
        reserved.copy_from_slice(&bytes[RESERVED..INFO_HASH]);
        info_hash.copy_from_slice(&bytes[INFO_HASH..PEER_ID]);
        peer_id.copy_from_slice(&bytes[PEER_ID..]);

        Ok(Self {
            reserved,
            info_hash: InfoHash::from_bytes(info_hash),
            peer_id: PeerId::from_bytes(peer_id),
        })
    }
}
