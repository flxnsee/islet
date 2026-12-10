//! Islet themes: the theme pack format, its validation and loading.
//!
//! A theme pack is a folder named after the theme's id, holding a
//! `theme.json` manifest (see [`manifest`]), an optional stylesheet and
//! a few assets. The format is documented in `docs/themes.md`.

mod css;
pub mod library;
pub mod manifest;
pub mod pack;
pub mod schedule;
pub mod scheduler;
