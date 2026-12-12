//! Parsing of `.torrent` files into [`Metainfo`].

use std::collections::BTreeMap;

use super::{FileEntry, Info, InfoHash, Metainfo, MetainfoError};
use crate::bencode::{self, Value};

/// A decoded bencode dictionary.
type Dict = BTreeMap<Vec<u8>, Value>;

impl Metainfo {
    /// Parses a `.torrent` file.
    ///
    /// The info-hash is computed from the exact bytes of the `info` dictionary in `data`.
    /// Fields the engine does not use, such as `comment` or `creation date`, are ignored.
    ///
    /// # Errors
    ///
    /// Returns a [`MetainfoError`] if `data` is not valid bencode, if a required field is
    /// missing or has the wrong type, or if a value fails validation, such as a file path
    /// that could escape the download folder.
    pub fn from_bytes(data: &[u8]) -> Result<Self, MetainfoError> {
        let Value::Dict(root) = bencode::decode(data)? else {
            return Err(MetainfoError::WrongType("root"));
        };

        let info = match root.get(b"info".as_slice()) {
            Some(Value::Dict(info)) => parse_info(info)?,
            Some(_) => return Err(MetainfoError::WrongType("info")),
            None => return Err(MetainfoError::MissingField("info")),
        };
        let raw_info =
            bencode::find_raw(data, b"info")?.ok_or(MetainfoError::MissingField("info"))?;

        Ok(Self {
            announce: get_str_opt(&root, "announce")?.map(str::to_owned),
            announce_list: parse_announce_list(&root)?,
            info_hash: InfoHash::from_info_bytes(raw_info),
            info,
        })
    }
}

/// Parses and validates the `info` dictionary.
fn parse_info(info: &Dict) -> Result<Info, MetainfoError> {
    let name = get_str(info, "name")?;
    if !is_safe_component(name) {
        return Err(MetainfoError::UnsafePath);
    }

    let piece_length = u64::try_from(get_int(info, "piece length")?)
        .ok()
        .filter(|&length| length > 0)
        .ok_or(MetainfoError::InvalidPieceLength)?;

    let pieces = get_bytes(info, "pieces")?;
    let (hashes, rest) = pieces.as_chunks::<20>();
    if !rest.is_empty() {
        return Err(MetainfoError::PiecesNotMultipleOf20 { len: pieces.len() });
    }

    let (files, multi_file) = match info.get(b"files".as_slice()) {
        Some(Value::List(entries)) => (parse_files(entries)?, true),
        Some(_) => return Err(MetainfoError::WrongType("files")),
        None => {
            let file = FileEntry {
                path: vec![name.to_owned()],
                length: get_length(info)?,
            };
            (vec![file], false)
        }
    };

    let total_length = files
        .iter()
        .try_fold(0_u64, |total, file| total.checked_add(file.length))
        .ok_or(MetainfoError::LengthOverflow)?;

    let expected = total_length.div_ceil(piece_length);
    let found = u64::try_from(hashes.len()).unwrap_or(u64::MAX);
    if expected != found {
        return Err(MetainfoError::PieceCountMismatch { expected, found });
    }

    Ok(Info {
        name: name.to_owned(),
        piece_length,
        pieces: hashes.to_vec(),
        files,
        total_length,
        multi_file,
        private: get_int_opt(info, "private")? == Some(1),
    })
}

/// Parses the `files` list of a multi-file torrent.
fn parse_files(entries: &[Value]) -> Result<Vec<FileEntry>, MetainfoError> {
    if entries.is_empty() {
        return Err(MetainfoError::NoFiles);
    }

    entries
        .iter()
        .map(|entry| {
            let Value::Dict(entry) = entry else {
                return Err(MetainfoError::WrongType("files"));
            };
            Ok(FileEntry {
                path: parse_path(entry)?,
                length: get_length(entry)?,
            })
        })
        .collect()
}

/// Parses and validates the `path` list of one file in a multi-file torrent.
fn parse_path(entry: &Dict) -> Result<Vec<String>, MetainfoError> {
    let components = match entry.get(b"path".as_slice()) {
        Some(Value::List(components)) => components,
        Some(_) => return Err(MetainfoError::WrongType("path")),
        None => return Err(MetainfoError::MissingField("path")),
    };
    if components.is_empty() {
        return Err(MetainfoError::UnsafePath);
    }

    components
        .iter()
        .map(|component| {
            let Value::Bytes(bytes) = component else {
                return Err(MetainfoError::WrongType("path"));
            };
            let component =
                str::from_utf8(bytes).map_err(|_| MetainfoError::InvalidUtf8("path"))?;
            if is_safe_component(component) {
                Ok(component.to_owned())
            } else {
                Err(MetainfoError::UnsafePath)
            }
        })
        .collect()
}

/// Parses the optional `announce-list`, dropping empty tiers.
fn parse_announce_list(root: &Dict) -> Result<Vec<Vec<String>>, MetainfoError> {
    const KEY: &str = "announce-list";

    let tiers = match root.get(KEY.as_bytes()) {
        Some(Value::List(tiers)) => tiers,
        Some(_) => return Err(MetainfoError::WrongType(KEY)),
        None => return Ok(Vec::new()),
    };

    let mut parsed = Vec::with_capacity(tiers.len());
    for tier in tiers {
        let Value::List(urls) = tier else {
            return Err(MetainfoError::WrongType(KEY));
        };
        let urls = urls
            .iter()
            .map(|url| match url {
                Value::Bytes(bytes) => str::from_utf8(bytes)
                    .map(str::to_owned)
                    .map_err(|_| MetainfoError::InvalidUtf8(KEY)),
                _ => Err(MetainfoError::WrongType(KEY)),
            })
            .collect::<Result<Vec<_>, _>>()?;
        if !urls.is_empty() {
            parsed.push(urls);
        }
    }
    Ok(parsed)
}

/// Returns `true` if `component` is safe to use as one file or folder name on disk.
///
/// Rejects empty names, `.` and `..`, and names containing a path separator, a NUL byte or
/// a `:`, which Windows treats as a drive or stream separator.
fn is_safe_component(component: &str) -> bool {
    !component.is_empty()
        && component != "."
        && component != ".."
        && !component.contains(['/', '\\', '\0', ':'])
}

/// Reads the `length` of a file, which must not be negative.
fn get_length(dict: &Dict) -> Result<u64, MetainfoError> {
    u64::try_from(get_int(dict, "length")?).map_err(|_| MetainfoError::InvalidLength("length"))
}

/// Reads an optional integer field.
fn get_int_opt(dict: &Dict, key: &'static str) -> Result<Option<i64>, MetainfoError> {
    match dict.get(key.as_bytes()) {
        Some(Value::Int(value)) => Ok(Some(*value)),
        Some(_) => Err(MetainfoError::WrongType(key)),
        None => Ok(None),
    }
}

/// Reads a required integer field.
fn get_int(dict: &Dict, key: &'static str) -> Result<i64, MetainfoError> {
    get_int_opt(dict, key)?.ok_or(MetainfoError::MissingField(key))
}

/// Reads an optional byte string field.
fn get_bytes_opt<'a>(dict: &'a Dict, key: &'static str) -> Result<Option<&'a [u8]>, MetainfoError> {
    match dict.get(key.as_bytes()) {
        Some(Value::Bytes(value)) => Ok(Some(value)),
        Some(_) => Err(MetainfoError::WrongType(key)),
        None => Ok(None),
    }
}

/// Reads a required byte string field.
fn get_bytes<'a>(dict: &'a Dict, key: &'static str) -> Result<&'a [u8], MetainfoError> {
    get_bytes_opt(dict, key)?.ok_or(MetainfoError::MissingField(key))
}

/// Reads an optional UTF-8 text field.
fn get_str_opt<'a>(dict: &'a Dict, key: &'static str) -> Result<Option<&'a str>, MetainfoError> {
    get_bytes_opt(dict, key)?
        .map(|bytes| str::from_utf8(bytes).map_err(|_| MetainfoError::InvalidUtf8(key)))
        .transpose()
}

/// Reads a required UTF-8 text field.
fn get_str<'a>(dict: &'a Dict, key: &'static str) -> Result<&'a str, MetainfoError> {
    get_str_opt(dict, key)?.ok_or(MetainfoError::MissingField(key))
}
