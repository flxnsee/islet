# Changelog

All notable changes to this project are documented in this file. The format
follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the
project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.7.1] - 2027-01-01

![Islet patch update](docs/releases/patch.webp)

### Changed

- Islet is now under the
  [PolyForm Shield license](https://github.com/flxnsee/islet/blob/main/LICENSE)
  instead of MIT. It stays free to use, and its code stays public, but it
  may not be sold or released as a competing product. Versions up to 0.7.0
  stay under MIT.

### Fixed

- Lyrics no longer come from another song when the artist is called "X" or
  "!!!", or when the title is all in brackets or has no letters, such as
  "(Intro)" or "???".
- Settings can be changed again when `settings.json` was saved in another
  encoding than UTF-8, such as UTF-16. The file is kept as
  `settings.json.bak`, like any other that is not valid.
- The launcher remembers pinned, hidden and often used apps again after
  its file was damaged, instead of forgetting them at every start.
- The switch for starting at login no longer jumps back right after a
  click in the settings window.
- A double click on **Restart** or **Shut down** no longer skips the
  "Sure?" and turns the PC off at once.
- The brightness slider in quick settings no longer jumps back when it is
  moved right after opening them.

### Security

- When Islet runs as administrator, a click on a tray icon can no longer
  be used to press buttons in other windows that run as administrator.
- Islet and Islet Setup no longer start programs or load DLLs that were
  put in the same folder under the name of one of Windows' own. That
  mattered when they were run from a folder such as Downloads.
- A theme whose stylesheet uses a large image many times, and song lyrics
  made to be enormous, no longer fill up the memory. Such a theme is not
  loaded, and such lyrics are not shown.

## [0.7.0] - 2026-12-27

![Islet minor update](docs/releases/minor.webp)

### Added

- **End task** in an app's menu ends an app that no longer responds. It
  takes a second click, since unsaved work is lost, and is left out for
  File Explorer (#180).
- Pick the **Accent colour** under **Look** in Settings: the theme's, the
  one Windows uses, or one of your own. Yours goes over every theme, a
  little darker or lighter where it would be hard to read (#181).
- **Plain**, a theme in neutral greys with thin lines instead of notches,
  and no decoration or particles. Pick it under **Look** in Settings; it
  goes well with an accent colour of your own (#181).
- Pick the **Background** under **Look** in Settings, from a few colours or
  any other. It goes over every theme, text on it is made to fit, and it
  decides between light and dark. **See-through** lets what is behind the
  line show, as far as its text stays readable (#181).
- Make the island **Small** or **Large** under **Look** in Settings, with
  its icons, text and menus (#181).
- Choose **Corners** under **Look** in Settings: round, soft or square, for
  the line, its menus and what lights up in them (#181).
- **Reset the look** at the end of **Look** in Settings puts the colours,
  size, corners and theme back to how they came, and leaves every other
  setting alone (#181).

### Fixed

- A maximized window is no longer taken for a fullscreen app while the
  Windows taskbar hides itself, which could keep the island away until
  that app closed (#179).
- The island no longer misses that a window came to the front, which
  happened now and then as an app opened and left the island out or
  tucked away at the wrong time.
- With Windows' animations turned off, the island no longer leaves an
  invisible strip over the window below after it slides away, or stays
  cut off when it comes back, until another window comes to the front
  (#178).

## [0.6.1] - 2026-12-21

![Islet patch update](docs/releases/patch.webp)

### Fixed

- Lyrics for a new song no longer wait for a slow answer about the song
  before it.
- Tracks longer than an hour are searched for on LRCLIB instead of
  showing that it could not be reached.
- New lengths for focus rounds and breaks apply from the next Pomodoro
  cycle, without stopping and starting the timer.
- Lyrics are found for songs whose hyphenated title starts with the
  artist's name, such as "X-Ray" by X.
- The taskbar always comes back when **Hide the taskbar completely** is
  turned off, even if Windows was still busy hiding it.

## [0.6.0] - 2026-12-20

![Islet minor update](docs/releases/minor.webp)

### Added

- Settings have pages and a search that also knows other words for a
  setting, such as "boot" for **Start with Windows**. The window opens
  where you left it.
- Keep Islet light or dark whatever Windows uses, and turn off the snow,
  petals and embers that come with a theme.
- Write the clock in 12 or 24 hours, and show the day beside the time.
- Choose how long popups stay in the line.
- Set the length of the focus rounds and breaks. A cycle that is already
  running keeps its lengths.
- **Reset** puts every setting back to how Islet came. Pinned apps, your
  own themes and starting with Windows stay as they are.
- Click the bottom of the screen in Settings to place the island there.
  Panels then open upward, and it slides down when a window needs the
  space, or docks along the bottom.
- Right-click a launcher app and choose **Hide apps** to hide several at
  once. Use **Hidden apps** to restore them, including their launcher pins.
- A seek bar for the song playing. Rest the pointer on the music capsule
  to see how far the song is, and drag the bar to move through it. It is
  in the lyrics panel too. Players that do not allow seeking show the
  position only.
- Turn on **Hide the taskbar completely** in Settings to keep the Windows
  taskbar from sliding in at the screen edge, on every monitor. It is off
  at first, and the taskbar comes back when you quit Islet.

### Fixed

- The combined Wi-Fi and Bluetooth switch now names the radios it controls
  and handles multiple adapters. Newer network scans take precedence.
- Rapid settings changes are saved in the order you made them.
- The notification dot clears after external dismissals. Failed reads
  offer a retry and leave the dot intact.
- Delayed app menus and keyboard layout lists no longer replace a newer
  panel. Hiding the language button closes its list.
- Retry a failed app lookup or launch without losing the search. Escape
  also closes the launcher after tabbing away from the search field.
- Use the wheel or arrows to reach apps that do not fit. The row scrolls
  to the active app when switching windows.
- If Windows cannot start the update installer, the island stays open
  and offers a retry. Asking for the update from two windows at once
  starts just one download.
- Stalled update downloads time out so you can try again.
- Restarting the tray clears old icons and ignores clicks from the previous tray.
- Volume and brightness reflect the latest reading after the sliders settle.
- The calendar uses distinct weekday labels and matching Gregorian dates.

## [0.5.2] - 2026-12-16

![Islet patch update](docs/releases/patch.webp)

### Fixed

- Turning off lyrics cancels the lookup, including its fallback search.
  Settings lists the metadata sent. Returning to a song during a lookup
  or changing the displayed title no longer leaves the lyrics loading.
- The launcher keeps the selected app when usage history arrives late.
- If Explorer is unavailable at startup, the island keeps auto-hiding
  until the shell registers it and accepts its dock.
- Pinning keeps the search box focused. Releasing the pointer outside
  a tile ends the drag. Unavailable apps can be unpinned, and a late
  reply no longer undoes a newer pin.
- Only successful launches count towards Most used. A new launch keeps
  the reduced weight of old launches.
- Timed lyrics follow playback speed and scroll long final lines.
  Lines beyond the end no longer keep waking the island. Bracketed
  text is preserved, and a time offset also works at the end of a file.
- A release notice interrupted before it can be read returns when the
  island is free. The bell keeps its dot until the panel has loaded
  the new notification.

## [0.5.1] - 2026-12-16

![Islet patch update](docs/releases/patch.webp)

### Added

- The island announces each new release once per session. Click **Update
  now** to install it, or **Download** in a portable copy to open the
  release page.

### Changed

- Islet checks GitHub ten seconds after launch and every five minutes
  after that. Previously it waited a minute and checked every six hours.

### Fixed

- With tray icons enabled, turning on Dock at the top now makes maximized
  windows stop below the island. Turning it off gives the space back
  immediately.

## [0.5.0] - 2026-12-16

![Islet minor update](docs/releases/minor.webp)

### Added

- Winter has a candy cane beside the clock, as the other seasons have a
  leaf, a pumpkin or daisies.
- The now-playing capsule takes the colour of the album art and fades to
  the next song's colour when the song changes. Art that is all but grey
  keeps the usual peach.
- Song lyrics, behind a setting that is off at first. Islet looks up the
  song playing on lrclib.net and shows the line being sung in a small
  pill beside the island. A click on the pill, or the lyrics button in the
  song's capsule, opens all the lyrics, washed with the song's colour: the
  line sung stays in focus, and a click on a line plays the song from
  there.
- The launcher has pinned apps, as Start does. A pin beside each app
  pins it to a grid at the top, and pinned apps can be dragged into a
  new order. They are apart from the apps pinned to the line.
- Before you type, the launcher lists the apps you start from it most
  first, under "Most used". A search also puts them first among equally
  good matches. An app you stop using gives way to newer habits within
  a few weeks.
- A portable Islet, as a `.zip` with each release (#121). Unzip it and run
  `islet.exe`: it keeps its settings, pins, themes and web view files in
  the `data` folder beside it, and nothing in the user profile. Instead
  of installing an update, it opens the release page.
- A docked mode (#127). With Dock at the top on in the settings, the
  island keeps a strip along the top of the screen that Windows leaves
  free, so maximized windows stop below it, as they do at the taskbar. It
  does not slide away then. The strip is given back when Islet exits or
  the switch goes off, and a launch after a crash gives back one that was
  left.

### Changed

- Album art is scaled down to the size the island shows it at before it
  reaches the UI, so a large cover no longer costs megabytes of memory.
- The island lets go of memory while it is hidden behind a fullscreen app
  or game, and takes it back when it shows again.
- Looping animations, such as the spinning cover and the bars while music
  plays, move while you look at the island and for a few seconds after
  something changes, and rest otherwise, and while the island is tucked
  away. They kept the island drawing every frame, about a quarter of a CPU
  core; resting, it uses under 1%.
- Notifications have a panel of their own, opened by a bell before the
  clock, instead of sharing the clock's. A dot on the bell says a new one
  came since you last looked. The Notifications switch in the settings
  shows or hides the bell along with the peeks.
- The chevron of the hidden icons turns over to point down while they are
  open, and turns back up as they close.
- The island uses a shorter window when its panels are closed. Closing a
  panel releases its rows and images, and following a song updates only
  the lines near the old and new position.
- The launcher keeps only the results near the visible part of the list
  and the selected app on screen. App icons are compressed without losing
  detail and released when they leave both the launcher and the taskbar.

### Fixed

- An open panel, such as the calendar or the lyrics, follows the island
  as it shrinks back, instead of staying where the island was.
- The Start icon stays at the centre of its circle under the pointer. It
  used to rise above it.

## [0.4.2] - 2026-12-15

### Fixed

- The language mark follows a Microsoft Store app in front, such as
  Calculator or Settings. It used to keep the language from before.
- The launcher finds an Arabic app name typed with ه for ة or ى for ي, as
  people often write them.
- Arabic and Hebrew song titles, window titles, notifications, tooltips
  and the name of an app asking for attention read from the right, and a
  long one is cut at its end. They used to be cut at the start, with
  words and brackets out of order.

## [0.4.1] - 2026-12-14

### Fixed

- An app that blinks its icon among the hidden icons no longer shows a
  black square in between.
- The launcher opens with the first app selected. It used to keep the row
  from last time, so Enter could start the wrong app.
- Alt+Space opens the launcher below the island while a window covers it.
  It used to open over the island, on top of the Start button and apps.
- The icon of an app that closes shrinks away where it is. It used to jump
  behind the other apps first.
- The app row shows what changed while an icon was pressed, such as an app
  asking for attention. It used to wait for the next change.
- The menu of an app closes by itself if the pointer left the island just
  before it opened. It used to stay open.
- Typing Japanese, Chinese or Korean in the launcher works: Enter takes the
  text being written instead of starting an app.
- An app whose icon could not be drawn, as can happen right after signing
  in, gets it later. It used to keep a letter until Islet was restarted.
- With two Wi-Fi adapters, networks are listed when only one adapter
  answers, and connecting uses the adapter that knows the password.
- Pinned apps are no longer lost if another program holds their file when
  Islet starts. They come back once the file can be read.
- Starting with Windows keeps pointing at an Islet on a drive that is not
  connected right now, instead of switching to another copy.
- If the theme in season cannot be loaded, the next one in season is worn
  instead of none.
- Switching "Hide the Windows taskbar" off and on quickly always ends with
  the taskbar as the setting shows.
- Muting right after moving the volume slider keeps the new volume.
- The island hides for a fullscreen app even if another window, such as a
  splash screen, was in front for a moment as it opened.

## [0.4.0] - 2026-12-14

### Added

- Autumn runs from September 1 to November 30. Amber and rust leaves fall
  over the island, and a leaf beside the clock rustles while music plays.
  Halloween still takes over from October 24 to 31.
- Alt+Space opens the launcher from any window, so an app can be found and
  started without the mouse. The same keys or Escape close it and go back
  to the window you were in. Fullscreen apps and games that hide the
  island keep the keys for themselves. While Islet has the keys, they no
  longer open the window menu of the app in front. "Search apps with
  Alt+Space" in the settings turns it off, and says so when another app
  has the shortcut.
- A theme can choose the colours of its particles with `colors` in
  `theme.json`, for light and for dark mode.

### Changed

- Hidden icons are smaller, 16 px like in the native taskbar, and sit
  closer together.

### Fixed

- "Clear all" under the calendar clears the notifications. They used to
  come back right away.
- Closing the launcher no longer sends what you type to an invisible
  window when the app you came from was closed or went to the tray in the
  meantime. The next window gets the keyboard instead.

## [0.3.1] - 2026-12-13

### Fixed

- The island hides for fullscreen apps and games again after Explorer
  restarts or crashes. Windows forgets who to tell about them then, so
  the island stayed on top, or stayed hidden if it was hidden before.
- Hidden icons keep up when an app animates its tray icon. Changes less
  than an eighth of a second apart used to hold back every other one.
- Turning "Hidden icons" off and on again quickly in the settings no
  longer leaves the icons in the state before the last click.
- A timer or Pomodoro that runs out while the PC sleeps is announced
  within five seconds of waking it. It used to sit at 0:00 for as long as
  the timer still had left when the PC went to sleep.
- Switching from one media app to another no longer shows the old app's
  track under the new one when the new app is slow to name its own.
- A check for updates that fails, as when Islet starts before the network
  is up, is made again after ten minutes instead of six hours.

## [0.3.0] - 2026-12-13

### Added

- Islet Setup bundles the MSI in a single Windows executable. Preview
  the taskbar, choose whether to start at sign-in, change the install
  folder and launch Islet when installation finishes.
- Spring runs from March 20 to May 31. Pink petals drift over a leafy
  vine, and two daisies open beside the clock when music plays. Pick
  Spring in Settings to keep it all year.
- Halloween runs from October 24 to 31. Bats flutter when you move onto
  the island, embers drift up, and the pumpkin beside the clock lights
  up while music plays. Theme authors can use `embers` in their own packs.
- Islet updates itself, so a new version no longer has to be downloaded
  by hand. It looks for one a minute after it starts and every six hours,
  and when one is out the clock's dropdown offers it. One click downloads
  it, checks its signature and installs it, and Islet starts again. It
  never installs anything until asked.
- The settings show the version running, can look for a newer one, and
  have a "Look for updates" switch to stop looking by itself.
- Each release now carries `latest.json` and the installer's signature,
  made by the release workflow when a version is tagged.
- A new notification peeks into the line for six seconds: the app's icon,
  the title and the first line of the text. A click opens the app. It
  shows whenever Windows shows its banner, so Do not disturb and the
  banners turned off in Windows' settings keep it quiet too, and the new
  "Notifications" capsule in the settings turns it off.
- The first time a new version starts, an "Updated to" capsule shows in
  the line for a few seconds, and a click opens its release notes.

### Fixed

- Windows no longer draws a second title bar or border through the
  transparent margins of Settings when the window opens.
- The hidden track title and timer digits no longer block clicks on the
  controls after the hover animation ends.
- Update checks can confirm the installed version against GitHub when
  the latest release predates automatic updates and has no manifest.
- Quitting Islet puts the Windows taskbar back again. With the tray's
  hidden icons on, the taskbar was asked through Islet's own tray
  window just as it closed, seemed to be visible already, and stayed on
  auto-hide.
- Two builds of Islet running at once, such as an installed one and a
  development build, no longer leave the Windows taskbar on auto-hide.
  The second one used to take the first one's auto-hide for your own
  setting. Now they share what the taskbar was, and the last one to quit
  puts it back.
- Opening the launcher no longer hides the island until Islet restarts
  when Islet started while a fullscreen app was in front.

### Security

- The updater now unpacks downloads with a `zip` release that fixes
  three advisories: a critical parser mismatch that could overwrite
  files, unbounded symlink handling, and an AES authentication bypass.
  Building Islet now needs Rust 1.92 or newer.

## [0.2.0] - 2026-12-11

- The launcher has pinned apps, as Start does. A pin beside each app
  pins it to a grid at the top, and pinned apps can be dragged into a
  new order. They are apart from the apps pinned to the line.
- Before you type, the launcher lists the apps you start from it most
  first, under "Most used". A search also puts them first among equally
  good matches. An app you stop using gives way to newer habits within
  a few weeks.

### Changed

- Everything the taskbar offers now opens inside the island instead of in
  the old taskbar or its flyouts:
  - The chevron lists the icons apps put in the tray, and a click, double
    click, right click or middle click on one goes to its app, so its menu
    or window opens as it would from the taskbar.
  - The language button lists the input languages to pick from.
  - The status marks are a button of their own that opens quick settings:
    Wi-Fi with the networks in range, Bluetooth, airplane mode, the
    battery, and sliders for the volume and the screen's brightness.
  - The time opens a calendar you can leaf through, the quick timers, and
    the notifications waiting in Windows, which can be opened or cleared.
  - A right click on Start, or "Power and tools" in the launcher, opens
    Show desktop, Task view, File Explorer, Task Manager and Windows
    settings, plus Lock, Sleep, Restart and Shut down; the last two ask
    again first.
  - An app's right-click menu lists the files it opened lately.
- The launcher's "Start menu" button became "Power and tools".

### Fixed

- Starting Islet while it already runs no longer starts a second copy that
  fights the first over the taskbar. The second one quits at once, and the
  one already running opens its settings to show it is there.
- A light strip no longer flashes around the island, in its notches and
  around the settings, when Windows painted an old-style title bar into
  the transparent window as it became active or inactive.
- A tooltip that glides from one icon to the next is no longer cut off,
  showing only a sliver of its text, because the window kept showing the
  spot where the glide began.
- Start's highlight is now a circle that follows the island's round end,
  with an even rim around it, instead of a square whose corners pressed
  into the curve.
- The island no longer hides as if a fullscreen app opened when the
  window in front only briefly changes, such as when the launcher gives
  the keyboard back to the desktop.
- A dropdown no longer closes right after opening when the click that
  opened it brings another window to the front.

## [0.1.0] - 2026-12-10

- The launcher has pinned apps, as Start does. A pin beside each app
  pins it to a grid at the top, and pinned apps can be dragged into a
  new order. They are apart from the apps pinned to the line.
- Before you type, the launcher lists the apps you start from it most
  first, under "Most used". A search also puts them first among equally
  good matches. An app you stop using gives way to newer habits within
  a few weeks.

### Changed

- The island is redesigned as one soft, pastel line instead of a black pill
  that expands into pages. Pinned apps, a notch and running apps sit in the
  line like on a taskbar, live activities are capsules inside it, and only
  small dropdowns open under it. It follows the system's light or dark mode.
  - Media and the timer are capsules that swap to their controls on hover;
    the timer is tinted by its kind.
  - Volume and brightness, battery, privacy, timer alerts and apps asking
    for attention pop up as short capsules next to the clock.
  - A group of windows, or a right click on an app, opens a dropdown of its
    windows with minimize, close, new window and pin.
  - The clock shows the time with the battery and privacy dots beside it;
    its dropdown shows the date and quick timers.
  - Notch dividers bite two soft semicircles out of the line, joined by a
    dotted perforation.
  - Everything moves with real spring physics: icons and capsules spring in
    and out, the line grows and shrinks, a highlight glides to the app in
    front, digits roll, and one tooltip glides between icons.
- The click-through region can now hold several shapes (the line, an open
  dropdown and the tooltip), and the island window is 1200 by 300 logical
  pixels to leave room for them.

### Added

- An installer: `npm run tauri build` makes an `.msi` that adds Islet to
  the Start menu and the desktop, with hand-drawn pages that say hello.
  Uninstalling Islet also stops it from starting with Windows, and shows
  the taskbar again if a crash left it hidden. Your settings and themes
  stay.
- An icon in the system tray while hiding the Windows taskbar is turned
  off. A click opens the settings, and its menu can hide the taskbar again
  or quit Islet.
- Start with Windows: a switch in the settings window makes Islet start
  when you sign in. It is off until you turn it on. Windows' own list of
  startup apps comes first: when Islet is turned off there, the switch
  says so and opens that list. Moving Islet to another folder is noticed
  the next time it runs.
- A settings window, opened with the gear in the clock's dropdown. It moves
  the island to the left, center or right of the screen, picks the theme or
  lets it change with the seasons, chooses what the line shows, and turns
  hiding the taskbar, sliding away from windows and hiding in fullscreen
  apps on and off. Every change takes effect at once and is saved in
  `settings.json`. The window wears the island's theme, and costs nothing
  while it is closed.
- Winter, the first built-in theme, worn from December 1 to January 6: icy
  colours, snow that falls and settles along the bottom of the line, and
  fairy lights that twinkle along its top while music plays. A theme of
  your own with the same id replaces a built-in one.
- Theme packs: a folder with a `theme.json`, a stylesheet and a few images,
  fonts or other files changes how the island looks. Put it in
  `%APPDATA%\app.islet.desktop\themes` and set `theme.id` in
  `settings.json` to its id. A theme can react while media plays, a timer
  counts or the battery charges. Every file stays inside the theme's
  folder, nothing is loaded from the internet, and a theme that cannot be
  loaded is logged while the island keeps its own look. The format is in
  [docs/themes.md](docs/themes.md).
- Seasonal themes: without a chosen `theme.id`, the island wears the
  installed theme whose `schedule` covers today, and switches just after
  midnight or on waking from sleep, without a restart. The shortest season
  wins, so a holiday theme can sit inside a longer one. `theme.id` stays a
  manual override, and the new `theme.auto` setting (on by default) turns
  seasonal themes off.
- Themes can let snow, confetti, petals or leaves fall inside the line,
  behind its icons and text. They fall while the pointer moves over the
  island or a popup shows, then settle and stop, so an idle island draws
  nothing. With reduced motion nothing falls.
- The island gets out of the way of the window in front. When a window
  reaches under it, such as a maximized browser with its tabs at the top
  edge, the line slides up and leaves a thin sliver at the top of the
  screen, so the window's tabs and title bar buttons stay in reach. Resting
  the pointer on the sliver brings the island back, and it slides away
  again shortly after the pointer leaves. Popups and open dropdowns keep it
  out. Other windows are never moved or resized.
- Taskbar takeover: while Islet runs, the native taskbar is set to
  auto-hide, so it gets out of the way but still slides in from its edge
  with its tray icons. Quitting Islet puts back the taskbar setting it
  found, and so do a panic and signing out or shutting down. After a crash
  or a forced kill, the next launch puts it back. A setting the user
  changes while Islet runs is left alone. Turn off "Hide the Windows
  taskbar" in the settings to keep the taskbar as it is.
- A Quit button in the clock's dropdown.
- `settings.json` in Islet's config folder, written with the defaults on
  first launch.
- A Start button at the head of the line opens a launcher that searches
  every installed app, desktop and store apps alike, as Start lists them
  under "All apps". It ranks whole names, then the start of a name, the
  start of any word, initials ("vsc" for Visual Studio Code), and letters
  in order. Arrow keys move through the results, Enter starts one, and a
  button opens the real Start menu. The launcher is the only part of the
  island that takes the keyboard: Escape gives it back to the window that
  had it, and clicking another window closes the launcher.
- Window previews: resting on a running app shows a card for each of its
  windows, with its title, a close button and a live picture of it drawn
  by the window manager; a minimized window shows how it last looked.
  Once open, previews follow the pointer from app to app, as on the
  taskbar. A click on a card switches to that window, a middle click or
  the close button closes it. Apps with more than six windows keep the
  menu of their windows instead.
- Network and sound marks beside the clock, next to the battery: Wi-Fi
  arcs or cellular bars by signal strength, a screen for a wired
  connection, faded when there is no internet, and a speaker with its
  waves or muted. Each mark has a tooltip with the network name or volume.
- The clock's dropdown shows tiles for the network, sound and battery, and
  buttons that open Windows' quick settings and notification center. On
  Windows 10 both open the Action Center.
- Two buttons before the clock, as at the taskbar's end: a chevron that
  opens the tray's hidden icons, so third-party tray icons stay reachable
  while the taskbar is hidden, and the input language, such as "ENG",
  which follows the window in front and moves to the next language on a
  click. Like the taskbar, the language is left out while only one
  keyboard layout is installed.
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
- Now playing: the island follows the media session Windows shows in its own
  media flyout. The collapsed pill shows the album art and a level meter
  that only moves while music plays; the expanded pill shows the art, title,
  artist, and previous, play/pause and next buttons. Updates arrive as
  system events and nothing is polled, and album art is only read and sent
  when the track changes (`islet-windows` media, `islet-core` media).
- `npm run dev` with `?demo` in the URL shows a fake media session, so the
  media activity can be styled in a normal browser.
- Battery popup: the pill widens into a short banner when the charger is
  plugged in or out, when the battery is fully charged, and once per
  discharge at 20% and 10%. It shows the status, the charge and a battery
  icon, green on the charger and red when low, and returns to the previous
  shape after a few seconds or on a click. Readings come from system power
  events and nothing is polled; PCs without a battery never show it
  (`islet-windows` battery, `islet-core` battery). In the `?demo` page,
  `c`, `f`, `l` and `k` trigger the popups.
- Themes can resize the banner shape with `--pill-banner-width`,
  `--pill-banner-height` and `--pill-banner-radius`, and recolour the
  battery with the `--battery-*` custom properties.
- Volume and brightness popup: when the volume, mute state or built-in
  display brightness changes, the pill widens into a banner with a speaker
  or sun icon, a level bar and the percentage, and closes 1.5 seconds after
  the last change. Starting the app or switching the audio output device
  does not pop it up. Changes come from Core Audio callbacks and the
  brightness power setting notification, so nothing is polled; external
  monitors' brightness is not covered (`islet-windows` volume and
  brightness, `islet-core` level). In the `?demo` page, the arrow keys, `m`,
  `[` and `]` drive it, and themes can recolour it with `--level-*`.
- Fullscreen awareness: the island hides while a fullscreen app, game or
  video is in front on its monitor, and comes back without taking focus
  when that app closes or loses focus. It uses the shell's own fullscreen
  notification, the one the taskbar follows, so nothing is polled and no
  space is reserved on screen. If Islet starts behind a fullscreen app it
  starts hidden and checks once a second until that app leaves
  (`islet-windows` fullscreen, `islet-core` fullscreen).
- Timers: a countdown, a stopwatch, or a Pomodoro cycle (four 25-minute
  focus rounds with 5-minute breaks and a 15-minute break after the
  fourth, each phase starting by itself). Open the pill and pick 5 min,
  15 min, Pomodoro or Stopwatch; the collapsed pill then shows a progress
  ring and the time, ahead of media. The expanded pill shows the time,
  the phase and pause, skip and stop buttons, and a popup announces a
  finished countdown or a new phase. When music plays as well, the
  expanded pill has a page for each, switched with the mouse wheel or the
  dots at the bottom. Rust only wakes when a period runs out and the UI
  redraws once a second while a timer runs, so a paused or idle timer
  costs nothing (`islet-core` timer). In the `?demo` page timers run at a
  second per minute, and themes can recolour them with `--timer-*`.
- Privacy indicator: a green dot in the pill while an app uses the camera
  and an orange one while an app uses the microphone, centred in the
  collapsed pill and at the top of the expanded one. When an app starts
  using either, a popup names it for 3 seconds, such as "Microphone ·
  Discord". Islet reads the records Windows keeps for its own privacy
  settings page and sleeps on registry change notifications, so nothing is
  polled and nothing is loaded into the apps being watched (`islet-windows`
  privacy, `islet-core` privacy). In the `?demo` page, `m`, `v` and `n`
  start and stop fake apps, and themes can recolour it with `--privacy-*`.
- Running apps: the expanded pill's first page shows the apps with open
  windows, grouped by app the way the taskbar groups them, with their
  icons and a dot under each (wider for several windows, long and white
  for the app in front, orange when it asks for attention). Click an app
  to switch to it, click it again to minimize it, or click a group to
  move through its windows; right-click it to step through its windows
  and switch to, minimize, restore or close each one. When an app flashes
  for attention, the pill pops up its name, a click on the popup opens
  it, and a thin orange ring stays on the pill until it is opened. The
  pill opens on this page when no timer or media is showing. Store apps,
  windows on other virtual desktops and tool windows are handled like
  the taskbar does. Window changes come from the shell's taskbar
  notifications and out-of-context window events, so nothing is polled
  (`islet-windows` apps, `islet-core` apps). In the `?demo` page, `w`
  opens a window and `a` asks for attention, and themes can recolour the
  page with `--apps-*`.
- Pinned apps: pin a running app from its right-click sheet, or drag it
  in among the pins. Pinned apps lead the row in the order you choose,
  with no dot until they run. Click a pin to start its app, middle-click
  or Shift-click any app to open a new window, drag pins to reorder them,
  and unpin from the sheet, which also opens for pins that are not
  running. Apps start through their Apps folder entry, which store apps
  need, or else their executable. Pins are saved to `pins.json` in
  Islet's config folder (`%APPDATA%\app.islet.desktop`); a file that
  cannot be read is kept as `pins.json.bak` (`islet-core` pins,
  `islet-windows` apps). The `?demo` page starts with two pins.

[Unreleased]: https://github.com/flxnsee/islet/compare/v0.7.1...HEAD
[0.7.1]: https://github.com/flxnsee/islet/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/flxnsee/islet/compare/v0.6.1...v0.7.0
[0.6.1]: https://github.com/flxnsee/islet/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/flxnsee/islet/compare/v0.5.2...v0.6.0
[0.5.2]: https://github.com/flxnsee/islet/compare/v0.5.1...v0.5.2
[0.5.1]: https://github.com/flxnsee/islet/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/flxnsee/islet/compare/v0.4.2...v0.5.0
[0.4.2]: https://github.com/flxnsee/islet/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/flxnsee/islet/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/flxnsee/islet/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/flxnsee/islet/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/flxnsee/islet/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/flxnsee/islet/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/flxnsee/islet/releases/tag/v0.1.0
