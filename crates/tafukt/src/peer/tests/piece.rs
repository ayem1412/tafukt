//! Tests for assembling and checking a piece from its blocks.

use sha1::{Digest, Sha1};

use crate::{BlockRequest, PieceDownload, PieceError};

/// Size of a block in bytes.
const BLOCK: u32 = 16 * 1024;

/// Builds `len` bytes of recognisable data.
fn bytes(len: u32) -> Vec<u8> {
    (0..=255u8).cycle().take(len as usize).collect()
}

/// Returns the SHA-1 hash of `data`.
fn sha1(data: &[u8]) -> [u8; 20] {
    Sha1::digest(data).into()
}

/// Starts downloading piece 5, holding `data`, with the right hash.
fn download(data: &[u8]) -> PieceDownload {
    PieceDownload::new(5, u32::try_from(data.len()).unwrap(), sha1(data))
}

/// Returns the bytes of the block that starts at `begin`.
fn block(data: &[u8], begin: u32) -> &[u8] {
    let start = begin as usize;
    let end = (start + BLOCK as usize).min(data.len());
    &data[start..end]
}

/// Hands out every request of `piece`.
fn all_requests(piece: &mut PieceDownload) -> Vec<BlockRequest> {
    std::iter::from_fn(|| piece.next_request()).collect()
}

#[test]
fn keeps_index() {
    assert_eq!(download(&bytes(10)).index(), 5);
}

#[test]
fn requests_blocks_in_order() {
    let mut piece = download(&bytes(40_000));
    assert_eq!(
        all_requests(&mut piece),
        [
            BlockRequest {
                index: 5,
                begin: 0,
                length: BLOCK
            },
            BlockRequest {
                index: 5,
                begin: BLOCK,
                length: BLOCK
            },
            BlockRequest {
                index: 5,
                begin: 2 * BLOCK,
                length: 7_232
            },
        ]
    );
}

#[test]
fn requests_exact_multiple_of_block_size() {
    let mut piece = download(&bytes(4 * BLOCK));
    let requests = all_requests(&mut piece);
    assert_eq!(requests.len(), 4);
    assert!(requests.iter().all(|request| request.length == BLOCK));
}

#[test]
fn requests_one_short_block_for_tiny_piece() {
    let mut piece = download(&bytes(1));
    assert_eq!(
        all_requests(&mut piece),
        [BlockRequest {
            index: 5,
            begin: 0,
            length: 1
        }]
    );
}

#[test]
fn requests_nothing_after_the_last_block() {
    let mut piece = download(&bytes(BLOCK));
    assert!(piece.next_request().is_some());
    assert_eq!(piece.next_request(), None);
    assert_eq!(piece.next_request(), None);
}

#[test]
fn requests_cover_the_whole_piece() {
    let length = 262_144 + 123;
    let mut piece = download(&bytes(length));
    let mut next = 0;
    for request in all_requests(&mut piece) {
        assert_eq!(request.begin, next);
        next += request.length;
    }
    assert_eq!(next, length);
}

#[test]
fn assembles_blocks_in_order() {
    let data = bytes(40_000);
    let mut piece = download(&data);
    assert_eq!(piece.add_block(0, block(&data, 0)), Ok(false));
    assert_eq!(piece.add_block(BLOCK, block(&data, BLOCK)), Ok(false));
    assert_eq!(
        piece.add_block(2 * BLOCK, block(&data, 2 * BLOCK)),
        Ok(true)
    );
    assert_eq!(piece.finish(), Ok(data));
}

#[test]
fn assembles_blocks_out_of_order() {
    let data = bytes(40_000);
    let mut piece = download(&data);
    assert_eq!(
        piece.add_block(2 * BLOCK, block(&data, 2 * BLOCK)),
        Ok(false)
    );
    assert_eq!(piece.add_block(0, block(&data, 0)), Ok(false));
    assert_eq!(piece.add_block(BLOCK, block(&data, BLOCK)), Ok(true));
    assert_eq!(piece.finish(), Ok(data));
}

#[test]
fn assembles_full_size_piece() {
    let data = bytes(262_144);
    let mut piece = download(&data);
    let requests = all_requests(&mut piece);
    let last = requests.len() - 1;
    for (i, request) in requests.iter().enumerate() {
        let done = piece
            .add_block(request.begin, block(&data, request.begin))
            .unwrap();
        assert_eq!(done, i == last);
    }
    assert_eq!(piece.finish(), Ok(data));
}

#[test]
fn assembles_one_byte_piece() {
    let data = vec![0x42];
    let mut piece = download(&data);
    assert_eq!(piece.add_block(0, &data), Ok(true));
    assert_eq!(piece.finish(), Ok(data));
}

#[test]
fn rejects_unaligned_offset() {
    let data = bytes(40_000);
    let mut piece = download(&data);
    assert_eq!(
        piece.add_block(100, &data[100..200]),
        Err(PieceError::UnexpectedBlock {
            begin: 100,
            len: 100
        })
    );
}

#[test]
fn rejects_offset_past_the_end() {
    let mut piece = download(&bytes(40_000));
    for begin in [3 * BLOCK, 100 * BLOCK, u32::MAX - u32::MAX % BLOCK] {
        assert_eq!(
            piece.add_block(begin, &[0; 10]),
            Err(PieceError::UnexpectedBlock { begin, len: 10 })
        );
    }
}

#[test]
fn rejects_short_block() {
    let data = bytes(40_000);
    let mut piece = download(&data);
    assert_eq!(
        piece.add_block(0, &data[..BLOCK as usize - 1]),
        Err(PieceError::UnexpectedBlock {
            begin: 0,
            len: 16_383
        })
    );
}

#[test]
fn rejects_long_block() {
    let mut piece = download(&bytes(40_000));
    assert_eq!(
        piece.add_block(0, &vec![0; BLOCK as usize + 1]),
        Err(PieceError::UnexpectedBlock {
            begin: 0,
            len: 16_385
        })
    );
}

#[test]
fn rejects_full_size_last_block_of_short_piece() {
    let mut piece = download(&bytes(40_000));
    assert_eq!(
        piece.add_block(2 * BLOCK, &vec![0; BLOCK as usize]),
        Err(PieceError::UnexpectedBlock {
            begin: 2 * BLOCK,
            len: 16_384
        })
    );
}

#[test]
fn rejects_empty_block() {
    let mut piece = download(&bytes(40_000));
    assert_eq!(
        piece.add_block(0, &[]),
        Err(PieceError::UnexpectedBlock { begin: 0, len: 0 })
    );
}

#[test]
fn rejects_duplicate_block() {
    let data = bytes(40_000);
    let mut piece = download(&data);
    piece.add_block(BLOCK, block(&data, BLOCK)).unwrap();
    assert_eq!(
        piece.add_block(BLOCK, block(&data, BLOCK)),
        Err(PieceError::DuplicateBlock(BLOCK))
    );
}

#[test]
fn errors_do_not_count_as_received() {
    let data = bytes(2 * BLOCK);
    let mut piece = download(&data);
    assert!(piece.add_block(0, &[0; 3]).is_err());
    assert_eq!(piece.add_block(0, block(&data, 0)), Ok(false));
    assert_eq!(piece.add_block(BLOCK, block(&data, BLOCK)), Ok(true));
}

#[test]
fn duplicate_does_not_overwrite_first_copy() {
    let data = bytes(BLOCK);
    let mut piece = download(&data);
    piece.add_block(0, &data).unwrap();
    assert!(piece.add_block(0, &vec![0xee; BLOCK as usize]).is_err());
    assert_eq!(piece.finish(), Ok(data));
}

#[test]
fn finish_rejects_wrong_data() {
    let data = bytes(BLOCK);
    let mut piece = download(&data);
    piece.add_block(0, &vec![0xee; BLOCK as usize]).unwrap();
    assert_eq!(piece.finish(), Err(PieceError::HashMismatch(5)));
}

#[test]
fn finish_rejects_wrong_hash() {
    let data = bytes(BLOCK);
    let mut piece = PieceDownload::new(9, BLOCK, [0; 20]);
    piece.add_block(0, &data).unwrap();
    assert_eq!(piece.finish(), Err(PieceError::HashMismatch(9)));
}

#[test]
fn finish_rejects_missing_block() {
    let data = bytes(2 * BLOCK);
    let mut piece = download(&data);
    piece.add_block(0, block(&data, 0)).unwrap();
    assert_eq!(piece.finish(), Err(PieceError::HashMismatch(5)));
}

/// Builds an `Info` for `data` cut into pieces of `piece_length` bytes, with the right hashes.
fn info_for(data: &[u8], piece_length: usize) -> crate::Info {
    crate::Info {
        name: "file".to_owned(),
        piece_length: piece_length as u64,
        pieces: data.chunks(piece_length).map(sha1).collect(),
        files: Vec::new(),
        total_length: data.len() as u64,
        multi_file: false,
        private: false,
    }
}

#[test]
fn from_info_downloads_full_piece() {
    let data = bytes(100_000);
    let info = info_for(&data, 40_000);
    let mut piece = PieceDownload::from_info(&info, 1).unwrap();
    assert_eq!(piece.index(), 1);
    let piece_data = &data[40_000..80_000];
    for request in all_requests(&mut piece) {
        piece
            .add_block(request.begin, block(piece_data, request.begin))
            .unwrap();
    }
    assert_eq!(piece.finish(), Ok(piece_data.to_vec()));
}

#[test]
fn from_info_sizes_last_piece() {
    let data = bytes(100_000);
    let info = info_for(&data, 40_000);
    let mut piece = PieceDownload::from_info(&info, 2).unwrap();
    let total: u32 = all_requests(&mut piece)
        .iter()
        .map(|request| request.length)
        .sum();
    assert_eq!(total, 20_000);
}

#[test]
fn from_info_rejects_index_past_the_end() {
    let info = info_for(&bytes(100_000), 40_000);
    for index in [3, u32::MAX] {
        assert!(matches!(
            PieceDownload::from_info(&info, index),
            Err(PieceError::InvalidIndex(i)) if i == index
        ));
    }
}

#[test]
fn from_info_rejects_piece_too_large_for_u32() {
    let mut info = info_for(&bytes(10), 10);
    info.piece_length = 1 << 33;
    info.total_length = 1 << 33;
    assert!(matches!(
        PieceDownload::from_info(&info, 0),
        Err(PieceError::TooLarge(size)) if size == 1 << 33
    ));
}
