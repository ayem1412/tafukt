//! The id that names this client to trackers and peers.

/// Client code and version that start every peer id, in the Azureus style.
const PREFIX: &[u8; 8] = b"-TF0100-";

/// The 20-byte id that identifies this client to trackers and peers.
///
/// It follows the Azureus convention: the first 8 bytes, `-TF0100-`, name the client and its
/// version, and the last 12 bytes are random so that every session gets its own id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PeerId(
    /// The client prefix followed by the random bytes.
    [u8; 20],
);

impl PeerId {
    /// Creates a peer id from the client prefix followed by `random`.
    #[must_use]
    pub fn new(random: [u8; 12]) -> Self {
        let mut id = [0; 20];
        for (byte, value) in id.iter_mut().zip(PREFIX.iter().chain(&random)) {
            *byte = *value;
        }
        Self(id)
    }

    /// Creates a peer id with 12 random bytes from the operating system's generator.
    #[must_use]
    pub fn generate() -> Self {
        let mut random = [0; 12];
        rand::fill(&mut random);
        Self::new(random)
    }

    /// Creates a peer id from all 20 of its bytes, such as the id a remote peer sent.
    ///
    /// Unlike [`PeerId::new`], the bytes are kept as they are: other clients use their own
    /// prefixes, or none at all.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 20]) -> Self {
        Self(bytes)
    }

    /// Returns the 20 bytes of the id, as sent to trackers and peers.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 20] {
        &self.0
    }
}
