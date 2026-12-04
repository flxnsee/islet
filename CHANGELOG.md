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
- Spring animation between the collapsed and expanded pill, with the hit
  area following the pill as it moves. For now a click toggles the state.
  Pill sizes come from CSS custom properties so themes can change them, and
  `prefers-reduced-motion` switches without animating. UI unit tests run
  with `npm test`.
- Multi-monitor and DPI support: the island is sized for the primary
  monitor's scale, so it looks the same at 100%, 150% and 200%, and it
  moves back to the top center when monitors are added or removed, the
  primary monitor or a resolution changes, or the scale changes. The
  click-through area is rebuilt for the new scale (`islet-windows` display).
