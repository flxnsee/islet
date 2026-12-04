# Contributing to Islet

Thanks for helping make Islet better. This guide covers the essentials; the
full project rules, roadmap and architecture are in [AGENTS.md](AGENTS.md).

## Setup

1. Install Rust stable (MSVC toolchain) and Node.js 24 or newer.
2. `npm install`
3. `npm run tauri dev`

## Workflow

- `main` is protected and always buildable. All changes go through a pull
  request; direct pushes are blocked.
- Branch from an up-to-date `main` using `<type>/<short-kebab-description>`,
  for example `feat/media-controls` or `fix/fullscreen-detection`.
- Keep commits small and focused, one logical change each.
- Pull requests are merged with squash or rebase. The PR title becomes the
  squash commit message, so it must follow
  [Conventional Commits](https://www.conventionalcommits.org/):
  `feat(media): add now-playing widget with album art`.
- Branches are deleted automatically after merge.

## Before you open a pull request

```sh
npm run build
npm test
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

Then run the app and check your change by hand. Update `README.md` and
`CHANGELOG.md` when behavior changes. CI runs the same checks and must pass
before a pull request can merge.

## Code guidelines

- Idiomatic Rust. No `unwrap()` or `expect()` outside tests without a comment
  explaining why it cannot fail. Use `thiserror` in library crates and
  `anyhow` at the app edge.
- Keep idle CPU near zero and memory small.
- Never inject into or hook other processes. Use only standard window flags
  and documented Windows APIs, so Islet stays safe next to games and
  anti-cheat software.

## Reporting bugs and ideas

Use the issue templates. For security problems, see [SECURITY.md](SECURITY.md).
