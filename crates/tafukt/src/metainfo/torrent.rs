//! The parsed contents of a `.torrent` file.

use super::InfoHash;

/// A parsed `.torrent` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metainfo {
    pub(crate) announce: Option<String>,
    pub(crate) announce_list: Vec<Vec<String>>,
    pub(crate) info_hash: InfoHash,
    pub(crate) info: Info,
}

impl Metainfo {
    /// Returns the main tracker URL, if the torrent has one.
    #[must_use]
    pub fn announce(&self) -> Option<&str> {
        self.announce.as_deref()
    }

    /// Returns the tracker tiers from `announce-list`, or an empty slice if it is absent.
    ///
    /// Each tier is a list of tracker URLs. Clients try the tiers in order.
    #[must_use]
    pub fn announce_list(&self) -> &[Vec<String>] {
        &self.announce_list
    }

    /// Returns the SHA-1 hash of the `info` dictionary, which identifies the torrent.
    #[must_use]
    pub const fn info_hash(&self) -> InfoHash {
        self.info_hash
    }

    /// Returns the `info` dictionary, which describes the files and pieces.
    #[must_use]
    pub const fn info(&self) -> &Info {
        &self.info
    }
}

/// The `info` dictionary of a torrent: its files and pieces.
///
/// Single-file and multi-file torrents share this shape. A single-file torrent has one entry
/// in [`files`](Self::files) whose path is just the torrent's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub(crate) name: String,
    pub(crate) piece_length: u64,
    pub(crate) pieces: Vec<[u8; 20]>,
    pub(crate) files: Vec<FileEntry>,
    pub(crate) total_length: u64,
    pub(crate) multi_file: bool,
    pub(crate) private: bool,
}

impl Info {
    /// Returns the suggested name of the file, or of the folder in a multi-file torrent.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the size of each piece in bytes. Only the last piece may be shorter.
    #[must_use]
    pub const fn piece_length(&self) -> u64 {
        self.piece_length
    }

    /// Returns the SHA-1 hash of every piece, in order.
    #[must_use]
    pub fn pieces(&self) -> &[[u8; 20]] {
        &self.pieces
    }

    /// Returns the files of the torrent, in the order their bytes appear in the pieces.
    #[must_use]
    pub fn files(&self) -> &[FileEntry] {
        &self.files
    }

    /// Returns the combined size of all files in bytes.
    #[must_use]
    pub const fn total_length(&self) -> u64 {
        self.total_length
    }

    /// Returns the size in bytes of the piece at `index`, or `None` if there is no such piece.
    ///
    /// Every piece is [`piece_length`](Self::piece_length) bytes long except the last, which
    /// holds what is left.
    #[must_use]
    pub fn piece_size(&self, index: u32) -> Option<u64> {
        let index = usize::try_from(index).ok()?;
        let count = self.pieces.len();
        if index >= count {
            return None;
        }
        if index + 1 < count {
            return Some(self.piece_length);
        }
        let before = self.piece_length.checked_mul(u64::try_from(index).ok()?)?;
        self.total_length.checked_sub(before)
    }

    /// Returns `true` if the torrent uses the multi-file layout, with files inside a folder
    /// called [`name`](Self::name).
    #[must_use]
    pub const fn multi_file(&self) -> bool {
        self.multi_file
    }

    /// Returns `true` if the torrent is private, which means peers come only from its
    /// trackers and not from the DHT or peer exchange.
    #[must_use]
    pub const fn private(&self) -> bool {
        self.private
    }
}

/// One file in a torrent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    pub(crate) path: Vec<String>,
    pub(crate) length: u64,
}

impl FileEntry {
    /// Returns the path of the file as its components, such as `["docs", "readme.txt"]`.
    ///
    /// In a multi-file torrent the path is relative to the folder called
    /// [`Info::name`]. Every component has been checked to be safe to use on disk.
    #[must_use]
    pub fn path(&self) -> &[String] {
        &self.path
    }

    /// Returns the size of the file in bytes.
    #[must_use]
    pub const fn length(&self) -> u64 {
        self.length
    }
}
