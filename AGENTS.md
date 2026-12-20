# Islet: a Dynamic Island for Windows

A lightweight, always-on-top "island" for Windows 10/11 that replaces the taskbar. It sits at the top of the screen as a small pill and expands with spring animations to switch and launch apps, show the time and system status, and show live activities (media, timers, battery, volume). It supports seasonal themes that switch automatically by date.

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
- Do not inject into or hook other processes (game and anti-cheat safe). Use only standard window flags and documented Windows APIs. Out-of-context notifications, such as shell hook window messages (`RegisterShellHookWindow`) and `SetWinEventHook` with `WINEVENT_OUTOFCONTEXT`, are fine because they load nothing into other processes.
- Prefer small modules and clear boundaries (see section 4).

---

## 2. Product vision

**Problem:** The Windows taskbar is a fixed strip that always takes up screen space, and Windows has no elegant, glanceable space for live activity such as music, timers, and system status.
**Solution:** A tiny, beautiful island that does the taskbar's job and shows what matters right now, and can be themed to the season.

### Main functions
1. **Taskbar replacement.** Islet takes over from the native taskbar, which it auto-hides while running. From the island you can:
   - see running apps and switch to, minimize, restore, or close them;
   - launch pinned apps;
   - search installed apps from a built-in launcher, and reach Windows' tools and the power buttons;
   - check the date, time, network, sound, and battery, change them in quick settings, and read notifications;
   - use the icons apps put in the tray, and switch the input language.
2. **Live activities.** Media, timers, battery, volume and brightness, and more, shown in the pill as they happen.
3. **Seasonal themes.** Themes that change the island's look by date.

Everything opens in the island itself, never in the native taskbar or its flyouts. The native taskbar is auto-hidden, not removed, so it still slides in from its screen edge, unless the user chooses to hide it completely. Islet receives tray icons the way the taskbar does, as the messages apps send it, and forwards every message to the real taskbar, so nothing is hooked or injected (see 1.6).

### Target users
Windows users who want a polished, minimal desktop with more screen space, streamers and creators, and productivity fans (Pomodoro, timers).

### Principles
1. Unobtrusive: never steals focus (except when you open the launcher to type), hides in fullscreen apps and games.
2. Dependable: as the taskbar, Islet must always be reachable and must never strand you. The native taskbar's previous state comes back when Islet exits, and on the next launch after a crash.
3. Fast: smooth 60 fps animations, tiny binary, idle near zero.
4. Beautiful: spring physics, glassy visuals, delightful seasonal themes.
5. Extensible: themes and widgets are data-driven.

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
- [x] `feat/volume-popup`: volume and brightness change popups
- [x] `feat/timer-widget`: timer, stopwatch, Pomodoro
- [x] `feat/privacy-indicator`: mic and camera in-use indicator
- [x] `feat/fullscreen-aware`: auto-hide for fullscreen apps and games

### Milestone 3: Taskbar
Islet takes over the native taskbar's job. `feat/taskbar-takeover` comes last on purpose, so the native taskbar is only hidden once Islet can do its work.
- [x] `feat/running-apps`: list open windows the way the taskbar does (grouped by app, with icons, attention flash), switch to, minimize, restore, and close them
- [x] `feat/pinned-apps`: pin, unpin, and reorder apps and launch them from the island
- [x] `feat/app-launcher`: Start button that opens the Start menu, plus a built-in launcher with search over installed apps
- [x] `feat/launcher-hotkey`: Alt+Space opens the launcher from any window, given back to fullscreen apps, with a setting to turn it off
- [x] `feat/clock-status`: date and time, network, sound, and battery status, with quick settings and notification center shortcuts
- [x] `feat/window-previews`: live window thumbnails for running apps
- [x] `feat/taskbar-takeover`: auto-hide the native taskbar while Islet runs, restore its previous state on exit and after a crash, setting to turn it off
- [x] `feat/island-auto-hide`: slide the island out of the way when the window in front reaches under it, and bring it back on hover at the top edge
- [x] `feat/tray-and-language`: a chevron that opens the tray's hidden icons, and the input language mark that switches languages
- [x] `feat/taskbar-panels`: the tray's icons, input languages, quick settings with Wi-Fi networks, a calendar with notifications, Windows' tools and power buttons, and recent files, all inside the island

### Milestone 4: Theme engine
- [x] `feat/theme-format`: `theme.json` schema, CSS and assets loader
- [x] `feat/theme-scheduler`: automatic switching by date ranges plus manual override
- [x] `feat/particle-layer`: lightweight particles (snow, confetti, petals), paused when idle
- [x] `feat/theme-winter`: Winter/Christmas built-in theme (first launch theme)
- [x] `feat/theme-halloween`: Halloween built-in theme
- [x] `feat/theme-spring`: Spring built-in theme

### Milestone 5: Polish and distribution
- [x] `feat/settings-ui`: settings window (taskbar, theme, widgets, position, behavior)
- [x] `feat/autostart`: launch at login
- [x] `feat/tray-icon`: system tray menu, for when taskbar takeover is turned off
- [x] `build/installer`: WiX installer (`.msi`)
- [x] `build/custom-installer`: Islet Setup with a live preview and per-user startup and taskbar choices
- [x] `feat/auto-update`: look for new releases, and download, verify and install one in place when asked
- [x] `feat/notifications-peek`: notification preview (permission-gated)
- [x] `feat/landing-page`: a website with the real island on it, published to GitHub Pages from `main`

### Milestone 6: Ecosystem (later)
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
│  ├─ islet-windows/         # Windows API integrations (media, battery, audio, fullscreen, taskbar)
│  ├─ islet-themes/          # theme loader, scheduler, validation
│  └─ islet-app/             # Tauri app, window management, IPC
├─ ui/                       # frontend (pill, widgets, settings)
├─ site/                     # the website, with the real island from ui/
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
- Taking over the taskbar safely: auto-hide the native taskbar with the documented AppBar API (`SHAppBarMessage`), save its previous state, and restore it on exit and on the next launch after a crash.
- Listing windows the way the taskbar does: skip cloaked, tool, and owned windows, handle UWP app frames, and follow virtual desktops.
- Switching apps within Windows' foreground rules, from a window that never takes focus.
- Live thumbnails (`DwmRegisterThumbnail`) draw into a native window, not into the web UI.

---

## 5. How to start working

1. Read sections 1 to 4.
2. Take the next unchecked item from section 3 in order.
3. Create a branch following 1.3, for example `git switch -c chore/project-setup`.
4. Implement the feature, then check the definition of done (1.5).
5. Commit following 1.4, then open a PR to `main`.
6. Tick the item in this file in the same branch and continue.

Start with `chore/project-setup`, then `feat/overlay-window`.
