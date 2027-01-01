<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/banner-dark.png">
  <img src="docs/readme/banner-light.png" width="100%" alt="Islet: a tiny island that replaces the Windows taskbar. A soft rounded line holds five pastel app icons, a now-playing disc with level bars, and the time, 10:24, with notches between them.">
</picture>

<br>

**[Download for Windows](https://github.com/flxnsee/islet/releases/latest)**
&nbsp;·&nbsp;
**[Try it in your browser](https://flxnsee.github.io/islet/)**

Free, for Windows 10 and 11

</div>

<br>

## Your taskbar could be this small

Islet moves your apps, music, timers, clock and quick settings into one soft
line at the top or bottom of the screen. The Windows taskbar slides out of the way.

| Before | With Islet |
|:---:|:---:|
| <img src="docs/screenshots/before.webp" alt="A Windows desktop with the taskbar along the bottom."> | <img src="docs/screenshots/after.webp" alt="The same desktop without the taskbar, and with Islet's line at the top center."> |

<img src="docs/screenshots/tour.webp" width="100%" alt="Screen recording of Islet: live previews open under the app icons, a click switches to Calculator, music skips to the next track, and the volume pops up in the line.">

## Two letters find any app

Press <kbd>Alt</kbd>+<kbd>Space</kbd> in any window, type, and press
<kbd>Enter</kbd>. Pin the apps you use most and they stay in the line.

<img src="docs/screenshots/launcher.webp" width="100%" alt="Screen recording of the launcher: it opens over the windows, the letters s and n find Snipping Tool, and Enter starts it. Its icon springs into the line.">

## Music and timers live in the line

What's happening now shows up as a small capsule and leaves when it's done.
Rest the pointer on one to pause, skip or stop it.

<img src="docs/screenshots/live.webp" width="100%" alt="Screen recording of live activities: the music capsule turns into its controls, pauses and plays, then a Pomodoro starts from the clock and counts down beside it.">

Volume, brightness, the charger, a low battery, new notifications and apps that
start using your camera or microphone pop up the same way.

## Everything the taskbar did

- **Apps:** switch, minimize and close windows, with live previews. Right-click
  an app for its recent files, or to end it when it no longer responds.
- **Clock:** a calendar and timers.
- **Notifications:** the bell beside the clock lists them, and a dot on it
  says a new one came.
- **Quick settings:** Wi-Fi networks, Bluetooth, a combined wireless switch, volume and
  brightness.
- **Tray and languages:** the icons apps keep in the tray, and your input
  languages.
- **Start:** your pinned apps and the ones you start most, above all the
  others. Right-click it for Windows' tools and the power buttons.

| Calendar and timers | Quick settings |
|:---:|:---:|
| <img src="docs/screenshots/clock.webp" width="400" alt="The clock's dropdown: the date, a calendar of the month, and buttons to start a timer, a Pomodoro or a stopwatch."> | <img src="docs/screenshots/quick-settings.webp" width="400" alt="Quick settings: tiles for Wi-Fi, Bluetooth, both together and the battery, and sliders for volume and brightness."> |

Click the picture of your screen in Settings to put the island at the top
or the bottom, on the left, in the center or on the right. At the bottom,
panels open upward.

When a window reaches the island, it slides out of the way. Point at the
visible sliver to bring it back. Turn on **Dock the island** to reserve a
strip at that edge so maximized windows stop there. The island still hides
for fullscreen apps and games.

<img src="docs/screenshots/slide-away.webp" width="100%" alt="Screen recording of a window being maximized: the island slides off the top of the screen, then comes back while the pointer is at the top edge.">

## It dresses for the season

Winter brings snow and fairy lights, spring brings petals, autumn brings falling
leaves, and Halloween brings bats. Islet changes by date, or wears the one you
pick all year. For no season at all, there is Plain: greys, thin lines and no
decoration.

<img src="docs/screenshots/seasons.webp" width="100%" alt="Screen recording of the island in each theme: Winter with snow and fairy lights, Spring with a vine and daisies, Autumn with falling leaves, and Halloween with bats and a glowing pumpkin.">

A theme is a small folder with a `theme.json` and a stylesheet.
[Make your own](docs/themes.md), or
[suggest one](https://github.com/flxnsee/islet/issues/new?template=theme_request.yml).

## Quit, and your old taskbar is back

Islet never removes the Windows taskbar. It sets it to auto-hide, and it still
slides in from its edge when you want it. When you quit, your own taskbar
setting comes back. If Islet ever crashes, the setting comes back the next time
it starts.

If you never want to see it slide in, turn on **Hide the taskbar completely**
in the settings. It comes back in the same way.

You can also keep both: turn off **Hide the Windows taskbar** in the settings.

## Install

1. Download **`Islet_<version>_x64_Setup.exe`** from the
   [latest release](https://github.com/flxnsee/islet/releases/latest).
2. Choose whether to hide the taskbar and start Islet when you sign in. You can
   change both later.
3. Click **Install Islet**. Windows asks for administrator permission, because
   it installs for everyone on the PC.

<p align="center">
  <img src="docs/screenshots/setup.webp" width="480" alt="Islet Setup, with a preview of the desktop and two choices: hide the Windows taskbar and start Islet when you sign in.">
</p>

### Or run it portable

Download **`Islet_<version>_x64_portable.zip`**, unzip it anywhere, even
on a USB stick, and run `islet.exe`. Nothing is installed, and no
administrator is needed. Islet keeps its settings, pins and themes in the
`data` folder next to `islet.exe` instead of your user profile, so moving
the folder moves all of it. It needs
[WebView2](https://developer.microsoft.com/microsoft-edge/webview2/), which
Windows 11 already has.

## Questions

<details>
<summary><b>Windows shows a warning when I open the installer</b></summary>
<br>

The installer isn't signed yet. If you downloaded it from this repository,
choose **More info**, then **Run anyway**.
</details>

<details>
<summary><b>Where are the settings, and how do I quit?</b></summary>
<br>

Click the clock. The gear opens the settings, where you can move the island,
choose what it shows and pick a theme. **Quit** is there too.
</details>

<details>
<summary><b>Does it work next to games?</b></summary>
<br>

Islet doesn't inject into or hook other apps, and uses documented Windows APIs.
It hides while a fullscreen app or game is in front on its monitor, and leaves
<kbd>Alt</kbd>+<kbd>Space</kbd> to it.
</details>

<details>
<summary><b>Does it work with several monitors?</b></summary>
<br>

The island follows your primary monitor when you change displays, resolution
or scale. It starts at the top center. You can choose either edge and change
the horizontal alignment in Settings.
</details>

<details>
<summary><b>How does it update?</b></summary>
<br>

Islet checks GitHub ten seconds after launch and every five minutes after
that. When a new version is available, click **Update now** in the island
to install it. If you miss the notice, the update stays under the clock
and in Settings. Turn off **Look for updates** in Settings to stop automatic
checks.

In a portable copy, **Download** opens the release page. Download the new
`.zip` and unzip it over the old one to keep your `data` folder.
</details>

<details>
<summary><b>How do I remove it?</b></summary>
<br>

Use **Settings > Apps** in Windows. Your taskbar comes back as it was. Your
settings and themes stay in `%APPDATA%\app.islet.desktop`.

For the portable copy, quit Islet and run `islet.exe --clean-up`, which
removes it from the apps that start with Windows and puts the taskbar back.
Then delete its folder.
</details>

<details>
<summary><b>The release has an <code>.msi</code> too. Which one do I need?</b></summary>
<br>

Islet Setup is the one to use. The `.msi` is the same app with the standard
Windows wizard. It can also download
[WebView2](https://developer.microsoft.com/microsoft-edge/webview2/), which
Islet needs and Windows 11 already has.
</details>

## Help shape it

Islet is built with Rust, [Tauri](https://tauri.app) and TypeScript. With Rust,
the C++ Build Tools and Node.js 24 installed:

```sh
npm install
npm run tauri dev
```

You don't need Rust to work on the look: `npm run dev` runs the island in your
browser at <http://localhost:1420/?demo>.

- Start with [CONTRIBUTING.md](CONTRIBUTING.md) and the
  [good first issues](https://github.com/flxnsee/islet/labels/good%20first%20issue).
- See how it works in [docs/architecture.md](docs/architecture.md), and what's
  planned in the [roadmap](AGENTS.md#3-features-and-roadmap).
- [Report a problem](https://github.com/flxnsee/islet/issues/new/choose), or
  read [what's new](CHANGELOG.md).

## License

Islet is free to use, and its code is here to read and change. You may not
sell it, or release it or a changed copy as a product that competes with it.
The [PolyForm Shield license](LICENSE) has the exact terms, and
[NOTICE.md](NOTICE.md) lists the parts that are under the MIT license.
