# Islet: a Dynamic Island for Windows

A lightweight, always-on-top "island" overlay for Windows 10/11. It sits at the top of the screen as a small pill, expands with spring animations to show live activities (media, timers, battery, volume), and supports seasonal themes that switch automatically by date.

---

## 1. Project rules (read first, follow always)

### 1.1 Attribution
- Do not mention any AI assistant, AI tool, or code generator by name anywhere in the project. This covers source code, comments, docs, commit messages, commit trailers, branch names, PR titles and descriptions, config files, and generated metadata.
- Do not add `Co-authored-by` or "Generated with" trailers or lines. Commits are authored by the repository owner only.
- Do not create tool-specific files that are committed to the repo. If tool config is needed locally, add it to `.gitignore`.

### 1.2 Git workflow
- `main` is always stable and buildable. Never commit directly to `main`.
- Create a new branch for every feature, fix, or chore. Branch from an up-to-date `main`.
- **Commit after every completed feature or logical unit of work.** Each commit must build and pass tests and lints.
- Keep commits small and focused: one logical change per commit.
- Merge into `main` via pull request using squash or rebase. Delete the branch after merging.
- Never force-push to `main`. Never rewrite published history.

### 1.3 Branch naming
Format: `<type>/<short-kebab-case-description>`

| Type | Use for | Example |
|---|---|---|
| `feat` | new feature | `feat/media-controls` |
| `fix` | bug fix | `fix/fullscreen-detection` |
| `refactor` | restructure with no behavior change | `refactor/animation-engine` |
| `perf` | performance improvement | `perf/idle-cpu-usage` |
| `docs` | documentation only | `docs/theme-pack-spec` |
| `test` | add or fix tests | `test/theme-scheduler` |
| `chore` | tooling, deps, CI | `chore/setup-ci` |
| `build` | build system, installer | `build/msix-installer` |

Rules: lowercase, hyphen-separated, at most about 4 words, no personal names or ticket noise.

### 1.4 Commit messages
Follow **Conventional Commits**:

```
<type>(<optional scope>): <imperative summary, max 72 chars>

<optional body: what and why, wrapped at 72 chars>

<optional footer: BREAKING CHANGE, Closes #123>
```

- Types: `feat`, `fix`, `refactor`, `perf`, `docs`, `test`, `chore`, `build`, `ci`, `style`, `revert`.
- Imperative mood ("add", not "added"), lowercase summary, no trailing period.
- Examples:
  - `feat(media): add now-playing widget with album art`
  - `fix(window): keep island above fullscreen-exclusive apps`
  - `perf(render): pause particle layer when island is idle`
  - `chore(deps): bump tauri to latest minor`
  - `docs(themes): document theme.json schema`

### 1.5 Definition of done (before every commit)
1. `cargo fmt --all` is clean.
2. `cargo clippy --all-targets -- -D warnings` is clean.
3. `cargo test` passes.
4. The app runs and the feature works manually.
5. Docs or changelog are updated if behavior changed.

### 1.6 Code quality
- Idiomatic Rust, no `unwrap()` or `expect()` in non-test code without a justification comment. Use `thiserror` for library errors and `anyhow` at the app edge.
- Keep idle CPU near 0% and memory small. Performance is a feature.
- Do not inject into or hook other processes (game and anti-cheat safe). Use only standard window flags and documented Windows APIs.
- Prefer small modules and clear boundaries (see section 4).

---

## 2. Product vision

**Problem:** Windows has no elegant, glanceable space for live activity such as music, timers, and system status.
**Solution:** A tiny, beautiful, unobtrusive island that shows what matters right now, and can be themed to the season.

### Target users
Windows users who want a polished desktop, streamers and creators, and productivity fans (Pomodoro, timers).

### Principles
1. Unobtrusive: never steals focus, hides in fullscreen apps and games.
2. Fast: smooth 60 fps animations, tiny binary, idle near zero.
3. Beautiful: spring physics, glassy visuals, delightful seasonal themes.
4. Extensible: themes and widgets are data-driven.

---

## 3. Features and roadmap

Each item is one feature branch with at least one commit.

### Milestone 1: Foundations
- [x] `chore/project-setup`: workspace, CI, fmt/clippy config, `.gitignore`, README
- [x] `feat/overlay-window`: transparent, borderless, always-on-top window centered at the top
- [x] `feat/click-through`: click-through everywhere except the pill hit area
- [x] `feat/pill-animation`: collapse and expand with spring animation
- [x] `feat/multi-monitor-dpi`: correct positioning across monitors and DPI scales

### Milestone 2: Live activities
- [x] `feat/media-controls`: now-playing, album art, play/pause/next via system media transport controls
- [x] `feat/battery-widget`: battery level and charging popup
- [ ] `feat/volume-popup`: volume and brightness change popups
- [ ] `feat/timer-widget`: timer, stopwatch, Pomodoro
- [ ] `feat/privacy-indicator`: mic and camera in-use indicator
- [ ] `feat/fullscreen-aware`: auto-hide for fullscreen apps and games

### Milestone 3: Theme engine
- [ ] `feat/theme-format`: `theme.json` schema, CSS and assets loader
- [ ] `feat/theme-scheduler`: automatic switching by date ranges plus manual override
- [ ] `feat/particle-layer`: lightweight particles (snow, confetti, petals), paused when idle
- [ ] `feat/theme-winter`: Winter/Christmas built-in theme (first launch theme)
- [ ] `feat/theme-halloween`: Halloween built-in theme
- [ ] `feat/theme-spring`: Spring built-in theme

### Milestone 4: Polish and distribution
- [ ] `feat/settings-ui`: settings window (theme, widgets, position, behavior)
- [ ] `feat/autostart`: launch at login
- [ ] `feat/tray-icon`: system tray menu
- [ ] `build/installer`: MSIX or WiX installer
- [ ] `feat/notifications-peek`: notification preview (permission-gated)

### Milestone 5: Ecosystem (later)
- [ ] Widget plugin API
- [ ] Theme gallery and community packs
- [ ] Premium theme packs

---

## 4. Architecture

### Tech stack
| Layer | Choice |
|---|---|
| App shell | Tauri v2 (transparent, always-on-top window) |
| UI | Web UI (Leptos or TypeScript) with CSS and Lottie for themes |
| Windows APIs | `windows` crate (WinRT and Win32) |
| Async and state | `tokio`, `serde` |
| Errors and logging | `thiserror`, `anyhow`, `tracing` |
| Config | `serde` with TOML or JSON in the user config dir |

### Suggested layout
```
islet/
├─ Cargo.toml                # workspace
├─ crates/
│  ├─ islet-core/            # state machine, activities, event bus
│  ├─ islet-windows/         # Windows API integrations (media, battery, audio, fullscreen)
│  ├─ islet-themes/          # theme loader, scheduler, validation
│  └─ islet-app/             # Tauri app, window management, IPC
├─ ui/                       # frontend (pill, widgets, settings)
├─ themes/                   # built-in theme packs
│  └─ winter/
│     ├─ theme.json
│     ├─ style.css
│     └─ assets/
├─ docs/
└─ .github/workflows/
```

### Theme pack format (draft)
```json
{
  "id": "winter",
  "name": "Winter",
  "version": "1.0.0",
  "schedule": { "from": "12-01", "to": "01-06" },
  "styles": "style.css",
  "particles": { "type": "snow", "density": 0.4 },
  "assets": ["assets/lights.json"],
  "reactions": { "mediaPlaying": "lights-twinkle" }
}
```

### Key technical risks
- Click-through with an interactive hit area.
- Staying above the taskbar and fullscreen apps without being invasive.
- Smooth animation with low idle GPU and CPU use.
- Windows 10 vs 11 API differences.
- Notification access requires user permission.

---

## 5. How to start working

1. Read sections 1 to 4.
2. Take the next unchecked item from section 3 in order.
3. Create a branch following 1.3, for example `git switch -c chore/project-setup`.
4. Implement the feature, then check the definition of done (1.5).
5. Commit following 1.4, then open a PR to `main`.
6. Tick the item in this file in the same branch and continue.

Start with `chore/project-setup`, then `feat/overlay-window`.
