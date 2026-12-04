# Islet

[![CI](https://github.com/flxnsee/islet/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/flxnsee/islet/actions/workflows/ci.yml)
![Platform: Windows 10 | 11](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D4)
![Built with Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-24C8DB)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
[![PRs welcome](https://img.shields.io/badge/PRs-welcome-brightgreen)](CONTRIBUTING.md)
[![Good first issues](https://img.shields.io/github/issues/flxnsee/islet/good%20first%20issue?label=good%20first%20issues&color=7057ff)](https://github.com/flxnsee/islet/labels/good%20first%20issue)

A lightweight, always-on-top "island" overlay for Windows 10/11. It sits at the
top of the screen as a small pill, expands with spring animations to show live
activities (media, timers, battery, volume), and supports seasonal themes that
switch automatically by date.

> Status: early development, and a great time to get involved. The roadmap
> and project rules are in [AGENTS.md](AGENTS.md), and
> [CONTRIBUTING.md](CONTRIBUTING.md) walks you through your first pull
> request.

## Requirements

- Windows 10 or 11 with [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/)
  (preinstalled on Windows 11)
- Rust stable (MSVC toolchain), with `rustfmt` and `clippy`
- Node.js 24 or newer

## Getting started

```sh
npm install
npm run tauri dev
```

Build a release installer:

```sh
npm run tauri build
```

## Development checks

Run these before every commit:

```sh
npm run build                               # the Rust build embeds ui/dist
npm test                                    # UI unit tests
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

Set `RUST_LOG=debug` to get more detailed logs.

## Project layout

```
crates/
  islet-core/     platform-independent layout, state and activities
  islet-windows/  Windows API integrations (documented APIs only)
  islet-app/      Tauri app, window management, IPC
ui/               frontend (pill, widgets, settings)
docs/             contributor documentation
.github/          CI, issue templates and automation
```

A guided tour of the code is in
[docs/architecture.md](docs/architecture.md). The `islet-themes` crate and
the `themes/` folder are added as their features land.

## Current behavior

The island is a transparent, borderless, always-on-top window centered at the
top of the primary monitor. It looks the same at any display scale and moves
back into place when monitors, resolutions or scales change. It has no
taskbar button and never takes keyboard focus. Only the pill catches the
mouse: clicks anywhere else in the window, including outside its rounded
corners, go to the apps below. Until the tray menu lands, stop it with
`Ctrl+C` in the `npm run tauri dev` terminal or from Task Manager.

## Contributing

Islet is young, so there is plenty of room to shape it, and you do not need
to know Rust to help:

- **Code:** pick a
  [good first issue](https://github.com/flxnsee/islet/labels/good%20first%20issue)
  or a [help wanted](https://github.com/flxnsee/islet/labels/help%20wanted)
  issue, or the next item on the roadmap in [AGENTS.md](AGENTS.md).
- **UI and animation:** `npm run dev` serves the pill at
  <http://localhost:1420> in any browser, no Rust build needed.
- **Themes and design:** suggest a seasonal theme with a
  [theme request](https://github.com/flxnsee/islet/issues/new?template=theme_request.yml).
- **Testing:** run Islet on your setup (Windows 10, several monitors, high
  DPI, games) and [report](https://github.com/flxnsee/islet/issues/new/choose)
  what you find.

Read [CONTRIBUTING.md](CONTRIBUTING.md) to get started, and see
[SUPPORT.md](SUPPORT.md) if you have a question. Everyone taking part follows
the [code of conduct](CODE_OF_CONDUCT.md).

## License

[MIT](LICENSE)
