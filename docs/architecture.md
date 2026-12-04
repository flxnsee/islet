# Architecture tour

A short guided tour of the code, so you know where to look before you change
something. The planned architecture and the theme format draft are in
[AGENTS.md](../AGENTS.md#4-architecture).

## The big picture

Islet is a [Tauri 2](https://tauri.app/) app: a Rust process owns a single
transparent, always-on-top window, and a web UI inside that window draws the
pill. The two talk through Tauri commands.

```
┌──────────────────────── island window (WebView2) ────────────────────────┐
│  ui/  TypeScript + CSS                                                   │
│    main.ts ── Pill (pill.ts) ── Spring (spring.ts)                       │
│       └──── trackHitArea (hitArea.ts) ──┐                                │
└─────────────────────────────────────────┼────────────────────────────────┘
                                          │ invoke("set_hit_area", …)
┌─────────────────────────────────────────▼────────────────────────────────┐
│  crates/islet-app       Tauri shell, commands, window placement          │
│     ├── crates/islet-core      geometry and state, no OS calls, tested   │
│     └── crates/islet-windows   documented Win32/WinRT calls              │
└──────────────────────────────────────────────────────────────────────────┘
```

## Crates

| Crate | What lives there | Runs on |
|---|---|---|
| `islet-core` | Platform-independent logic: screen layout (`layout.rs`) and converting the pill's bounds into a physical-pixel hit area (`hit_area.rs`). Pure functions with unit tests. | any OS |
| `islet-windows` | Thin wrappers over documented Windows APIs: window regions for click-through (`region.rs`) and monitor and DPI change notifications (`display.rs`). Only ever touches Islet's own windows. | Windows |
| `islet-app` | The Tauri app: startup and logging (`lib.rs`), placing the window and moving it back when displays change (`window.rs`), and the `set_hit_area` command (`hit_area.rs`). Window settings live in `tauri.conf.json`. | Windows |

Rule of thumb: if logic can be written without calling Windows, it belongs in
`islet-core` where it is easy to test. `islet-windows` should stay a thin,
boring layer, and `islet-app` wires the two together.

## The UI

| File | Role |
|---|---|
| `ui/index.html` | The single `#island` element. |
| `ui/src/style.css` | Pill look and sizes as CSS custom properties, so themes can override them. |
| `ui/src/spring.ts` | A small damped-spring simulation with fixed substeps. `EXPAND` and `COLLAPSE` are the two presets. |
| `ui/src/pill.ts` | The `Pill` class: reads target shapes from CSS, drives width, height and radius with springs, and honors `prefers-reduced-motion`. |
| `ui/src/hitArea.ts` | Watches the pill's size and reports it to Rust at most once per frame. Does nothing outside Tauri, so the UI also runs in a normal browser. |
| `ui/src/main.ts` | Wires it together. For now a click toggles the pill. |

## How click-through works

The window is bigger than the pill so the pill has room to grow. Only the
pill should catch the mouse:

1. On startup, `window::show_island` places the window at the top center of
   the primary monitor and clears its region, so the whole window lets clicks
   through while the UI loads.
2. When the pill appears or changes size, `trackHitArea` calls the
   `set_hit_area` command with the pill's bounds in CSS pixels.
3. `islet-core` converts those to a rounded rectangle in physical pixels,
   using the window's DPI scale.
4. `islet-windows` applies it with `SetWindowRgn`. Windows only delivers
   mouse input inside the region, so clicks elsewhere reach the apps below.
   There is no polling and no input hook, so this costs nothing while idle.
5. When monitors, resolutions or DPI scales change, `display.rs` reports it,
   the window moves back to the top center, and the region is rebuilt for
   the new scale.

## Adding a live activity

Most roadmap items (battery, volume, media, timers) follow the same shape:

1. Model the activity's state and any decisions about it in `islet-core`,
   with unit tests.
2. Read the data from Windows in `islet-windows`, preferring change events
   over polling to keep idle CPU near zero.
3. In `islet-app`, subscribe to those events and forward them to the UI with
   a Tauri event, or expose a command the UI can call.
4. Render it in `ui/`, keeping theme-able values in CSS custom properties.

## Tests

- Rust unit tests sit in a `#[cfg(test)]` module at the end of each file.
  Run `cargo test`, or `cargo test -p islet-core` on a non-Windows machine.
- UI tests sit next to their module as `*.test.ts` and run with `npm test`.
