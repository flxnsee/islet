# Contributing to Islet

Thanks for your interest in Islet. Every contribution helps, whether it is a
typo fix, a bug report from an unusual monitor setup, a theme idea or a whole
new widget. You do not need to be a Rust expert: a lot of Islet is plain
TypeScript and CSS.

This guide covers everything you need for a first pull request. The full
project rules, roadmap and architecture notes live in [AGENTS.md](AGENTS.md),
and a tour of the code is in [docs/architecture.md](docs/architecture.md).

## Ways to contribute

| You like... | You could... |
|---|---|
| Rust | Build a live activity (media, battery, volume, timers) or improve the window code in `crates/` |
| TypeScript, CSS, animation | Polish the line, its springs and its capsules in `ui/` |
| Design | Propose seasonal themes, widget layouts or icons with a [theme request](https://github.com/flxnsee/islet/issues/new?template=theme_request.yml) |
| Testing | Try Islet on Windows 10, several monitors, high DPI, HDR or next to games, and report what breaks |
| Writing | Improve the README, these docs or code comments |
| Organizing | Reproduce open bug reports and add the missing details |

## Find something to work on

- Issues labeled [`good first issue`](https://github.com/flxnsee/islet/labels/good%20first%20issue)
  are small, well-scoped and a good way to learn the codebase.
- Issues labeled [`help wanted`](https://github.com/flxnsee/islet/labels/help%20wanted)
  are larger pieces where help is especially welcome.
- The roadmap in [AGENTS.md](AGENTS.md#3-features-and-roadmap) lists every
  planned feature in order.

Before you start, leave a comment on the issue so nobody else works on the
same thing. For a new feature or a large change, open an issue first and
describe your plan: it is much nicer to agree on the approach before you
spend an evening on it. Small fixes can go straight to a pull request.

If you get stuck, ask in the issue or open a draft pull request with your
question. Questions are never a bother.

## Set up your machine

Islet is a Windows app, so running it needs Windows 10 or 11. You can still
work on the UI and the platform-independent core from any OS (see below).

1. Install the
   [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)
   with the "Desktop development with C++" workload.
2. Install [Rust](https://rustup.rs/). The repository's `rust-toolchain.toml`
   selects the right toolchain, `rustfmt` and `clippy` automatically.
3. Install [Node.js](https://nodejs.org/) 24 or newer.
4. Make sure [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/)
   is installed. It ships with Windows 11 and is usually present on
   Windows 10.
5. Fork the repository, clone your fork and run:

   ```sh
   npm install
   npm run tauri dev
   ```

The first build compiles all dependencies and takes a few minutes; later
builds are much faster. The island appears at the top of your primary
monitor. Stop it with the Quit button in the clock's dropdown, which also puts
the native taskbar back. Set `RUST_LOG=debug` for more detailed logs.

### Working without Windows, or without Rust

- **UI only:** `npm run dev` serves the UI at <http://localhost:1420>. Open it
  in any browser to see and click the island. Changes reload instantly. Add
  `?demo` to the URL for stand-in apps and a fake media session, then press
  `e` to switch edges, `t` to simulate a covering window, or
  `c`, `f`, `l` or `k` to try the battery popups. The other keys are in
  [docs/architecture.md](docs/architecture.md#the-ui).
- **Core logic:** `cargo test -p islet-core` builds and tests the
  platform-independent crate on any OS.
- **UI tests:** `npm test` runs the Vitest suite on any OS.

### Build the installers

On x64 Windows, with PowerShell:

```sh
npm run setup
```

This puts `Islet_<version>_x64_Setup.exe` in `target/release/bundle/` and its
MSI in the `msi/` subfolder. `npm run tauri build` builds just the MSI.

To work on Setup itself, `cargo run -p islet-setup` opens it without an
installer inside. After building the MSI,
`./crates/islet-setup/package.ps1 -Verify` in PowerShell also tests cancelling
and unpacking into a temporary folder, without installing anything on your PC.

### Where things live

```
crates/
  islet-core/     platform-independent layout, state and activities
  islet-themes/   theme packs: format, checks and loading
  islet-windows/  Windows API integrations (documented APIs only)
  islet-app/      Tauri app, window management, IPC
  islet-setup/    Islet Setup, the installer with a live preview
ui/               frontend (the line, capsules, settings)
site/             the website, with the real island from ui/
themes/           built-in themes
docs/             contributor documentation
scripts/          tools for contributors, such as measuring memory
.github/          CI, issue templates and automation
```

### Troubleshooting

| Problem | Fix |
|---|---|
| `link.exe` not found or linker errors | Install the C++ Build Tools from step 1, then open a new terminal. |
| `Port 1420 is already in use` | Another `npm run dev` or `npm run tauri dev` is still running. Stop it. |
| The app starts but nothing is visible | Check that WebView2 is installed and run with `RUST_LOG=debug` for details. |
| `npm run tauri` is not found | Run `npm install` first. |

Still stuck? Open an issue with what you ran and the full error.

## Make your change

1. Create a branch from an up-to-date `main`, named
   `<type>/<short-kebab-description>`, for example `feat/battery-widget` or
   `fix/hit-area-rounding`. Types are `feat`, `fix`, `refactor`, `perf`,
   `docs`, `test`, `chore` and `build`.
2. Keep commits small and focused, one logical change each. Commit messages
   follow [Conventional Commits](https://www.conventionalcommits.org/):
   `feat(media): add now-playing widget with album art`. Lowercase summary,
   imperative mood, no trailing period.
3. Add or update tests where it makes sense. Rust unit tests sit in a
   `#[cfg(test)]` module at the bottom of the file they test; UI tests sit
   next to their module as `*.test.ts`.
4. Update `README.md` and `CHANGELOG.md` (under `Unreleased`) when the
   behavior a user sees changes.

## Before you open a pull request

Run the same checks CI runs:

```sh
npm run build                               # the Rust build embeds ui/dist
npm test
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

Then run the app and check your change by hand. Screenshots or a short
recording in the pull request are very welcome for anything visual.

## Pull requests

- Open the pull request against `main` and fill in the template. Link the
  issue it resolves with `Closes #123`.
- The pull request title becomes the squash commit message, so it must follow
  Conventional Commits too. A check enforces this, and you can edit the title
  at any time.
- Draft pull requests are welcome if you want early feedback.
- The maintainer reviews every pull request. Expect comments: they are about
  the code, never about you, and every merged contributor has been through
  them. If you have not heard back within a week, a friendly ping is fine.
- Pull requests are merged with squash or rebase, and the branch is deleted
  afterwards. Your name stays on the commit, and you are credited in the
  release notes.

## Code guidelines

### Rust

- Idiomatic Rust. No `unwrap()` or `expect()` outside tests without a comment
  explaining why it cannot fail. Use `thiserror` in library crates and
  `anyhow` at the app edge.
- Platform-independent logic goes in `islet-core` so it can be unit tested
  anywhere. Windows API calls go in `islet-windows`.
- Keep idle CPU near zero and memory small. Prefer events from Windows over
  polling. For a change meant to save memory, measure before and after with
  `scripts/memory.ps1`, as [docs/memory.md](docs/memory.md) describes.
- Never inject into or hook other processes. Use only standard window flags
  and documented Windows APIs, so Islet stays safe next to games and
  anti-cheat software.

### TypeScript and CSS

- TypeScript is strict; `npm run build` type-checks the UI.
- Put sizes, colors and timings that a theme might change in CSS custom
  properties (see `ui/src/style.css`) rather than hard-coding them.
- Respect `prefers-reduced-motion`, and only animate while something is
  actually moving.

## Reporting bugs and ideas

Use the [issue templates](https://github.com/flxnsee/islet/issues/new/choose).
Good bug reports include your Windows version, your monitor setup and the
output of a run with `RUST_LOG=debug`. For security problems, follow
[SECURITY.md](SECURITY.md) instead of opening a public issue.

## Code of conduct

Everyone taking part is expected to follow the
[code of conduct](CODE_OF_CONDUCT.md).

## License

Islet is under the [PolyForm Shield license](LICENSE): free to use and
change, but not to sell, or to release as a product that competes with it.
Forking it to work on a change is fine.

What you contribute stays yours. By contributing, you agree to license it
under the [MIT license](https://opensource.org/license/mit), so that it can
be released as part of Islet.
