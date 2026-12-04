# Changelog

All notable changes to this project are documented in this file. The format
follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the
project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Cargo workspace with the `islet-app` Tauri shell, Vite and TypeScript UI,
  CI, and `rustfmt`/`clippy` configuration.
- Transparent, borderless, always-on-top island window that never takes focus
  and is centered at the top of the primary monitor (`islet-core` layout).
- Click-through: only the pill catches the mouse, everything else in the
  island window passes clicks to the apps below (`islet-windows` region).
