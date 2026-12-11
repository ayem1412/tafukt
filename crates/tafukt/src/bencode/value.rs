use std::collections::BTreeMap;

/// A bencode value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Value {
    /// A signed integer, encoded as `i42e`.
    Int(i64),
    /// A byte string, encoded as `4:spam`. Not guaranteed to be valid UTF-8.
    Bytes(Vec<u8>),
    /// A list of values, encoded as `l...e`.
    List(Vec<Value>),
    /// A dictionary with byte-string keys in sorted order, encoded as `d...e`.
    Dict(BTreeMap<Vec<u8>, Value>),
}
