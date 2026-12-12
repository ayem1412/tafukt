<!--
The PR title becomes the commit message when this is squash-merged, so it must follow
Conventional Commits: `feat(scope): ...`, `fix: ...`, `perf: ...`. Add `!` for breaking changes.
-->

## What

<!-- What does this PR change, in a sentence or two? -->

## Why

<!-- The reason for the change. Link the roadmap phase or an issue if there is one. -->

## How to review

<!-- Where to start reading, and anything tricky: a design choice, a trade-off, a spec detail. -->

## Public API

<!-- Delete this section if nothing public changes. -->

- [ ] Adds public items (listed below)
- [ ] Changes or removes public items (breaking: the title has a `!`)

## Tests and benchmarks

<!-- What is covered? Include benchmark numbers for `perf:` changes. -->

## Checklist

- [ ] The PR title follows Conventional Commits
- [ ] `cargo clippy -p <crate> --all-targets -- -D warnings` and `cargo nextest run -p <crate>` pass
- [ ] New and changed public items have doc comments
- [ ] Code that reads untrusted input has tests for malformed, truncated and oversized data
- [ ] Docs (`README.md`, `ROADMAP.md`) are updated if they changed meaning
- [ ] No manual version bumps or `CHANGELOG.md` edits (release-plz does those)
