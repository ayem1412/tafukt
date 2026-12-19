//! Assembling one piece from the blocks a peer sends.

use sha1::{Digest, Sha1};

use super::{BlockRequest, PieceError};
use crate::Info;

/// Size of a block in bytes, the unit every client requests pieces in.
const BLOCK_SIZE: u32 = 16 * 1024;

/// One piece being downloaded: hands out block requests, collects the blocks in any order and
/// checks the finished piece against its hash.
///
/// It does no networking, so the same type serves any number of peers.
#[derive(Debug)]
pub struct PieceDownload {
    /// Index of the piece in the torrent.
    index: u32,
    /// Size of the piece in bytes.
    length: u32,
    /// SHA-1 hash the finished piece must have.
    hash: [u8; 20],
    /// The piece's bytes, filled in as blocks arrive.
    data: Vec<u8>,
    /// Whether each block has arrived, one flag per block.
    received: Vec<bool>,
    /// Offset of the next block to request.
    next_begin: u32,
    /// Number of blocks that have not arrived yet.
    remaining: usize,
}

impl PieceDownload {
    /// Starts downloading piece `index`, which is `length` bytes long and must hash to `hash`.
    #[must_use]
    pub fn new(index: u32, length: u32, hash: [u8; 20]) -> Self {
        let blocks = length.div_ceil(BLOCK_SIZE) as usize;
        Self {
            index,
            length,
            hash,
            data: vec![0; length as usize],
            received: vec![false; blocks],
            next_begin: 0,
            remaining: blocks,
        }
    }

    /// Starts downloading piece `index` of the torrent described by `info`.
    ///
    /// # Errors
    ///
    /// Returns [`PieceError::InvalidIndex`] if the torrent has no such piece, and
    /// [`PieceError::TooLarge`] if the piece is too large for its blocks to be requested.
    pub fn from_info(info: &Info, index: u32) -> Result<Self, PieceError> {
        let invalid = PieceError::InvalidIndex(index);
        let size = info.piece_size(index).ok_or(invalid)?;
        let hash = *info.pieces().get(index as usize).ok_or(invalid)?;
        let length = u32::try_from(size).map_err(|_| PieceError::TooLarge(size))?;
        Ok(Self::new(index, length, hash))
    }

    /// Returns the index of the piece.
    #[must_use]
    pub const fn index(&self) -> u32 {
        self.index
    }

    /// Returns the next block to request, or `None` once every block has been handed out.
    ///
    /// Blocks are handed out in order, each 16 KiB except the last, which may be shorter.
    pub fn next_request(&mut self) -> Option<BlockRequest> {
        let begin = self.next_begin;
        let length = self.block_len(begin)?;
        self.next_begin += length;
        Some(BlockRequest {
            index: self.index,
            begin,
            length,
        })
    }

    /// Stores the block that starts at offset `begin`.
    ///
    /// Blocks may arrive in any order. Returns `true` once every block has arrived.
    ///
    /// # Errors
    ///
    /// Returns [`PieceError::UnexpectedBlock`] if `begin` is not the start of a block of this
    /// piece or `data` is not that block's size, and [`PieceError::DuplicateBlock`] if the block
    /// already arrived.
    pub fn add_block(&mut self, begin: u32, data: &[u8]) -> Result<bool, PieceError> {
        let unexpected = PieceError::UnexpectedBlock {
            begin,
            len: data.len(),
        };
        if self.block_len(begin).map(|len| len as usize) != Some(data.len()) {
            return Err(unexpected);
        }

        let start = begin as usize;
        let (Some(flag), Some(slot)) = (
            self.received.get_mut(start / BLOCK_SIZE as usize),
            self.data.get_mut(start..start + data.len()),
        ) else {
            return Err(unexpected);
        };
        if *flag {
            return Err(PieceError::DuplicateBlock(begin));
        }

        slot.copy_from_slice(data);
        *flag = true;
        self.remaining -= 1;
        Ok(self.remaining == 0)
    }

    /// Checks the piece against its hash and returns its bytes.
    ///
    /// Call it once [`add_block`](Self::add_block) has returned `true`. A missing block leaves
    /// zeros in its place, so the hash check fails.
    ///
    /// # Errors
    ///
    /// Returns [`PieceError::HashMismatch`] if the bytes do not hash to the expected SHA-1.
    pub fn finish(self) -> Result<Vec<u8>, PieceError> {
        let digest: [u8; 20] = Sha1::digest(&self.data).into();
        if digest == self.hash {
            Ok(self.data)
        } else {
            Err(PieceError::HashMismatch(self.index))
        }
    }

    /// Returns the size of the block that starts at `begin`, or `None` if no block starts there.
    fn block_len(&self, begin: u32) -> Option<u32> {
        (begin.is_multiple_of(BLOCK_SIZE) && begin < self.length)
            .then(|| BLOCK_SIZE.min(self.length - begin))
    }
}
