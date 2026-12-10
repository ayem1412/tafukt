# AGENTS.md

Instructions for AI coding agents working on tafukt.

## Project

tafukt is a headless BitTorrent engine written from scratch in Rust, controlled over a gRPC API.
Clients (CLI, web UI, bots, scripts) talk to a background daemon instead of linking the engine.

tafukt is also a **learning project**: it is built from scratch to understand the protocol.
Don't write engine or protocol code (bencode, metainfo, trackers, peer wire, piece picking,
storage, DHT) on your own initiative; implement it only when the person you're working with
asks. Explaining, reviewing, giving hints and writing tests are always welcome.

## Working with people

- Do only what was asked. Approval of an idea or plan is not a request to implement it: ask
  before creating, changing or deleting files that weren't explicitly requested.
- Never commit, push, publish or change repository settings unless asked.

## Layout

```
tafukt/
├── Cargo.toml              workspace root: shared package fields, lints, rust-version
├── crates/
│   ├── tafukt/             engine library, published as `tafukt`
│   ├── tafukt-proto/       code generated from the .proto files
│   ├── tafat/              daemon binary, serves the gRPC API
│   └── afus/               CLI binary, a gRPC client of tafat
└── proto/tafukt/v1/        protobuf API definition (package `tafukt.v1`)
```

Crates are created as development reaches them; some may not exist yet. Components are named in
Tamazight (tafukt: sun, tafat: light, afus: hand); ask the maintainers before naming a new one.

## Commands

CI also runs rustfmt, docs, `cargo deny` and the macOS/Windows tests, so don't run those locally.
Before finishing, run these on the crate you changed:

```bash
cargo clippy -p <crate> --all-targets -- -D warnings
cargo nextest run -p <crate>
```

Keep output short: target one crate with `-p`, and never dump full build or test logs.

## Code style

- **Comments:** doc comments (`///`, `//!`) on every public item. Inline comments only when the
  code genuinely can't explain itself; never restate what the code does.
- **No panics on untrusted input.** tafukt parses data from arbitrary peers, trackers and DHT
  nodes. `unwrap`, `expect`, `panic!` and slice indexing are linted against outside tests:
  return errors and use `get()` instead.
- `unsafe` is forbidden.
- Use `pub(crate)` for anything that isn't part of the public API.
- Libraries don't print; use logging. Only binaries write to stdout/stderr.
- Don't silence a lint with `#[allow]` without a reason a maintainer would agree with.

## Dependencies and tooling

- **Always use the latest released version** of crates and GitHub Actions. Look the version up
  (crates.io, the action's releases); don't rely on memory.
- Add shared dependencies to `[workspace.dependencies]` and inherit them in crates.
- `rust-version` lives in `[workspace.package]` and tracks the latest stable Rust. Raise it when a
  feature or dependency needs a newer compiler.

## New crates

- Inherit shared fields (`edition.workspace = true`, `rust-version.workspace = true`, ...).
- Add `[lints] workspace = true`.
- Set `publish = false` until a maintainer has published the first version by hand: crates.io
  trusted publishing can't create new crates, so release automation can't either.

## Protobuf API

- Definitions live in `proto/tafukt/v1/`. They must pass `buf lint` and `buf format`.
- CI checks for breaking changes. Don't change field numbers or types, or remove fields;
  reserve them instead.

## Git and releases

- Default branch is `master`. Branch from an up-to-date `master`; name branches
  `<type>/<short-description>`, e.g. `feat/bencode-decoder`.
- PRs are squash-merged, so **the PR title becomes the commit message** and must follow
  Conventional Commits: `feat:`, `fix:`, `perf:`, `refactor:`, `docs:`, `test:`, `ci:`,
  `chore:`. Add `!` for breaking changes.
- Releases are automated by release-plz from commit messages. Never bump versions or edit
  `CHANGELOG.md` by hand.

## Testing

- Only use legally shareable torrents (Linux ISOs, public-domain archives) and never edit
  `.torrent` fixtures as text.
- Parsers of untrusted input need tests for malformed, truncated and oversized input.
