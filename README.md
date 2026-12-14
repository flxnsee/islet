<div align="center">

<img src="docs/readme/hero.svg" width="100%" alt="Islet: a tiny dynamic island for Windows. Across the top of a doodled monitor runs one soft pastel line with the start button, apps, a now-playing capsule and the clock, and a little dropdown with the song open under it.">

[![CI](https://github.com/flxnsee/islet/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/flxnsee/islet/actions/workflows/ci.yml)
![Platform: Windows 10 | 11](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D4)
![Built with Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-24C8DB)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
[![PRs welcome](https://img.shields.io/badge/PRs-welcome-brightgreen)](CONTRIBUTING.md)
[![Good first issues](https://img.shields.io/github/issues/flxnsee/islet/good%20first%20issue?label=good%20first%20issues&color=7057ff)](https://github.com/flxnsee/islet/labels/good%20first%20issue)

**A lightweight island for Windows 10 and 11 that replaces the taskbar.**<br>
It sits at the top of your screen as one soft pastel line that holds your apps,
shows live activities (music, timers, battery, volume and brightness) as little
capsules, and dresses up for the season all by itself.

**[⬇️ Download the latest release](https://github.com/flxnsee/islet/releases/latest)** ·
**[🏝️ Try it on the website](https://flxnsee.github.io/islet/)**

[See it in action](#-see-it-in-action) ·
[What it does](#-what-it-does) ·
[Taskbar](#-your-taskbar-up-top) ·
[Seasonal themes](#-seasonal-themes) ·
[Install](#-install) ·
[Roadmap](#-roadmap) ·
[Build from source](#-build-from-source) ·
[Contributing](#-contributing)

</div>

> [!NOTE]
> Islet is young: it does the taskbar's job every day, and there is still
> plenty to shape, which makes it a great time to get involved. The roadmap
> and project rules live in [AGENTS.md](AGENTS.md), and
> [CONTRIBUTING.md](CONTRIBUTING.md) walks you through your first pull
> request.

<img src="docs/readme/divider.svg" width="100%" alt="">

## 🎬 See it in action

Recorded from the real app on Windows 11, in dark mode and wearing its
Winter theme.

<img src="docs/screenshots/tour.gif" width="100%" alt="Screen recording of Islet. The pointer rests on the browser in the line, live previews of its two windows open, and a click on one brings it to the front. A click on the code editor switches to it. Next it skips to the next track in the now-playing capsule, opens the clock's calendar and starts a Pomodoro, which joins the line as a capsule. Then the volume changes and its popup springs in and out.">

<details>
<summary><b>The whole desktop, with the Windows taskbar out of the way</b></summary>
<br>
<img src="docs/screenshots/desktop.png" width="100%" alt="Screenshot of a full Windows desktop with a code editor, a browser and a terminal open and no taskbar at the bottom. Islet's line sits at the top center with the running apps, a now-playing capsule, the input language, the clock and the status marks.">
</details>

<img src="docs/readme/divider.svg" width="100%" alt="">

## 🫧 What it does

<img src="docs/readme/up-close.svg" width="100%" alt="The island up close: one soft line with start and search, pinned apps, running apps, notches between them, a now-playing capsule, a timer, the tray and input language, the clock and calendar, and quick settings. Below it, short popups: Charging 82%, Volume 60%, Microphone · Discord and Pomodoro break.">

| | |
|---|---|
| 🎵 **Now playing** | Follows the media session Windows shows in its own media flyout. A peach capsule in the line shows the album art, the title and a level meter that only moves while music plays. Hover over it to pause, resume or skip tracks. |
| ⏱️ **Timers** | Click the clock to start a countdown, stopwatch or Pomodoro. Hover over the timer to pause, resume, stop or skip to the next Pomodoro phase. |
| 🔋 **Battery popups** | A short capsule pops up when the charger goes in or out, when the battery is full, and at 20% and 10%. Mint on the charger, rose when low. PCs without a battery never see it. |
| 🌀 **Spring physics** | Apps and capsules spring in and out, the line grows and shrinks, digits roll and the highlight glides, all with real spring physics. `prefers-reduced-motion` turns it off. |
| 👻 **Stays out of your way** | No taskbar button, never steals keyboard focus, and only the line and its dropdowns catch the mouse: clicks anywhere else go straight to the apps below. |
| 🖥️ **Any monitor, any scale** | Looks the same at 100%, 150% and 200%, and hops back to the top center when monitors, resolutions or scales change. |
| 🪶 **Light as a feather** | Updates arrive as system events, so nothing is polled and the island is built to idle near 0% CPU. It uses only standard window flags and documented Windows APIs, and never hooks or injects into other apps. |

<img src="docs/readme/divider.svg" width="100%" alt="">

## 🧭 Your taskbar, up top

Islet takes over from the Windows taskbar, so the strip at the bottom of
your screen can get out of the way. From the island you can:

- 🪟 **Switch apps:** see what's running, grouped by app, and switch to,
  minimize or close any window, with live previews.
- 📌 **Launch apps:** keep your favourites pinned, press Alt+Space in any
  window to search your installed apps, and open files you used lately.
- 🕒 **Glance at status:** the date and time with a calendar, network,
  sound and battery, and your notifications, with a peek at each new one.
- 🎛️ **Change things:** Wi-Fi and its networks, Bluetooth, airplane mode,
  volume and brightness, the input language, and the apps in the tray, all
  without the old taskbar. A right click on Start has Windows' tools and
  the power buttons.

<img src="docs/screenshots/launcher.gif" width="100%" alt="Screen recording of the launcher. A click on Start opens the search box, typing snip finds Snipping Tool, and Enter starts it. Its icon springs into the line.">

| Calendar, timers and notifications | Quick settings |
|:---:|:---:|
| <img src="docs/screenshots/clock.png" width="400" alt="Screenshot of the clock's dropdown: the date, a calendar of the month, buttons for 5 and 15 minute timers, a Pomodoro and a stopwatch, and the latest notifications."> | <img src="docs/screenshots/quick-settings.png" width="400" alt="Screenshot of the quick settings: tiles for Wi-Fi, Bluetooth, airplane mode and the battery, and sliders for volume and brightness. The network's name is blurred."> |

While Islet runs, the native taskbar is set to auto-hide, not removed, so it
still slides in from the edge if you want it. Islet
puts back your previous taskbar setting when it exits, and on the next launch
after a crash. To keep the taskbar as it is, turn off "Hide the Windows
taskbar" in the settings, which the gear in the clock's dropdown opens. Islet
then adds an icon to the system tray, which opens the settings and has a menu to
quit Islet. The clock's dropdown has a Quit button too. To have Islet there every
time you sign in, turn on "Start with Windows" in the settings.

When a window reaches under the island, like a maximized browser with its
tabs at the top edge, the island slides up out of the way and leaves a thin
sliver at the top of the screen. Rest the pointer on the sliver to bring it
back.

<img src="docs/screenshots/slide-away.gif" width="100%" alt="Screen recording of a browser window moving up under the island. The island slides off the top of the screen, comes back over the window while the pointer is at the top edge, and returns for good when the window moves away.">

<img src="docs/readme/divider.svg" width="100%" alt="">

## 🎨 Seasonal themes

<img src="docs/readme/seasons.svg" width="100%" alt="Winter with snow and fairy lights, Halloween with a pumpkin and bats, and Spring with daisies and falling petals.">

Islet dresses itself by the date.

- **Spring** (March 20 to May 31) brings a leafy vine and falling pink
  petals. Play music and two daisies open beside the clock.
- **Autumn** (September 1 to November 30) brings amber and rust leaves that
  drift down. Play music and a leaf beside the clock rustles.
- **Halloween** (October 24 to 31) brings rising embers and bats that
  flutter as you move onto the island. Music lights up the pumpkin.
- **Winter** (December 1 to January 6) brings icy colours, falling and
  settled snow, and fairy lights that twinkle while music plays.

Pick a theme in Settings to wear it all year, or [make your own](docs/themes.md)
with a `theme.json`, a stylesheet and a few assets.

<img src="docs/screenshots/themes.gif" width="100%" alt="Screen recording of the settings window. Picking Halloween, Spring, Islet's own look and Winter changes the island and the window's colours right away.">

<img src="docs/screenshots/theme-lines.png" width="100%" alt="Screenshots of the island in each theme, from top to bottom: Winter with fairy lights and snow, Spring with a vine and daisies, Halloween with a glowing pumpkin and bats, and Islet's own look.">

Want to draw one? Open a
[theme request](https://github.com/flxnsee/islet/issues/new?template=theme_request.yml)
and tell us what you have in mind.

<img src="docs/readme/divider.svg" width="100%" alt="">

## 📦 Install

1. Download **`Islet_<version>_x64_Setup.exe`** from the
   [latest release](https://github.com/flxnsee/islet/releases/latest).
   If the release only lists **`Islet_<version>_x64_en-US.msi`**, run
   that directly. Both use Windows Installer and are currently unsigned.
2. In Islet Setup, choose whether to auto-hide the taskbar and start
   Islet when you sign in. The preview shows how the taskbar will look.
   Click **Install location** to change the folder on a first install.
3. Click **Install Islet**. Windows asks for administrator permission
   to install for everyone on this PC. Your preferences apply only to
   your account. Choose **Launch Islet** or open it later from Start.

Setup includes the MSI. If WebView2 is missing, Setup offers the standard
MSI wizard, which can download WebView2. You can change both preferences
in Islet Settings after launch.

Islet updates itself: when a new version is out, the
clock's dropdown offers it, and one click downloads and installs it, then
starts Islet again. It only looks for updates, never installs them, until
you ask, and "Look for updates" in its settings turns looking off. A newer
installer run by hand also upgrades Islet in place. To remove it, use
**Settings > Apps**: the taskbar comes back as it was, and your Islet
settings and themes stay. Islet needs Windows 10 or 11 with
[WebView2](https://developer.microsoft.com/microsoft-edge/webview2/), which
Windows 11 already has.

<img src="docs/readme/divider.svg" width="100%" alt="">

## 🧭 Roadmap

<img src="docs/readme/roadmap.svg" width="100%" alt="A treasure map of the roadmap. 1 Foundations, 2 Live activities, 3 Taskbar and 4 Theme engine are done. 5 Polish and ship is where we are, with the installer out. 6 Ecosystem comes later.">

| | Milestone | What's on the island |
|---|---|---|
| ✅ | **1 · Foundations** | Overlay window, click-through, spring animation, multi-monitor and DPI |
| ✅ | **2 · Live activities** | ✓ media controls · ✓ battery · ✓ volume and brightness · ✓ fullscreen-aware · ✓ timers · ✓ mic and camera indicator |
| ✅ | **3 · Taskbar** | ✓ running apps · ✓ pinned apps · ✓ Start and app search · ✓ clock and status · ✓ window previews · ✓ taking over from the native taskbar · ✓ tray icons and input languages · ✓ every panel inside the island |
| ✅ | **4 · Theme engine** | ✓ `theme.json` · ✓ date scheduler · ✓ particles · ✓ Winter · ✓ Halloween · ✓ Spring |
| ✅ | **5 · Polish and ship** | ✓ settings window · ✓ launch at login · ✓ tray icon · ✓ installer · ✓ updates in place · ✓ notification peek |
| 🌱 | **6 · Ecosystem** | Widget plugins, theme gallery, community packs |

The full, always-current checklist is in [AGENTS.md](AGENTS.md#3-features-and-roadmap).

<img src="docs/readme/divider.svg" width="100%" alt="">

## 🚀 Build from source

You will need:

- Windows 10 or 11 with [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/)
  (already there on Windows 11)
- Rust stable (MSVC toolchain), with `rustfmt` and `clippy`
- Node.js 24 or newer

Then:

```sh
npm install
npm run tauri dev
```

Build both installers on x64 Windows with PowerShell installed.

```sh
npm run setup
```

Find `Islet_<version>_x64_Setup.exe` in `target/release/bundle/` and its
MSI in the `msi/` subfolder. Use `npm run tauri build` to build just the
MSI. Run `cargo run -p islet-setup` to preview Setup without a payload.
After building the MSI, `./crates/islet-setup/package.ps1 -Verify` in
PowerShell also tests cancellation and extraction into a temporary
folder, without registering an installation on this PC.

> [!TIP]
> Stop Islet with the Quit button in the clock's dropdown, which also puts the
> native taskbar back. Set `RUST_LOG=debug` for more detailed logs.

### 🧪 Checks before every commit

```sh
npm run build                               # the Rust build embeds ui/dist
npm test                                    # UI unit tests
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

### 📂 Where things live

```
crates/
  islet-core/     platform-independent layout, state and activities
  islet-themes/   theme packs: format, checks and loading
  islet-windows/  Windows API integrations (documented APIs only)
  islet-app/      Tauri app, window management, IPC
ui/               frontend (the line, capsules, settings)
themes/           built-in themes
docs/             contributor documentation
.github/          CI, issue templates and automation
```

A guided tour of the code is in [docs/architecture.md](docs/architecture.md),
and the theme pack format is in [docs/themes.md](docs/themes.md).

<img src="docs/readme/divider.svg" width="100%" alt="">

## 🤝 Contributing

Islet is young, so there is plenty of room to shape it, and you do not need
to know Rust to help:

- 🦀 **Code:** pick a
  [good first issue](https://github.com/flxnsee/islet/labels/good%20first%20issue),
  a [help wanted](https://github.com/flxnsee/islet/labels/help%20wanted)
  issue, or the next item on the roadmap in [AGENTS.md](AGENTS.md).
- 💅 **UI and animation:** `npm run dev` serves the island at
  <http://localhost:1420> in any browser, no Rust build needed. Add `?demo`
  to the URL for a fake media session, then press `c`, `f`, `l` or `k` to try
  the battery popups.
- 🎨 **Themes and design:** suggest a seasonal theme with a
  [theme request](https://github.com/flxnsee/islet/issues/new?template=theme_request.yml).
- 🔍 **Testing:** run Islet on your setup (Windows 10, several monitors, high
  DPI, games) and [tell us](https://github.com/flxnsee/islet/issues/new/choose)
  what you find.

Read [CONTRIBUTING.md](CONTRIBUTING.md) to get started, and see
[SUPPORT.md](SUPPORT.md) if you have a question. Everyone taking part follows
the [code of conduct](CODE_OF_CONDUCT.md).

## 📜 License

[MIT](LICENSE), so go wild.

<div align="center">
<br>
<sub>doodled with ♥, crayons and a little spring physics</sub>
</div>
