# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0](https://github.com/ayem1412/tafukt/compare/v0.0.1...v0.1.0) - 2026-12-12

### Added

- _(metainfo)_ parse torrents and compute info-hash ([#19](https://github.com/ayem1412/tafukt/pull/19))
- _(bencode)_ find the raw bytes of a dict value ([#18](https://github.com/ayem1412/tafukt/pull/18))
- _(bencode)_ add encoder ([#12](https://github.com/ayem1412/tafukt/pull/12))
- _(bencode)_ add bencode decoder ([#11](https://github.com/ayem1412/tafukt/pull/11))

### Performance

- _(bencode)_ build decoded dictionaries from sorted keys ([#17](https://github.com/ayem1412/tafukt/pull/17))
- _(bencode)_ encode integers without allocating ([#15](https://github.com/ayem1412/tafukt/pull/15))
