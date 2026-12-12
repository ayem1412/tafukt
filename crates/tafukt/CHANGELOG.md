# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.0.2](https://github.com/ayem1412/tafukt/compare/v0.0.1...v0.0.2) - 2026-12-12

### Added

- *(metainfo)* parse torrents and compute info-hash  ([#19](https://github.com/ayem1412/tafukt/pull/19))
- *(bencode)* find the raw bytes of a dict value ([#18](https://github.com/ayem1412/tafukt/pull/18))
- *(bencode)* add encoder ([#12](https://github.com/ayem1412/tafukt/pull/12))
- *(bencode)* add bencode decoder ([#11](https://github.com/ayem1412/tafukt/pull/11))

### Other

- Initial commit

### Performance

- *(bencode)* build decoded dictionaries from sorted keys ([#17](https://github.com/ayem1412/tafukt/pull/17))
- *(bencode)* encode integers without allocating ([#15](https://github.com/ayem1412/tafukt/pull/15))
