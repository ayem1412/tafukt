//! The messages peers exchange after the handshake.

use super::MessageError;

/// The id byte that tells which kind of message follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum MessageId {
    /// Id of [`Message::Choke`].
    Choke = 0,
    /// Id of [`Message::Unchoke`].
    Unchoke = 1,
    /// Id of [`Message::Interested`].
    Interested = 2,
    /// Id of [`Message::NotInterested`].
    NotInterested = 3,
    /// Id of [`Message::Have`].
    Have = 4,
    /// Id of [`Message::Bitfield`].
    Bitfield = 5,
    /// Id of [`Message::Request`].
    Request = 6,
    /// Id of [`Message::Piece`].
    Piece = 7,
    /// Id of [`Message::Cancel`].
    Cancel = 8,
    /// Id of [`Message::Port`].
    Port = 9,
}

impl TryFrom<u8> for MessageId {
    type Error = MessageError;

    fn try_from(id: u8) -> Result<Self, Self::Error> {
        Ok(match id {
            0 => Self::Choke,
            1 => Self::Unchoke,
            2 => Self::Interested,
            3 => Self::NotInterested,
            4 => Self::Have,
            5 => Self::Bitfield,
            6 => Self::Request,
            7 => Self::Piece,
            8 => Self::Cancel,
            9 => Self::Port,
            _ => return Err(MessageError::UnknownId(id)),
        })
    }
}

/// A block of a piece, as named by a `request` or `cancel` message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockRequest {
    /// Index of the piece the block belongs to.
    pub index: u32,
    /// Offset of the block inside the piece, in bytes.
    pub begin: u32,
    /// Size of the block in bytes, usually 16 KiB.
    pub length: u32,
}

/// A message sent between peers after the handshake.
///
/// On the wire, every message starts with its length as a big-endian `u32`, which counts the
/// id byte and the payload but not the length itself:
///
/// ```text
/// ┌────────────────┬──────┬─────────────────────┐
/// │ length: u32 BE │  id  │ payload             │
/// │      4 B       │ 1 B  │ (length - 1) B      │
/// └────────────────┴──────┴─────────────────────┘
/// ```
///
/// A keep-alive is a length of 0, with no id and no payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Keeps an idle connection open.
    KeepAlive,
    /// The sender will not answer requests for now.
    Choke,
    /// The sender will answer requests again.
    Unchoke,
    /// The sender wants blocks from the receiver.
    Interested,
    /// The sender wants nothing from the receiver.
    NotInterested,
    /// The sender now has the piece with this index.
    Have(u32),
    /// Which pieces the sender has, one bit per piece, highest bit of the first byte first.
    Bitfield(Vec<u8>),
    /// Asks for a block.
    Request(BlockRequest),
    /// Carries a block of data.
    Piece {
        /// Index of the piece the block belongs to.
        index: u32,
        /// Offset of the block inside the piece, in bytes.
        begin: u32,
        /// The block's bytes.
        data: Vec<u8>,
    },
    /// Withdraws an earlier request.
    Cancel(BlockRequest),
    /// The port the sender's DHT node listens on ([BEP 5]).
    ///
    /// [BEP 5]: https://www.bittorrent.org/beps/bep_0005.html
    Port(u16),
}

impl Message {
    /// Largest length prefix accepted, in bytes.
    pub const MAX_LEN: u32 = 128 * 1024;

    /// Appends the message, length prefix included, to `out`.
    ///
    /// Nothing is written when an error is returned.
    ///
    /// # Errors
    ///
    /// Returns [`MessageError::TooLong`] if the message is longer than [`Message::MAX_LEN`],
    /// which only a huge bitfield or block can be.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), MessageError> {
        let size = self.len();
        let len = u32::try_from(size).unwrap_or(u32::MAX);
        if len > Self::MAX_LEN {
            return Err(MessageError::TooLong {
                len,
                max: Self::MAX_LEN,
            });
        }

        out.reserve(4 + size);
        out.extend_from_slice(&len.to_be_bytes());
        if let Some(id) = self.id() {
            out.push(id as u8);
            self.write_payload(out);
        }
        Ok(())
    }

    /// Reads the first message in `buf`, which holds the bytes received so far.
    ///
    /// Returns `None` while `buf` does not hold a whole message yet. Otherwise returns the
    /// message and how many bytes of `buf` it used; bytes after those belong to the next
    /// message.
    ///
    /// # Errors
    ///
    /// Returns [`MessageError::TooLong`] as soon as the length prefix is over
    /// [`Message::MAX_LEN`], without waiting for the rest; [`MessageError::UnknownId`] for an id
    /// above 9; and [`MessageError::WrongLength`] if the payload does not fit the id.
    pub fn decode(buf: &[u8]) -> Result<Option<(Self, usize)>, MessageError> {
        let Some((prefix, rest)) = buf.split_first_chunk::<4>() else {
            return Ok(None);
        };
        let len = u32::from_be_bytes(*prefix);
        if len > Self::MAX_LEN {
            return Err(MessageError::TooLong {
                len,
                max: Self::MAX_LEN,
            });
        }

        let size = usize::try_from(len).unwrap_or(usize::MAX);
        let Some(body) = rest.get(..size) else {
            return Ok(None);
        };
        let used = 4 + size;
        let Some((&id, payload)) = body.split_first() else {
            return Ok(Some((Self::KeepAlive, used)));
        };

        let message = Self::parse(MessageId::try_from(id)?, payload)
            .ok_or(MessageError::WrongLength { id, len })?;
        Ok(Some((message, used)))
    }

    /// Builds the message with `id` from its payload.
    ///
    /// Returns `None` if the payload size does not fit the id.
    fn parse(id: MessageId, payload: &[u8]) -> Option<Self> {
        let message = match (id, payload) {
            (MessageId::Choke, []) => Self::Choke,
            (MessageId::Unchoke, []) => Self::Unchoke,
            (MessageId::Interested, []) => Self::Interested,
            (MessageId::NotInterested, []) => Self::NotInterested,
            (MessageId::Have, &[a, b, c, d]) => Self::Have(u32::from_be_bytes([a, b, c, d])),
            (MessageId::Bitfield, bits) => Self::Bitfield(bits.to_vec()),
            (MessageId::Request, block) => Self::Request(read_block(block)?),
            (MessageId::Piece, block) => {
                let (index, rest) = read_u32(block)?;
                let (begin, data) = read_u32(rest)?;
                Self::Piece {
                    index,
                    begin,
                    data: data.to_vec(),
                }
            }
            (MessageId::Cancel, block) => Self::Cancel(read_block(block)?),
            (MessageId::Port, &[a, b]) => Self::Port(u16::from_be_bytes([a, b])),
            (
                MessageId::Choke
                | MessageId::Unchoke
                | MessageId::Interested
                | MessageId::NotInterested
                | MessageId::Have
                | MessageId::Port,
                _,
            ) => return None,
        };
        Some(message)
    }

    /// Appends the payload, the bytes after the id, to `out`.
    fn write_payload(&self, out: &mut Vec<u8>) {
        match self {
            Self::KeepAlive
            | Self::Choke
            | Self::Unchoke
            | Self::Interested
            | Self::NotInterested => {}
            Self::Have(index) => out.extend_from_slice(&index.to_be_bytes()),
            Self::Bitfield(bits) => out.extend_from_slice(bits),
            Self::Request(block) | Self::Cancel(block) => {
                out.extend_from_slice(&block.index.to_be_bytes());
                out.extend_from_slice(&block.begin.to_be_bytes());
                out.extend_from_slice(&block.length.to_be_bytes());
            }
            Self::Piece { index, begin, data } => {
                out.extend_from_slice(&index.to_be_bytes());
                out.extend_from_slice(&begin.to_be_bytes());
                out.extend_from_slice(data);
            }
            Self::Port(port) => out.extend_from_slice(&port.to_be_bytes()),
        }
    }

    /// Returns the value of the length prefix: the id byte plus the payload.
    const fn len(&self) -> usize {
        match self {
            Self::KeepAlive => 0,
            Self::Choke | Self::Unchoke | Self::Interested | Self::NotInterested => 1,
            Self::Have(_) => 5,
            Self::Bitfield(bits) => 1 + bits.len(),
            Self::Request(_) | Self::Cancel(_) => 13,
            Self::Piece { data, .. } => 9 + data.len(),
            Self::Port(_) => 3,
        }
    }

    /// Returns the message id, or `None` for a keep-alive, which has none.
    const fn id(&self) -> Option<MessageId> {
        Some(match self {
            Self::KeepAlive => return None,
            Self::Choke => MessageId::Choke,
            Self::Unchoke => MessageId::Unchoke,
            Self::Interested => MessageId::Interested,
            Self::NotInterested => MessageId::NotInterested,
            Self::Have(_) => MessageId::Have,
            Self::Bitfield(_) => MessageId::Bitfield,
            Self::Request(_) => MessageId::Request,
            Self::Piece { .. } => MessageId::Piece,
            Self::Cancel(_) => MessageId::Cancel,
            Self::Port(_) => MessageId::Port,
        })
    }
}

/// Reads a big-endian `u32` from the start of `bytes` and returns it with the bytes after it.
fn read_u32(bytes: &[u8]) -> Option<(u32, &[u8])> {
    let (value, rest) = bytes.split_first_chunk::<4>()?;
    Some((u32::from_be_bytes(*value), rest))
}

/// Reads the payload of a `request` or `cancel`, which must be exactly 12 bytes.
fn read_block(payload: &[u8]) -> Option<BlockRequest> {
    let (index, rest) = read_u32(payload)?;
    let (begin, rest) = read_u32(rest)?;
    let (length, rest) = read_u32(rest)?;
    rest.is_empty().then_some(BlockRequest {
        index,
        begin,
        length,
    })
}
