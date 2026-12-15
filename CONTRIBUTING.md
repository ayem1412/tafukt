# Contributing to ⵜⴰⴼⵓⴽⵜ

Thanks for your interest! Bug reports, ideas and pull requests are all welcome.

## Setup

You need the latest stable Rust (install it with [rustup](https://rustup.rs)) and these tools:

```bash
cargo install cargo-nextest cargo-deny
```

## Before you open a PR

Run the same checks as CI:

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo nextest run --workspace --all-features
cargo test --workspace --doc
cargo deny check
```

## Pull requests

- Branch from `master` and open the PR into `master`.
- PRs are squash-merged, so **the PR title becomes the commit message**. It must follow
  [Conventional Commits](https://www.conventionalcommits.org):

    | Prefix      | Use it for                            | Version bump |
    | ----------- | ------------------------------------- | ------------ |
    | `feat:`     | a new feature                         | minor        |
    | `fix:`      | a bug fix                             | patch        |
    | `perf:`     | a performance improvement             | patch        |
    | `refactor:` | code changes with no behavior change  | none         |
    | `docs:`     | documentation only                    | none         |
    | `test:`     | tests only                            | none         |
    | `ci:`       | CI/CD changes                         | none         |
    | `chore:`    | anything else (dependencies, tooling) | none         |

    Add `!` for breaking changes, e.g. `feat!: rename AddTorrent to Add`.

- Keep PRs focused on one change.

## Code style

- **Doc comments** (`///`, `//!`) on every public item.
- **Inline comments** only when the code really can't explain itself. Don't restate what the code does.
- **Dependencies:** use the latest released version.

## Testing with real torrents

Only use torrents you're allowed to share, such as Linux distribution ISOs or public-domain archives.

## Security issues

Don't open a public issue. See [SECURITY.md](SECURITY.md).
