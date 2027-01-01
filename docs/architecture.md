# Architecture tour

A short guided tour of the code, so you know where to look before you change
something. The planned architecture and the theme format draft are in
[AGENTS.md](../AGENTS.md#4-architecture).

## The big picture

Islet is a [Tauri 2](https://tauri.app/) app: a Rust process owns a single
transparent, always-on-top window, and a web UI inside that window draws the
island: one soft line at the selected screen edge. The two talk through Tauri
commands.

```
┌──────────────────────── island window (WebView2) ────────────────────────┐
│  ui/  TypeScript + CSS                                                   │
│    main.ts ── line views (appsView.ts, clock.ts, capsules, popups)       │
│       ├──── motion.ts ── springEasing (spring.ts)                        │
│       └──── trackHitArea (hitArea.ts) ──┐                                │
└─────────────────────────────────────────┼────────────────────────────────┘
                                          │ invoke("set_hit_area", …)
┌─────────────────────────────────────────▼────────────────────────────────┐
│  crates/islet-app       Tauri shell, commands, window placement          │
│     ├── crates/islet-core      geometry and state, no OS calls, tested   │
│     ├── crates/islet-themes    theme packs: format, checks, loading      │
│     └── crates/islet-windows   documented Win32/WinRT calls              │
└──────────────────────────────────────────────────────────────────────────┘
```

## Crates

| Crate | What lives there | Runs on |
|---|---|---|
| `islet-core` | Platform-independent logic: screen layout (`layout.rs`), converting the bounds of the island's shapes into physical-pixel hit areas (`hit_area.rs`), the now-playing model that decides what to show, where playback is, and filters out repeated updates (`media.rs`), the accent colour setting (`accent.rs`), the background setting and whether a colour is dark (`background.rs`), reading LRC lyrics, picking the song from LRCLIB's answers and caching them (`lyrics.rs`), the battery model that decides when to pop up (`battery.rs`), the volume and brightness level tracker (`level.rs`), the fullscreen model that decides when to hide the island (`fullscreen.rs`), the zone under the island and when the window in front covers it (`cover.rs`), the countdown, stopwatch and Pomodoro timer (`timer.rs`), the privacy model that names apps using the camera or microphone and decides when to pop up (`privacy.rs`), the running apps model that lists windows by the taskbar's rules, groups them by app and decides what a click does (`apps.rs`), pinned apps and the pins file (`pins.rs`), the launcher's catalog of installed apps without documents, links or uninstallers (`launcher.rs`), the apps pinned to the launcher and how much each was started from it, ranked with a 30-day half-life, and their file (`launcher_memory.rs`), where a window preview's thumbnail goes in its frame and keeping one thumbnail per previewed window (`preview.rs`), the network and sound readings and the input languages to choose from (`status.rs`), tray icons and what a click on one tells its app (`tray_icons.rs`), quick settings commands, Wi-Fi signal bars and the list of networks (`quick.rs`), the notifications to list (`notifications.rs`), Windows' tools, the power buttons and recent files (`system.rs`), the taskbar takeover's startup and exit decisions with the saved taskbar state (`taskbar.rs`), the docked strip and its record (`dock.rs`), the settings file (`settings.rs`), what Windows' records about startup apps mean (`autostart.rs`), when the tray icon shows and what its menu offers (`tray.rs`), and a small PNG encoder for app icons (`icon.rs`). Pure functions with unit tests. | any OS |
| `islet-themes` | Theme packs: the `theme.json` manifest with every field checked as it is read (`manifest.rs`), days of the year and seasons that may run across the new year (`schedule.rs`), picking the chosen theme or the one in season (`scheduler.rs`), finding themes in the user's folder and the built-in one (`library.rs`), finding the `url(…)` references in a stylesheet (`css.rs`), and loading a pack from its folder with its files as `data:` URLs, never outside the pack (`pack.rs`). The format is documented in [themes.md](themes.md). | any OS |
| `islet-windows` | Thin wrappers over documented Windows APIs: window regions for click-through (`region.rs`), monitor and DPI change notifications (`display.rs`), the system media session and its timeline on a worker thread (`media.rs`), battery and charger events from `PowerManager` (`battery.rs`), Windows' accent colour from `UISettings` (`accent.rs`), the default output volume through Core Audio (`volume.rs`), built-in display brightness notifications (`brightness.rs`) fullscreen app notifications from the shell, with showing and hiding the island without focus (`fullscreen.rs`), reserving the docked strip (`dock.rs`), claiming Alt+Space for the launcher (`hotkey.rs`), following whether the window in front reaches under the island with out-of-context window events (`cover.rs`), camera and microphone use from the capability access records in the registry (`privacy.rs`), listing other apps' windows with their app, name and icon, switching to, minimizing or closing them, and starting apps (`apps.rs`), and following window changes through the shell hook and out-of-context window events, with the pinned apps and the launcher's installed apps (`apps_watch.rs`), reading the shell's Apps folder (`launcher.rs`), the network connection from `NetworkInformation` (`network.rs`), opening Windows' tools and settings pages (`shell.rs`), receiving tray icons as the taskbar does and passing clicks to their apps (`tray_host.rs`), the Wi-Fi and Bluetooth radios and the screen's brightness (`quick.rs`), Wi-Fi networks through the Native Wifi API (`wifi.rs`), notifications through `UserNotificationListener` (`notifications.rs`), lock, sleep, restart and shut down (`power.rs`), COM on a thread for a while (`com.rs`), live window thumbnails from the window manager (`thumbnail.rs`), keeping Windows from painting a title bar into the frameless windows (`frame.rs`), the taskbar's auto-hide setting with Explorer restarts and the end of the session (`taskbar.rs`), hiding the taskbar's windows on every monitor (`taskbar_hide.rs`), sharing the takeover with other Islets in the session (`taskbar_share.rs`), starting with Windows through the `Run` key (`autostart.rs`), where Windows keeps app settings and its own programs (`folder.rs`), and looking for DLLs in System32 only (`dll.rs`). Never hooks or injects into other processes. | Windows |
| `islet-app` | The Tauri app: startup and logging (`lib.rs`), placing the window and moving it back when displays change, and the `quit` command (`window.rs`), the `set_hit_area` command (`hit_area.rs`), the `media-changed` event with the `media_state` and `media_command` commands (`media.rs`), looking up the lyrics of the song playing on LRCLIB while the setting is on, with the `lyrics-changed` event and the `lyrics_state` command (`lyrics.rs`), the `battery-changed` event with the `battery_state` command (`battery.rs`), the `accent-changed` event with the `accent_state` command (`accent.rs`), the `level-changed` event (`level.rs`), hiding the island behind fullscreen apps (`fullscreen.rs`), the `island-covered` event with the `cover_state` command (`cover.rs`), the `timer-changed` event with the `timer_state` and `timer_command` commands (`timer.rs`), the `privacy-changed` event with the `privacy_state` command (`privacy.rs`), the `apps-changed` event with the `apps_state`, `apps_command`, `end_app` and `app_icon` commands, with pins saved in the config folder (`apps.rs`), the `launcher_apps`, `launcher_focus`, `launcher_memory` and `launcher_remember` commands, with the launcher's pins and use saved in the config folder (`launcher.rs`), the launcher's shortcut with the `launcher-shortcut` and `shortcut-changed` events and the `shortcut_state` command (`shortcut.rs`), the `status-changed` event with the `status_state` command (`status.rs`), the `tray-changed` event with the `tray_state` and `tray_click` commands (`tray_icons.rs`), the `quick_state`, `quick_command`, `wifi_networks` and `wifi_connect` commands (`quick.rs`), the `notifications_state`, `dismiss_notification` and `open_notification` commands (`notifications.rs`), the `open_tool`, `power`, `input_languages`, `set_input_language`, `recent_files` and `open_recent` commands (`system.rs`), the `set_previews` command that places live window thumbnails (`preview.rs`), keeping `settings.json` and putting its changes into effect, with the `settings-changed` event and the `settings_state` and `change_settings` commands (`settings.rs`), the settings window with the `open_settings` and `show_settings` commands (`settings_window.rs`), keeping Islet light or dark whatever Windows uses (`look.rs`), launch at login with the `autostart_state`, `set_autostart` and `open_startup_apps` commands (`autostart.rs`), the theme for the day and the themes to choose from with the `theme_state`, `theme_list` and `open_themes_folder` commands (`theme.rs`), taking over the native taskbar and putting it back (`taskbar.rs`), docking the island (`dock.rs`), and the icon in the system tray (`tray.rs`). Window settings live in `tauri.conf.json`. | Windows |

Rule of thumb: if logic can be written without calling Windows, it belongs in
`islet-core` where it is easy to test. `islet-windows` should stay a thin,
boring layer, and `islet-app` wires the two together.

## The UI

| File | Role |
|---|---|
| `ui/index.html` | The line (`#line`) with its app row, slots for the media, timer and popup capsules, the bell and the clock, plus the dropdown and tooltip. |
| `ui/src/style.css` | The look: pastel tints, the line, notches, capsules and dropdowns, with colours and easings as CSS custom properties so themes can override them. Follows the system's light or dark mode. |
| `ui/src/spring.ts` | A small damped-spring simulation with fixed substeps, `SOFT` and `POP` presets, and `springEasing`, which turns a spring into a CSS `linear()` easing. |
| `ui/src/motion.ts` | Shared motion: easings published as CSS properties, keyed rows whose items spring in and out (`reconcile`), slots that swap content while springing to the new width (`morph`), rolling digits, icon swaps, and a frame loop that only runs while something moves. Honors `prefers-reduced-motion`. |
| `ui/src/notch.ts` | The notch dividers: a mask that bites two semicircles out of the line at each `.sep` and follows them as they move. |
| `ui/src/tooltip.ts` | One tooltip bubble for everything marked `data-tip`, gliding from item to item. |
| `ui/src/dropdown.ts` | The dropdown under the line: grows out of the item that opened it, closes on a click elsewhere in the island or when the pointer has left the island for a moment (unless it is typed into, like the launcher), and tells its opener when it closes. |
| `ui/src/popup.ts` | The popup slot: a tinted capsule that springs in for a few seconds; a new one crossfades over the last, the same one updates in place. How long they stay follows the settings. |
| `ui/src/icons.ts` | The island's own stroke icons, plus the volume, battery and network glyphs. |
| `ui/src/hitArea.ts` | Reports the line, an open dropdown and the tooltip, each with room for its shadow, to Rust at most once per frame. Does nothing outside Tauri, so the UI also runs in a normal browser. |
| `ui/src/clock.ts` | The clock at the end of the line, redrawn on the minute; its dropdown shows the date, a calendar to leaf through, quick timers, a gear for the settings window, and Quit. |
| `ui/src/calendar.ts` | The weeks of a month, Monday first, with today marked, and the names of the weekdays and the month. |
| `ui/src/notificationsView.ts` | The bell before the clock and its panel of notifications, read every few seconds while it is open, with dismiss, Clear all, and a way to ask for access. A peek marks the bell until the panel displays that notification. |
| `ui/src/system.ts` | Every call the panels make to Rust, in one object the demo can replace, and the tray's icons merged by revision. |
| `ui/src/systemDemo.ts` | Development only: stands in for Windows behind the panels in `?demo`: tray icons, radios, networks, notifications, languages and recent files. |
| `ui/src/trayView.ts` | The chevron and the language button before the clock: the grid of tray icons, whose clicks go to their apps, and the list of input languages. |
| `ui/src/quick.ts` | What the quick settings tiles say, combined Wi-Fi and Bluetooth controls, how to join a network, and sending only the latest slider value. |
| `ui/src/quickView.ts` | The quick settings under the status marks: tiles, the volume and brightness sliders, and the Wi-Fi networks. |
| `ui/src/startMenu.ts` | The menu of a right click on Start: Windows' tools and the power buttons, with "Sure?" before restarting or shutting down. |
| `ui/src/dom.ts` | Small helpers for building dropdown rows. |
| `ui/src/status.ts` | Listens for network and sound changes from Rust, merges them by revision, and picks the glyphs and words. |
| `ui/src/statusView.ts` | The network and sound marks in the status button. |
| `ui/src/statusDemo.ts` | Development only: in `?demo`, `i` steps through network states, and the sound mark follows the volume keys of the level demo. |
| `ui/src/media.ts` | Listens for media changes from Rust and merges them by revision, since the first `media_state` reply can arrive after newer events. Sends transport commands. |
| `ui/src/nowPlaying.ts` | The media capsule: art, title and level meter, swapping to previous, play/pause and next on hover. |
| `ui/src/mediaPanel.ts` | The panel that opens while the pointer rests on the media capsule: art, title, artist and the seek bar. |
| `ui/src/seekBar.ts` | The seek bar in the media and lyrics panels: the time, a bar to drag and the song's length, and where the song is between the player's reports and right after a seek. |
| `ui/src/mediaDemo.ts` | Development only: a fake media session for `http://localhost:1420/?demo`. |
| `ui/src/battery.ts` | Listens for battery changes from Rust, merges them by revision, and picks the popup's label, colour and duration. |
| `ui/src/batteryView.ts` | The battery mark beside the clock and the battery popup: icon, status and charge. |
| `ui/src/batteryDemo.ts` | Development only: in `?demo`, `c` toggles the charger, `f` finishes charging, `l` and `k` drop to low and critical. |
| `ui/src/level.ts` | Listens for volume and brightness changes from Rust and picks the popup's icon, bar and text. |
| `ui/src/levelView.ts` | The volume and brightness popup: icon, a bar that springs to the level, and a rolling number. |
| `ui/src/levelDemo.ts` | Development only: in `?demo`, the arrow keys and `m` change the volume, `[` and `]` the brightness. |
| `ui/src/timer.ts` | Listens for timer changes from Rust, merges them by revision, counts on locally from when each arrived, and formats the clock and labels. Sends timer commands. |
| `ui/src/timerView.ts` | The timer capsule: ring and rolling time, tinted by the kind of timer, swapping to pause, next phase and stop on hover; and the alert popup. |
| `ui/src/timerDemo.ts` | Development only: a stand-in timer for `?demo` that runs a second per minute. |
| `ui/src/privacy.ts` | Listens for camera and microphone use from Rust, merges it by revision, and words the indicator and popup. |
| `ui/src/privacyView.ts` | The privacy dots beside the clock and the popup naming the app that started. |
| `ui/src/privacyDemo.ts` | Development only: in `?demo`, `m`, `v` and `n` start and stop a fake voice chat, video call and browser. |
| `ui/src/apps.ts` | Listens for running and pinned apps from Rust, merges them by revision, lays out the row (pins first), works out what a drop does, loads each app's icon once, and picks tooltips and window labels. Sends app commands. |
| `ui/src/appsView.ts` | The app row in the line: pinned and running icons that spring in and out, a highlight that glides to the app in front, drag to reorder, the dropdown of an app's windows and recent files with minimize, close, new window and pin, the window previews that open on hover, and the attention popup. |
| `ui/src/previews.ts` | When an app shows previews, how their thumbnails fade in, and reporting where each thumbnail goes to Rust at most once per frame. |
| `ui/src/island.ts` | Asks Rust to quit Islet. |
| `ui/src/theme.ts` | Asks Rust for the theme for the day, again whenever the date changes, puts its stylesheet over the island's own, and names the theme and the reactions that are on in `data-theme` and `data-reactions` on the root element. |
| `ui/src/particles.ts` | Defines how snow, confetti, petals, leaves and embers look and move. The particle field brings them in from either edge and tracks them until they leave. |
| `ui/src/particleView.ts` | Draws particles on a canvas behind the controls for a few seconds after activity, then ends its frame loop when the last particle leaves. |
| `ui/src/rest.ts` | Lets looping animations (the spinning cover, the bars, a theme's reactions) move while the pointer is on the island, while a panel or popup is open, and for six seconds after play, pause, a new song, a timer or the charger changes; otherwise puts `resting` on the host, and the loops pause. A loop draws every frame of the display, so this is most of the island's CPU while music plays. An app asking for attention keeps hopping. |
| `ui/src/accent.ts` | The accent colour from the settings or from Windows: makes it dark or light enough to read. |
| `ui/src/background.ts` | The background from the settings: the text and highlight colours that go with it, and how much shows through the line. |
| `ui/src/color.ts` | Contrast between colours, and making one darker or lighter until it reads. |
| `ui/src/look.ts` | Puts the look chosen in the settings over the theme's. |
| `ui/src/themeDemo.ts` | Development only: the built-in themes for the settings window, and in `?demo`, `y` goes through them. |
| `ui/settings.html` | The settings window's page. Open `http://localhost:1420/settings.html` to try it in a normal browser, where changes are not saved. |
| `ui/src/settings.ts` | The settings as Rust sends them, the changes the settings window makes, and a model that shows a change before it is saved. |
| `ui/src/autostart.ts` | The launch at login switch: shows a click before Windows has taken it, and sends the user to Windows' settings when Islet was turned off there. |
| `ui/src/settingsWindow.ts` | Wires up the settings window: its pages and the search over them, and controls that each make one change. |
| `ui/src/settingsSearch.ts` | Decides whether a setting matches what was typed in the search. |
| `ui/src/settings.css` | The settings window's look, over `style.css`: the island's ticket on its side, with the pages on its stub. |
| `ui/src/clockFormat.ts` | Writes the time and the day for the clock and the settings' sample of the line. |
| `ui/src/themePreview.ts` | The small pictures of themes: the island's stylesheet and the theme's own in a shadow root. |
| `ui/src/launcher.ts` | Ranks installed apps for a search (whole name, start of the name or of a word, initials, anywhere, letters in order, then the more used) and moves the selection. Asks Rust for the apps, the launcher's pins and use, and keyboard focus; outside Tauri the page keeps the pins and use. |
| `ui/src/launcherView.ts` | The Start button and the launcher it opens: the search box, the grid of pinned apps to drag into order, the most used apps over all the others, results with icons drawn as they scroll into view, arrow keys, Enter and Escape, and the "Power and tools" button. |
| `ui/src/shortcut.ts` | Listens for the launcher's shortcut and whether it works, merged by revision, and words the Start button's tooltip and the settings. |
| `ui/src/appsDemo.ts` | Development only: stand-in apps for `?demo`, two of them pinned, plus a list of installed apps for the launcher; `w` opens a window, `a` makes the chat app ask for attention. |
| `ui/src/main.ts` | Wires it together, keeps the notches and the hit area on the moving line, and routes alerts to the popup slot. |

`docs/design/islet-redesign.html` is the interactive prototype the line was
designed in. Open it through `npm run dev` at
`http://localhost:1420/@fs/<path to the repo>/docs/design/islet-redesign.html`
to try every state; its search field is a preview of the app launcher.

## The website

`site/` is the page at <https://flxnsee.github.io/islet/>. The island on it is
the real one from `ui/src`, with the page's scenes as its apps, so it changes
with the app. Under it scrolling plays a film on a canvas:

- `film.ts` draws sixty pieces and a disc that are every scene in turn, and
  `backdrop.ts` the wallpaper behind them. A frame depends only on the place in
  the film and the time.
- `playhead.ts` follows the scrolling within a scene. Once one scene starts to
  turn into the next, it plays to the end.
- `island.ts` gives the island what Rust gives it in the app, and `landing.ts`
  ties the page together.

The page is always light: the build takes the rules for dark mode out of the
island's styles. `npm run site` serves it at <http://localhost:1430>,
`npm run site:build` builds it into `site/dist`, and
`.github/workflows/pages.yml` publishes it whenever `main` changes something it
is made of. It passes the installer of the latest release to the build, so the
buttons download it right away, and runs again after each release.

## How now playing works

1. `islet-windows` asks Windows for its media session manager and follows
   the current session, the same one the system media flyout shows.
2. Session, metadata and playback events only post a message to a worker
   thread. The worker waits 60 ms for the rest of a burst, then reads the
   session once. Album art is only read again when the metadata changes.
   Art larger than it is ever shown is scaled down with the system's image
   decoder (`Windows.Graphics.Imaging`) to a PNG whose shorter side is
   `ARTWORK_SIDE` (128) pixels, so the UI never holds a full-size cover.
3. `islet-core` turns the snapshot into what the island shows (nothing when
   stopped or untitled) and reports only real changes. Artwork is checked
   by its file signature and size before it is accepted.
4. `islet-app` gives each change a revision and emits `media-changed`. The
   image is only included when it changed, as a `data:` URL.
5. Transport buttons call `media_command`, which runs on the same worker
   thread through the documented `TryTogglePlayPauseAsync` and skip calls.
6. The seek bar works out the position from the last report, once a second
   and only while its panel is open. Letting go of it sends one `seek`,
   which becomes `TryChangePlaybackPositionAsync`. The bar stays where it
   was put until the player reports again, for at most two seconds, then
   shows the reported position, so a seek the player turned down does not
   stick. Without a timeline there is no bar, and a player that takes no
   seeks gets one that cannot be dragged.

## How lyrics follow playback

Lyrics are off by default. When enabled, the worker checks its local
cache first. An exact request to LRCLIB includes title, artist, album and
duration. LRCLIB turns down lengths of over an hour there, so longer tracks
go straight to the search, which sends the title and artist and is also the
fallback for songs the exact request does not find. Turning the setting
off cancels the active request and prevents the fallback. So does another
song, which then waits a moment like any new one, so skipping through songs
only asks about the last. The cache key
normalizes the metadata, while the UI receives the exact title and artist
from the player, including any changes to their spelling.

The media timeline reports playback speed in thousandths. Both position
prediction and the timer for the next line use that speed. Only lines
within the track duration schedule a wake-up. The last line can scroll for
the remaining playback time.

## How the battery popup works

1. `islet-windows` subscribes to the `PowerManager` charge, battery status
   and power supply events. Each event only posts a message to a worker
   thread, which waits 150 ms for the rest of a burst (plugging in raises
   several) and then reads the battery once. A PC without a battery reports
   no reading.
2. `islet-core` reports only real changes and decides on an alert: plugged
   in, unplugged, fully charged, or low (20%) and critical (10%) on battery
   power. Low warnings show once per discharge and re-arm after charging or
   climbing 5 points, and the first reading never alerts.
3. `islet-app` gives each change a revision and emits `battery-changed`.
4. The battery mark beside the clock follows every change. On an alert the
   UI pops up the battery capsule for 3 seconds (5 for warnings).

## How the volume and brightness popup works

1. `islet-windows` registers an `IAudioEndpointVolumeCallback` on the
   default output device and an `IMMNotificationClient` for default device
   switches. Brightness comes from the `GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS`
   power setting, delivered to a callback by
   `RegisterPowerSettingNotification`; it only covers the built-in panel.
2. Every callback only posts a message to its worker thread. The worker
   drains whatever queued up, so a held volume key reports only the latest
   level, and ignores late events from a device used before a switch.
3. `islet-core`'s `LevelTracker` records the level at startup and after a
   device switch silently, and reports only whole-percent or mute changes.
4. `islet-app` emits each change as `level-changed`. There is no state
   command, since nothing shows until the next change.
5. The UI pops up the level capsule and restarts its 1.5 second timer on
   every change, updating it in place, so holding a key keeps it up.
6. The same volume watcher also reports the level at startup and after a
   device switch, without a popup, so the sound mark beside the clock is
   always current (see below).

## How the clock and status work

1. The clock in `ui/src/clock.ts` redraws once a minute, on the minute.
   After it, the status button holds the privacy dots, then the network,
   sound and battery marks, in the taskbar's order; each has its own
   tooltip.
2. `islet-windows`'s `network.rs` subscribes to
   `NetworkInformation.NetworkStatusChanged`. The worker waits 400 ms for
   the rest of a burst, then reads the profile that reaches the internet,
   or else any that reaches the local network: Wi-Fi, cellular, Ethernet
   or other, whether it has internet, the signal bars and the name. Windows
   raises no event for signal strength, so only while the connection is
   wireless the worker also reads it every 30 seconds.
3. The sound mark takes the master volume from the volume watcher
   (`VolumeEvent::Current` and `VolumeEvent::Changed`).
4. `islet-app`'s `status.rs` keeps the latest network and sound, gives
   each change a revision and emits `status-changed`; the UI also asks
   `status_state` once when it loads.
5. The clock's dropdown shows the date, a month calendar and the quick
   timers. The bell before it opens the notifications, and the status
   button opens quick settings. Nothing
   opens Windows' own flyouts; see "How the taskbar's panels work".

## How fullscreen awareness works

1. `islet-windows` registers the island window as an appbar with
   `ABM_NEW`, the documented way to get the shell's `ABN_FULLSCREENAPP`
   notification, which the taskbar also follows. That reserves no screen
   space unless the island docks (see "How docking works"). The
   notification arrives at the window procedure through a subclass, like
   the display changes.
2. Each report says whether a fullscreen app opened or closed, plus what
   is in front at that moment: the desktop or taskbar, a window on another
   monitor, or an app on the island's monitor. Islet checks the report
   against that window: it must cover its monitor and not be an ordinary
   maximized window. While the taskbar hides itself, a maximized window
   covers the whole monitor too, so size alone does not tell. Browsers
   after F11 and many borderless games stay maximized, but drop their
   title bar and resize border.
3. `islet-core`'s `FullscreenTracker` hides the island only for an app on
   its own monitor, since the shell sometimes reports the desktop as
   fullscreen, and reports only changes. If the shell says an app opened
   while another window is in front, such as a splash screen, `islet-app`
   looks again four times a second for three seconds, since the shell
   does not tell again.
4. `islet-app` hides the window with `SW_HIDE` and shows it again with
   `SW_SHOWNOACTIVATE`, so it never takes focus from a game. Tauri's own
   `show` would activate it. Tauri does not hear about these calls, and
   it applies its own idea of visibility whenever its window flags
   change, so an island that started hidden is shown through Tauri once
   before the launcher changes any of them (see the launcher below).
   WebView2 does not hear about them either, so `webview.rs` tells it:
   while the island is hidden, its web view is set not visible, which
   stops drawing, and its memory target is set to low. Before the island
   shows, both go back, and only then does the window show, so it never
   shows an empty frame.
5. At startup the shell has not reported anything yet, so `fullscreen_now`
   asks `SHQueryUserNotificationState` and checks whether the window in
   front covers its monitor. The shell never reports an app closing to an
   appbar registered after that app opened, so an island that starts hidden
   checks again once a second until the app leaves or the shell sends its
   first report. An ordinary maximized window coming to the front also
   shows the island again, since then no fullscreen app is there. The
   cover watcher (see "How the island gets out of the way") tells of it,
   so a wrong report cannot keep the island away.
6. Explorer keeps the list of appbars, so a restart of Explorer loses it.
   It broadcasts `TaskbarCreated` when it is back, and the window registers
   again and looks at what is in front, as at startup. Other programs send
   the same broadcast, Islet's own tray window among them; the shell then
   still knows the window, refuses it, and nothing else happens.

## How timers work

1. `islet-core`'s `Timer` holds at most one countdown, stopwatch or
   Pomodoro cycle. It takes the time as an argument instead of reading a
   clock, so tests run instantly, and tells the caller how long until its
   current period runs out.
2. `islet-app` keeps the timer behind a mutex. The `timer_command` command
   applies a start, pause, resume, skip or stop, emits `timer-changed`,
   and wakes the worker thread. The worker sleeps until the next deadline,
   or with no timeout while the timer is idle, paused or a stopwatch, then
   ends the countdown or starts the next Pomodoro phase with an alert.
   Windows does not count the time the PC sleeps towards such a wait, so
   it lasts five seconds at most before the worker looks again. A phase
   missed while the PC slept is followed by just one new phase.
3. Rust never sends a change per second. Each payload carries the time
   counted so far, and the UI counts on from when it arrived, redrawing
   only when the shown second changes.
4. A running or paused timer is a capsule in the line, next to media.
   Timers start from the presets in the clock's dropdown. An alert pops up
   the timer capsule for 8 seconds.

## How the privacy indicator works

1. For every app that uses the camera or microphone, Windows records the
   start and stop time of its last use under
   `Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore`,
   in a `webcam` or `microphone` key: packaged apps by package family,
   desktop apps under `NonPackaged` by executable path with `#` for `\`.
   `HKCU` holds the user's apps and `HKLM` system services. An app is
   using the sensor while its stop time is 0. The registry functions are
   documented; this layout is not formally documented, but it is what the
   Windows privacy settings page reads and has been stable since Windows
   10 version 1903.
2. `islet-windows` opens those keys on one worker thread and asks
   `RegNotifyChangeKeyValue` to signal an event on any change below them,
   then sleeps in `WaitForMultipleObjects`. After a change it waits 100 ms
   for the rest of the burst, arms the notification again, and reads every
   record once. Desktop apps are named from the `FileDescription` in their
   version info, programs under the Windows folder as "Windows", and the
   rest from their file or package name.
3. `islet-core`'s `PrivacyState` reports only real changes, with the apps
   that just started. The first reading never pops up.
4. `islet-app` gives each change a revision and emits `privacy-changed`.
5. The UI shows a dot per sensor in use beside the clock, and on a start
   pops up the privacy capsule for 3 seconds.

## How running apps work

1. `islet-windows`' `WindowLister` walks the top-level windows with
   `EnumWindows` and keeps the ones the taskbar would show: visible, not
   cloaked (so windows on other virtual desktops and suspended store apps
   drop out), not the desktop or a taskbar, and either marked
   `WS_EX_APPWINDOW` or unowned, focusable and not a tool window. Those
   rules live in `islet-core`'s `WindowTraits::is_listed`.
2. Each window's app is its AppUserModelID when it has one (read from the
   window's property store, or the packaged process), or else its
   executable path. A store app's `ApplicationFrameWindow` belongs to a
   shared host process, so its app comes from the hosted `CoreWindow`'s
   process. Names come from the shell's Apps folder or the executable's
   file description. Identities and names are cached, so a refresh after
   the first takes well under a millisecond.
3. `apps_watch.rs` runs a worker thread with a hidden window registered
   with `RegisterShellHookWindow`, for the taskbar's own notifications
   (window created, destroyed, activated, retitled, flashing), and
   out-of-context `SetWinEventHook` subscriptions for foreground, minimize
   and cloak changes. Every event only starts an 80 ms timer; when it
   fires, the windows are listed once.
4. `islet-core`'s `RunningApps` keeps apps in the order they appeared (the
   system lists windows in z-order, which changes on every switch),
   remembers which windows flashed until they are opened, and reports
   only real changes. `islet-app` gives each change a revision and emits
   `apps-changed`, with the app that just asked for attention.
5. Icons are not in the event, which is sent on every title change. The
   UI asks for icons with `app_icon`. The worker draws them at 64 px
   through `IShellItemImageFactory` and `islet-core` compresses the PNGs
   before sending them. The UI shares one cache between the taskbar and
   launcher, keeping an icon while either view needs it. Missing icons
   can be retried after 30 seconds. At most two requests are in flight
   because the shell draws one at a time on a single worker.
6. A click calls `apps_command`, a quick synchronous command, because
   Windows only lets Islet bring a window to the front right after the
   user's input. `RunningApps::resolve` turns a click into an action on a
   listed window, the way a taskbar button works: switch to the app,
   minimize it if it is in front, or move on to its next window. Switching
   uses `SetForegroundWindow`, falling back to `SwitchToThisWindow` when
   the input landed in the web view's own process. Minimize and close are
   posted as `WM_SYSCOMMAND`, like the window's title bar buttons.

## How window previews work

1. Resting on a running app for 400 ms opens a dropdown in hover mode with
   a card per window: icon, title, close button and an empty frame. Once
   it is open, moving onto another running app swaps the cards at once,
   and it closes when the pointer has been away from both the cards and
   the icon for a moment. An app with more than six windows gets no
   previews, since the cards would not fit; its menu lists any number.
2. The UI reports each frame's place in CSS pixels to `set_previews`,
   with an opacity, whenever the dropdown opens, changes or closes, and on
   the motion frames that follow; nothing is sent unless it changed.
3. `islet-app` only accepts windows it listed as running apps.
   `islet-core`'s `Thumbnails` keeps one thumbnail per previewed window, so
   a window keeps its thumbnail when its card moves, and releases the
   others. Each frame is turned into physical pixels, rounded inwards.
4. `islet-windows`' `thumbnail.rs` registers a thumbnail of the window
   into the island window with `DwmRegisterThumbnail`. The window manager
   draws the window, live, over the web view inside the frame: as large as
   fits without changing its shape or growing past its real size, without
   the invisible resize borders (`DWMWA_EXTENDED_FRAME_BOUNDS`). A
   minimized window shows how it last looked. Nothing is read from or
   loaded into the other process.
5. The thumbnail is drawn over the web view, outside its animations, so it
   waits for the cards to settle and then fades in through its opacity.
   When the dropdown starts to close, the UI sends an empty list and every
   thumbnail is released at once. The frame shows a faint icon for a
   window the window manager cannot draw.

## How pinned apps work

1. A pin (`islet-core`'s `Pin`) keeps the app's name, its AppUserModelID
   and its executable path, and gets the same `AppKey` as the app's
   windows: the AppUserModelID if it has one, or else the path. A running
   pinned app is therefore one icon.
2. Pinning only works on a running app, since that is where the
   AppUserModelID and path come from. The pin is refused if its key would
   not match the app's windows, so an app never shows twice.
3. The worker thread in `apps_watch.rs` owns the pins. At startup it reads
   `pins.json` from Islet's config folder (`%APPDATA%\app.islet.desktop`);
   a missing file means no pins, and a file that is not valid is moved to
   `pins.json.bak`. While another program holds the file, the row has no
   pins and none can be changed, so the file is never overwritten; it is
   read again when a window changes or a pin would. Every pin, unpin or
   move saves the whole file, written to a temporary file first and then
   renamed over the old one. At most 32 apps can be pinned.
4. Pins ride along in `apps-changed` next to the running apps. The UI
   lays out the row the way the taskbar does: pins first, in the order the
   user chose, then running apps that are not pinned, in the order they
   appeared. Dragging an icon moves a pin among the pins, or pins a
   running app dropped among them.
5. A click on a pinned app that is not running, a middle or Shift click,
   and the menu's new window button start the app with `ShellExecuteEx`:
   through `shell:AppsFolder\<AppUserModelID>` when Start lists the app
   (the only way to start a store app), or else its executable, in its
   own folder. Like switching windows, this runs right after the user's
   click, so the new window may come to the front.

## How ending an app works

1. **End task** in an app's menu ends the app at once, for an app that no
   longer responds. The app is not asked, so unsaved work is lost, and the
   button takes a second click (`addEndTask` in `appsView.ts`). **Close
   window** still only asks the window to close.
2. While listing windows, the lister notes the process behind each one and
   when it started. For a store app that is the app itself, not the host
   that shows its window. `apps::may_end` in `islet-core` leaves out File
   Explorer, which is also the desktop, the store apps' shared host and the
   window manager. An app with such a window, or one whose process is
   unknown, has no **End task**.
3. `end_app` ends every process that owns one of the app's windows, with
   `TerminateProcess`. Windows uses process numbers again, so a process
   that did not start at the time noted is left alone, and so is one that
   Windows marks as critical. Processes without a window are not looked
   for: a browser's close by themselves once its main one is gone.
4. Apps can share a process, such as a browser and its web apps. Ending
   one ends them all, so the second click names the others.
5. Windows refuses to end some apps, such as those that run as
   administrator. The island then says that the app could not be ended.

## How the launcher works

1. The Start button opens the launcher in the dropdown. The UI asks
   Rust for the installed apps with `launcher_apps` every time, and
   searches the list from last time while the new one is on its way.
2. The installed apps are the entries of the shell's Apps folder
   (`shell:AppsFolder`), the list Start shows under "All apps", read on
   the apps worker thread in `apps_watch.rs` with `IEnumShellItems`.
   `islet-core`'s `launcher::catalog` drops help files, web links and
   uninstallers, keeps each app once and sorts by name. The worker
   remembers each app's Apps folder id. The launcher asks the worker to
   start it with `launcher_launch` and waits for the shell to accept the
   request before counting a launch. Icons come from `app_icon`.
3. Searching happens in the UI on every keystroke, with no round trip:
   whole name first, then the start of the name, the start of any word,
   initials, anywhere in the name, and letters in order from the start of
   a word; ties go to shorter names. The launcher draws the visible rows,
   three on either side and the keyboard selection. A spacer keeps the
   scrollbar proportional to the whole list. Scrolling or changing the
   query drops unneeded rows and cancels queued icon requests for them.
4. The island window is not focusable, so it never takes the keyboard
   from the app you work in. While the launcher is open, `launcher_focus`
   makes the window focusable and brings it to the front, remembering
   the window that was in front. If the island started hidden behind a
   fullscreen app, Tauri still takes it for hidden, so it is first shown
   through Tauri once (`window::sync_shown`). Otherwise making it focusable
   would hide it, and bringing it to the front would do nothing. When the launcher closes it makes the
   window unfocusable again. If it closed without starting anything
   (Escape, or the Start button again) while Islet still has the
   keyboard, that window gets the keyboard back, or the next one if it
   was closed or hid in the meantime. A click on another window takes the
   keyboard from Islet, which closes the launcher.
5. The "Power and tools" button opens the same menu as a right click on
   Start, with Windows' tools and the power buttons.
6. Alt+Space opens and closes the launcher from any window. The island
   window claims the keys with `RegisterHotKey`, so Windows sends it
   `WM_HOTKEY` and lets Islet come to the front; no keyboard hook is
   involved. Only one app can have a shortcut, and the app in front does
   not get its keys, so `shortcut.rs` gives it back while a fullscreen app
   hides the island and when the setting is off. If another app has it, the
   settings window says so and tries again each time it gets the focus.
7. Before you type, the launcher shows its pinned apps in a grid, as
   Start does, then up to five of the apps started from it most under
   "Most used", then every app under "All apps". A search puts the more
   used first among equally good matches. Each launch loses half its
   weight every 30 days. When `launcher_remember` adds a launch, it applies
   that decay to the previous score first. Older files use the saved
   count as their initial score.
   Hidden app IDs, pins and counts live in `launcher.json` in the config folder,
   separate from the pins in the line. A pin on each row pins or unpins
   the app, and pinned apps are dragged into a new order. Missing apps
   keep their slots until explicitly unpinned. The UI sends edits in
   order and preserves the selected app when history arrives late.
   The launcher filters hidden IDs before ranking results and drawing pins.
   Hiding keeps the pin slot and launch history intact. Running windows
   and pins on the line are independent of this filter.

## How the island gets out of the way

Islet never moves or resizes other windows. When the window in front
reaches under the island, such as a maximized browser whose tabs sit at the
top edge, the island tucks itself away instead, the way an auto-hiding
taskbar does.

1. `islet-app` works out the island's zone with `islet-core`'s
   `cover::island_zone`. The zone spans the window's width and reaches
   54 logical pixels inward from the chosen edge, even with a panel open.
   It follows changes to the screen edge, monitor, scale and work area.
2. `islet-windows`' `CoverWatcher` runs on a thread of its own. It
   subscribes to foreground changes and minimizing for every app, and to
   moves and resizes for the process in front only, with `SetWinEventHook`
   in out-of-context mode. The move subscription follows the app in front,
   so other apps' cursor and caret movements never wake Islet.
3. On each event it reads the front window's visible frame
   (`DWMWA_EXTENDED_FRAME_BOUNDS`) and asks `cover::is_covered`: only an
   app on the island's monitor whose frame reaches into the zone counts.
   The desktop, the taskbar, windows on other monitors and Islet's own
   launcher never do. Only changes are reported. Windows can announce a
   newly opened window a moment before it is in front, so if the two
   differ, the watcher looks once more 50 ms later.
4. `islet-app` sends each change as `island-covered`. The UI's `Tuck`
   slides the line out until only 3 pixels show at the chosen edge,
   unless the pointer is on the island or a dropdown or popup is open.
5. Resting the pointer on the sliver for a moment brings the line back,
   and it slides away again shortly after the pointer leaves. A quick trip
   to a browser tab under the sliver does not bring it out.
6. While covered, the line's hit area starts at the chosen edge and follows
   the line frame by frame as it slides, so only a strip about 6 pixels
   tall takes clicks while it is tucked away. CSS draws the gap between
   the window edge and the line. A floating bottom island follows the
   bottom of the work area to leave a visible Windows taskbar accessible.

## How docking works

With `island.dock` on, Windows keeps a strip free along `island.edge`.
The default is `top`. Choosing `bottom` keeps the same horizontal
alignment (`island.place`) and reserves space from the bottom up.
If Explorer is unavailable at startup, Islet listens for
`TaskbarCreated` and retries registration. Until the shell accepts
the strip, the island follows the usual auto-hide setting.

1. Once the island window is an appbar (see "How fullscreen awareness
   works"), `islet-app`'s `dock.rs` asks the shell where a strip 64 logical
   pixels tall and as wide as the monitor can go, with `ABM_QUERYPOS`. The
   shell moves it inward past other appbars and ignores any strip the
   island already holds. Islet restores the thickness from the returned
   top or bottom boundary and reserves it with `ABM_SETPOS`. Both calls
   use the selected edge, as does releasing the reservation.
   While Islet registers, positions or removes its appbar, it briefly
   puts its invisible tray window behind Explorer's taskbar. Otherwise
   `SHAppBarMessage` finds Islet's own tray first, and Explorer can
   ignore a position change forwarded by the process that requested it.
   The tray window returns to the front after the last call. During a
   call, apps send their icon updates directly to the native tray, so
   Islet can miss an update until the app sends another one.
2. Placing the island docks it first, so the strip follows display and
   scale changes and the setting. The shell's `ABN_POSCHANGED`, sent when
   another appbar moves or starts or stops hiding, and Explorer restarts,
   which forget the strip, place the island again. These arrive inside the
   window procedure, often while the shell is still answering the
   island's own request, so they queue the work on a thread of their own
   instead of running it there, and the dock's lock is never held while
   talking to the shell.
3. A strip with no height reserves nothing: that is how the strip is given
   back when the setting goes off, when Islet exits, and in the panic
   hook. The window stays an appbar for the fullscreen notifications.
4. While it holds a strip, Islet records the window in `dock.json`.
   Windows gives the strip back by itself once the window is gone, but in
   case it does not, a launch that finds the record of a window that no
   longer exists removes its appbar with `ABM_REMOVE`. `--clean-up` does
   the same.
5. Nothing reaches under a docked island but a window dragged there, so
   the UI does not tuck it away, and the settings dim Slide away. A
   fullscreen app covers the whole monitor, strip and all. The island
   hides in front of it as before, and the strip stays, as the taskbar's
   does, so the windows behind keep their size as games open and close.

## How the taskbar takeover works

1. At startup `islet-app` reads `settings.json` from Islet's config
   folder (`%APPDATA%\app.islet.desktop`), writing the defaults if there
   is none. `taskbar.takeOver` is on by default. A file that cannot be
   read is left alone and the defaults are used. Changing the setting
   while Islet runs takes over the taskbar or puts it back right away.
2. On a thread of its own, it reads the taskbar's auto-hide setting with
   `ABM_GETSTATE` and lets `islet-core` decide. To take over, it first
   saves the user's own setting to `taskbar.json`, then turns on auto-hide
   with `ABM_SETSTATE`, the documented AppBar message behind the
   "Automatically hide the taskbar" switch. If the state cannot be saved,
   the taskbar is left as it is. The taskbar is auto-hidden, not removed,
   so it still slides in from its edge, unless it is hidden completely
   (see 8).
3. When Islet quits, through the Quit button in the clock's dropdown, it
   puts the saved setting back and removes `taskbar.json`. The same
   happens in a panic hook, since release builds abort on panic, and on
   `WM_ENDSESSION`, after which Windows closes the process without any
   other notice. The taskbar is put back before the tray window goes
   (see the next section). `SHAppBarMessage` sends to the first window of
   class `Shell_TrayWnd`, which is the tray window while it runs, and a
   window that is closing answers `0`, which reads as a visible taskbar.
4. A crash, a forced kill or a power cut leaves `taskbar.json` behind. The
   next launch then takes the saved setting as the user's own, not the
   auto-hide it finds. With the takeover turned off, that launch only puts
   the setting back and removes the file.
5. Islet only puts the setting back while the taskbar is still
   auto-hidden. If the user changed it while Islet ran, their choice
   stays. A taskbar that was already auto-hidden is not changed at all.
6. The island window hears `TaskbarCreated` when Explorer restarts, to
   take over a taskbar that was not running at startup, and to make sure
   a restarted one is still auto-hidden.
7. Islets with config folders of their own, such as an installed build
   and a development build, share the takeover through
   `islet-windows`' `taskbar_share`. The first one to take over records
   the user's own state in a named section of memory
   (`Local\app.islet.taskbar.original`), and every Islet that takes over
   keeps a handle to it. A later one takes the recorded state as the
   user's own instead of the auto-hide it finds. When a takeover ends
   while another Islet still holds the section, the taskbar is left to
   that one. Windows removes the section with the last handle, crash or
   not. The named mutex `Local\app.islet.taskbar.lock` lets one Islet at
   a time decide and carry out the decision.
8. With `taskbar.hideCompletely` on as well, which is off by default,
   `islet-windows`' `TaskbarHider` also hides the taskbar's windows with
   `ShowWindow`: Explorer's `Shell_TrayWnd`, and the
   `Shell_SecondaryTrayWnd` of every other monitor. Auto-hide stays on, so
   windows still maximize to the whole screen. Explorer shows a window
   again now and then, such as the second monitor's when the main one
   hides, so a worker thread listens for `EVENT_OBJECT_SHOW` from
   Explorer's process, out of context, and hides it again. After
   `TaskbarCreated` it follows the new Explorer.
   Windows does not undo this when Islet ends, so `taskbar.json` says
   `hidden` before anything is hidden. Whatever ends the takeover shows
   the windows first and then puts the auto-hide setting back. Showing
   waits in the same queue as hiding, so a hide that a busy Explorer has
   yet to carry out cannot come last. After a
   crash, the next launch or `--clean-up` shows them, and so does
   restarting Explorer, whose new windows are visible. A `taskbar.json`
   that cannot be read counts as hidden, since showing a visible taskbar
   changes nothing. If another Islet hides the taskbar too, it hears the
   windows show and hides them again.

## How the tray's icons work

Apps put icons in the tray with `Shell_NotifyIcon`, which sends them to
the first top-level window of class `Shell_TrayWnd` as `WM_COPYDATA`.
Islet receives them the same way, without hooking anything.

1. While `show.hiddenIcons` is on, `islet-windows`' `TrayHost` makes an
   invisible window of that class on a thread of its own. It is topmost
   and raised again every second, so apps find it before Explorer's
   taskbar. It takes the taskbar's place and size and its `TaskbandHWND`
   property, so apps that look for the taskbar still find what they
   expect. Apps that ask where their icon is get the place of the last
   click on it in the island.
2. Every message is passed on to Explorer's own taskbar, found through the
   process of `GetShellWindow`, so the native tray stays complete. When
   the host starts it broadcasts `TaskbarCreated`, as Explorer does after
   a restart, so running apps announce their icons again.
3. `islet-core`'s `TrayIcons` keeps the icons that are added, changed and
   removed, with their tooltips and pictures, turned into PNG data URLs.
   Islet's own icon and the volume, network, battery and notification
   icons that Windows puts there are left out, since the island shows those
   itself.
4. A click on an icon posts the messages the app asked for, in the version
   of the tray protocol it chose, to the app's window, with the pointer
   position the app uses to place its menu. `AllowSetForegroundWindow`
   lets the app bring its menu or window to the front.
5. The window dies with Islet, crash or not, and apps then talk to
   Explorer directly again. Dropping the `TrayHost` waits, up to three
   seconds, until the window is gone, so whatever looks for the taskbar
   next finds Explorer's. The layout of the copied data is not
   documented, but it has stayed the same since Windows XP, and Explorer
   receives every message as before.

## How the taskbar's panels work

Every panel opens in the island's dropdown and changes Windows through
documented APIs, so nothing opens the native taskbar or its flyouts.

1. Quick settings read the Wi-Fi and Bluetooth radios with
   `Windows.Devices.Radios` and the built-in screen's brightness through
   its driver's documented control codes (`IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS`
   and `IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS`), and change them the same way. The combined
   switch controls Wi-Fi and Bluetooth when both are available. It remembers
   which kinds were on and reports a kind as on when any adapter of that kind
   is on. Cellular radios and the Windows flight mode setting are independent. The volume goes
   through the volume watcher's Core Audio endpoint. A slider sends only
   its latest value, one at a time.
2. The Wi-Fi list comes from the Native Wifi API (`WlanGetAvailableNetworkList`),
   which also starts a scan, so the list is read again a few seconds later.
   A saved or open network is joined with `WlanConnect`. A new locked
   network needs a password, which is left to Windows' Wi-Fi settings, so
   Islet never handles one. Listing networks can need the location
   permission; the list says so when Windows refuses.
3. Notifications are read with `UserNotificationListener` while the
   clock's dropdown is open, every few seconds. Windows asks the user for
   access the first time. A click starts the app a notification came from.
4. The input languages are the keyboard layouts from `GetKeyboardLayoutList`.
   Picking one posts `WM_INPUTLANGCHANGEREQUEST` to the window in front,
   which is how the language switcher does it.
5. The Start menu's tools open with the shell (`explorer.exe`,
   `taskmgr.exe`, `ms-settings:` pages), or with the Windows key
   shortcuts that have no other call: Windows+D for Show desktop and
   Windows+Tab for Task view, sent with `SendInput`. Lock uses
   `LockWorkStation`, Sleep `SetSuspendState`, Restart and Shut down
   `ExitWindowsEx` after taking the shutdown privilege.
6. An app's recent files are its jump list's recent documents, read with
   `IApplicationDocumentLists` for the app's id. Islet only opens a file
   it listed itself.

## How notification peeks work

1. Windows only tells packaged apps when a notification comes:
   `UserNotificationListener::NotificationChanged` fails with "Element not
   found" for Islet. Reading the whole list costs about 20 ms of CPU, so
   reading it every few seconds would keep Islet busy all the time.
2. Islet follows Windows' own banner instead (`banner.rs` in
   `islet-windows`). `ShellExperienceHost.exe` shows it in a
   `Windows.UI.Core.CoreWindow`, which is named when the first banner makes
   it, and is then cloaked between banners and uncloaked for each one. A
   worker thread finds that process by name in a process snapshot, and
   subscribes out of context to name changes and uncloaking in it only.
   It looks for the process again every five minutes, in case Windows
   started a new one. Nothing else wakes it.
3. On such an event, `notifications.rs` waits 150 ms, reads the list once,
   and sends the newest notification at most 15 seconds old that had no
   peek yet as `notification-peek` (`to_peek` in `islet-core`). A banner
   can raise more than one event, and the last 32 peeks are remembered so
   none shows twice.
4. Nothing is read without the user's permission to read notifications,
   or while `show.notifications` is off. Since the peek follows the banner,
   Do not disturb and the banners an app has turned off in Windows'
   settings keep it quiet too.
5. The UI shows it as a sky capsule in the popup slot for six seconds:
   the app's icon or a bell, the title, and the first line of the text. A
   click opens the app through `open_notification`. The prototype is
   `docs/design/peek.html`.

## How the tray icon works

1. Islet has an icon in the system tray only while the taskbar takeover is
   turned off, since that is when the native tray stays in view. It comes
   and goes as the setting changes. Windows first puts it behind the
   tray's chevron, until the user drags it out.
2. A click opens the settings. The menu, on a right click, can also turn
   on the takeover or quit Islet.
3. The icon is made the first time it shows and only hidden after that. It
   comes back by itself when Explorer restarts.
4. It has a picture of its own, `icons/tray.svg`: the app icon's dark
   square is hard to see on a dark taskbar. After changing it, run
   `npx tauri icon` on it with `--png 32` to make `icons/tray.png`.

## How the settings work

1. The gear in the clock's dropdown calls `open_settings`, which makes
   the settings window, or brings it to the front. Closing destroys it, so
   it costs nothing the rest of the time. It has its own page,
   `settings.html`, and its own permissions in
   `capabilities/settings.json`. The window has no frame and is
   transparent, so its outline is the sheet drawn in it. It stays hidden
   until the page has loaded and calls `show_settings`, and is as large
   as the screen has room for.
   Islet leaves its own windows out of the line, so a settings window
   behind others comes back with the gear or Alt+Tab.
2. Each control sends one change to `change_settings`, and shows it before
   the answer arrives. If saving fails, the control goes back.
3. `islet-core` makes the change to what is in `settings.json` now, so
   edits made there by hand are kept, and replaces the file in one step. A
   file that is not valid is first copied to `settings.json.bak`.
4. `islet-app` puts the change into effect: it takes over the taskbar or
   gives it back, hides or shows the tray icon, moves or docks the island,
   or shows it over a fullscreen app. Light or dark is the theme of both
   windows, which WebView2 passes on as `prefers-color-scheme`, so themes
   need nothing extra. New focus lengths wait for the next Pomodoro cycle.
5. Both windows then get the `settings-changed` event. The island follows
   the rest in the UI: the theme, its particles, the accent colour (see
   "How the accent colour works") and the background (see "How the
   background works"), what the line shows,
   the clock, how long popups stay, and whether it slides away from
   windows.
6. Each row lists other words for itself in `data-words`, for the search.
   A new setting needs a row with such words, and nothing else to be found.

## How launch at login works

1. "Start with Windows" in the settings calls `set_autostart`, which adds
   or removes an `Islet` value under
   `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, the documented
   list of programs Windows starts at sign-in. It needs no extra rights.
2. The registry is the only record, so it is not in `settings.json`,
   where it could disagree. The settings window reads it again whenever it
   gets the focus.
3. Settings and Task Manager keep what the user turned off on their list
   of startup apps under `Explorer\StartupApproved\Run`. That key is not
   formally documented, so Islet only reads it. When Islet is turned off
   there the switch stays off, and a click opens that list.
4. At launch, if the program in the entry no longer exists, Islet has
   moved, and the entry is pointed at the copy that is running.
5. A development build needs its development server, so it never registers
   itself, and the switch is hidden.

## How the installer works

1. `npm run tauri build` makes an `.msi` with the WiX toolset, which Tauri
   downloads the first time. It is set up under `bundle` in
   `tauri.conf.json`, on top of Tauri's own template.
2. It installs for everyone on the PC, in `Program Files`. The built-in
   themes go in a `themes` folder next to `islet.exe`.
3. `upgradeCode` is how Windows knows that a newer installer replaces an
   older Islet. It must never change.
4. Windows asks a running Islet to close before its files are replaced or
   removed, with the same message as at the end of a session, so Islet
   puts the taskbar back first.
5. The template does not know what Islet changed in Windows, so
   `wix/clean-up.wxs` adds a step to uninstalling: running
   `islet.exe --clean-up` as the user, just before the files go. It puts
   back a taskbar that a crash left hidden, and removes the startup
   entry if it starts this copy (`clean_up.rs`). An upgrade skips this,
   and Islet is uninstalled even if it fails.
6. The settings and themes in `%APPDATA%\app.islet.desktop` stay.
7. `wix/ui.wxs` gives it Islet's hand-drawn look: its own pages for
   choosing the folder, waiting and finishing, in place of the template's
   grey ones. The other pages get the template's layout with Islet's
   pictures, and `wix/en-US.wxl` has the words.
8. The pictures are drawn in `wix/art/*.svg`. Windows Installer only takes
   bitmaps, so run `wix/art/render.ps1` after changing one, which turns
   them into `.bmp` files with Microsoft Edge.

## How updates work

1. Pushing a tag such as `v0.3.0` runs `.github/workflows/release.yml`.
   It checks that the tag matches the version in `tauri.conf.json`, builds
   the installer with `tauri.release.conf.json` on top, which turns on
   `createUpdaterArtifacts`, and drafts a release with the `.msi`, its
   `.msi.sig` and `latest.json`. Publishing the draft is what releases it.
2. The signature is made with the updater's private key, kept in the
   `TAURI_SIGNING_PRIVATE_KEY` secret (and `..._PASSWORD`, empty for the
   current key). Its public half is `plugins.updater.pubkey` in
   `tauri.conf.json`. Islet refuses an installer that the key did not sign,
   so the key must never be lost or replaced: installed copies would stop
   accepting updates. A plain `npm run tauri build` signs nothing and needs
   no key.
3. `update.rs` reads `latest.json` from the newest published release ten
   seconds after launch and every five minutes, while `updates.check` in
   `settings.json` is on (the default). Development builds skip automatic
   checks. The manifest request times out after 15 seconds. A failed
   background check leaves the state alone and retries on the next cycle.
   A manual check reports errors. The updater discards background results
   if a manual check or download changed the revision in the meantime.
4. The island shows a new release for 12 seconds, once per version per
   session. If the island is hidden or another popup is active, the notice
   waits and checks the latest state before appearing. A click or one
   second on screen marks the release as seen. If another popup replaces
   it sooner, the notice waits for the next free slot. The clock and
   settings keep offering the update after the notice closes. Clicking
   **Download** in a portable copy opens the release page. In an installed
   copy, clicking **Update now** claims the download under the same lock
   that guards the update state, so the two windows cannot start it twice.
   Islet verifies the signature, returns the taskbar and docked strip,
   and suspends its tray icons. The updater exits the process only after
   Windows starts `msiexec /passive`. If launch fails, the windows stay
   open, Islet reapplies the desktop settings and offers a retry. Windows
   asks for an administrator, the installer shows its progress, and its
   `AUTOLAUNCHAPP` step starts the new Islet.
5. If the user turns down the administrator prompt, nothing is installed
   and Islet does not come back by itself; the taskbar is already back, and
   Islet starts again from the Start menu.
6. The state, from `UpdateState` in `islet-core`, reaches both windows as
   `update-changed`, and each asks `update_state` once when it loads.
7. `whats_new.rs` keeps the version that ran last in `last-version` next
   to the settings. At startup, before the settings are read, a newer
   version than that one is announced once: the island asks `whats_new`
   when it loads, and shows a mint "Updated to" capsule for ten seconds,
   whose click opens the release notes. A first install, with no settings
   yet, and a downgrade announce nothing. Versions before 0.3.0 kept no
   such file, so settings without it count as an upgrade.

## How the portable copy works

1. The release also carries `Islet_<version>_x64_portable.zip`, packed by
   `scripts/package-portable.ps1` from the same build as the installer:
   `Islet\islet.exe`, the built-in `themes` beside it, where the
   installer puts them too, and an empty `data` folder with a note.
2. A `data` folder next to `islet.exe` is what makes a copy portable
   (`islet_core::portable`). `folders.rs` looks once at startup, and
   everything Islet saves asks it where to go: settings, pins, themes, the
   saved taskbar state and the last version go in `data\config`, the
   lyrics cache in `data\cache`. Without the folder they go where Tauri
   puts them, `%APPDATA%\app.islet.desktop` and
   `%LOCALAPPDATA%\app.islet.desktop`.
3. The web view keeps its profile in `data\webview`. Tauri would put it
   in `%LOCALAPPDATA%`, and can only be told otherwise by the code that
   makes a window, so the island window has `"create": false` in
   `tauri.conf.json` and `window.rs` makes it from that config. The
   settings window uses the same folder, so both share one browser.
4. The startup entry names the copy that turned it on. If the folder
   moves, the next start repairs the entry, as for an installed copy.
5. There is no uninstaller: `islet.exe --clean-up` puts back a taskbar
   that a crash left hidden and removes the startup entry, using the
   portable folders like the rest of Islet.
6. The updater installs the `.msi`, which would put a second copy in
   `Program Files`. A portable copy still looks for updates, but
   `install_update` opens the release page, and `update_state` says it is
   portable so the UI offers a download instead of an update.

## How themes work

1. A theme pack is a folder named after the theme's id. The built-in ones
   are in the repo's `themes` folder, which is bundled as a resource next
   to the app. The user's own go in `themes` in Islet's config folder
   (`%APPDATA%\app.islet.desktop`), which Islet makes at startup, and win
   over a built-in theme with the same id. The format is documented in
   [themes.md](themes.md).
2. When the UI loads, it calls `theme_state` with the local date as
   `MM-DD`, and calls it again whenever the date changes: just after
   midnight, and when the island is shown again after sleep. The UI
   already follows the local clock, so Rust needs no time zone code. The
   command runs off the main thread, since a theme can hold a few
   megabytes.
3. `islet-themes`' scheduler picks the theme. `theme.id` in
   `settings.json` is a manual override, worn whatever the date. Without
   it, and while `theme.auto` is on (the default), it reads only the
   manifest of every pack and wears the one whose `schedule` holds the
   date. When several do, the shortest season wins, so a theme for
   Christmas week can sit inside one for the whole winter; equal seasons
   go by id. If that one cannot be loaded, the next one in season is
   worn. Themes without a schedule are only worn when chosen. With
   `auto` off, the island keeps its own look. The UI only puts a theme on
   again when the answer names a different one.
4. `islet-themes` reads `theme.json` and checks every field as it reads
   it. Every path in a pack is relative, with plain names, so it cannot
   leave the pack, and a file reached through a link must still be inside
   the pack's folder. Each file the stylesheet points to with `url(…)`,
   and each listed asset, is read once and put in as a `data:` URL, so the
   island never reads from the folder itself. Size limits keep a theme
   small.
5. A theme that cannot be loaded is logged with the reason, and the UI
   gets `null`.
6. The UI puts the stylesheet on the page as a constructed stylesheet,
   which comes after the island's own in the cascade, so a theme mostly
   sets the custom properties at the top of `style.css`. The CSP allows
   `data:` images and fonts and nothing from the internet.
7. While media plays, a timer counts or the battery charges, the UI lists
   the reaction the theme names for it in `data-reactions` on the root
   element, for the theme's stylesheet to match.

## How the accent colour works

1. `look.accent` in `settings.json` is `"theme"` (the default),
   `"windows"` or a colour written `#rrggbb`. With `"theme"` nothing is
   added, so the island looks as the theme made it.
2. Any other choice goes over every theme: it was picked by hand, while a
   theme may come and go with the seasons. `look.ts` puts `--accent`,
   `--on-accent` (words on that colour) and `--glide` in a stylesheet of
   its own, marked important so a theme cannot take them back.
3. The colour is used as picked where it has a contrast of 4.5 to 1.
   Otherwise the light mode gets a darker shade and the dark mode one with
   more white, measured against surfaces a little harder to read on than
   any built-in theme's line. A test checks them all.
4. For `"windows"`, `islet-windows` reads the colour from `UISettings` and
   follows its `ColorValuesChanged` event, so nothing is polled.
   `islet-app` drops the repeats and sends the `accent-changed` event;
   windows ask for the first one with `accent_state`. If Windows gives no
   colour, the theme's stays.

## How the background works

1. `look.background` in `settings.json` is `"theme"` (the default) or a
   colour written `#rrggbb`. A colour is worn exactly as picked, over
   every theme.
2. It decides between light and dark instead of `look.mode`, so a theme's
   pictures and capsules for that mode go with it. `look.rs` gives both
   windows the theme for it, dark if white reads better on the colour than
   black. `background.ts` uses the same number, and tests on both sides
   check the same colours.
3. `background.ts` works out the text, the fainter text and what lights up
   from the colour, so that text has a contrast of at least 4.5 to 1. A
   chosen accent colour is fitted to it too, and so is the theme's.
4. `look.seeThrough` is `"none"` (the default), `"some"` or `"more"`, and
   leaves 85% or 70% of the line's colour. A window as light or as dark as
   the text can be behind it, so with a colour in the middle, where the
   text would get lost, more of the colour stays. Only the line and the
   lyrics beside it are see-through. Menus are not.

## How the island's size works

1. `look.size` in `settings.json` is `"small"`, `"normal"` (the default)
   or `"large"`. `window.rs` zooms the island's web view to 85%, 100% or
   120%, so the stylesheet and the scripts keep counting in the same CSS
   pixels. The settings window is a web view of its own and is not zoomed.
2. A CSS pixel is then the monitor's scale times that zoom in physical
   pixels (`page_scale`). The window's frame, the docked strip, the zone
   windows can cover, the click-through region and the window previews all
   use it, so they grow and shrink together.
3. The window gets no wider than the monitor. `hitArea.ts` divides the
   screen's height by the zoom, so a panel of a large island still ends on
   a short screen.

## How click-through works

The window keeps its full width so the line can grow without moving its
anchors. At rest it is 112 logical pixels tall, enough for the line and
its tooltips. A panel extending past that grows the window to the full
640 pixels in `tauri.conf.json`. The desktop UI measures panels against
that full height, capped at the available screen height, before the window
grows. The browser demo uses its
viewport height. Only what is drawn should catch the mouse:

1. On startup, `window::show_island` uses the saved position on the
   primary monitor and clears the region, so the whole window lets clicks
   through while the UI loads.
2. Whenever the line, a dropdown or the tooltip appears, moves or changes
   size, `trackHitArea` calls the `set_hit_area` command with their
   bounds in CSS pixels, with room for shadows. The UI measures vertical
   distances inward from the selected edge so a panel can report its
   full size before the native window grows. At the bottom, short alerts
   sit above the line, moving inline while a panel uses that space.
3. `islet-core` converts each to a rounded rectangle in physical pixels
   using the window's DPI scale. For the bottom edge, the app mirrors
   the clipped rectangles within the new height. A single `SetWindowPos`
   call moves and resizes the window while keeping its outer edge fixed.
4. `islet-windows` joins them into one region with `CombineRgn` and applies
   it with `SetWindowRgn`. Windows only delivers
   mouse input inside the region, so clicks elsewhere reach the apps below.
   There is no polling and no input hook, so this costs nothing while idle.
   A window with a region gets the old-style frame, which Windows paints
   on activation into the window itself, where it shows through the page's
   transparent pixels. `frame.rs` subclasses the window and passes those
   non-client messages on in their no-paint form.
5. When monitors, resolutions or DPI scales change, `display.rs` reports it,
   the window returns to its saved position, and the region is rebuilt for
   the new scale.

## Adding a live activity

Most roadmap items (battery, volume, media, timers, running apps) follow the
same shape:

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
