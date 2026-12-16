# Memory

How much memory Islet uses, measured the same way each time, so every
change that should make it smaller can be checked against these numbers.
The plan for making it smaller is issue #128.

## How to measure

Run a release build (`npx tauri build --no-bundle`, then
`target\release\islet.exe`), or the installed app, and in PowerShell:

```powershell
./scripts/memory.ps1 -Label "collapsed idle"
```

It finds `islet.exe`, the WebView2 processes it started and their
children, and takes five samples two seconds apart. It prints the median
for each kind of process and the total:

- **Private MB** is memory committed for the process alone. The tables
  below compare this one.
- **Private WS MB** is the part of it that is in RAM. Task Manager's
  Memory column shows this one, so it is the number people see.

Apps started from the island are children of `islet.exe` too. The script
leaves them out of the total and lists them on their own.

`-Minutes 60` keeps sampling for an hour, one total a minute, to show
memory that only grows. `-Csv file.csv` appends the results to a file.

Measure each state after it has settled for a few seconds, with the
pointer away from the island unless the state needs it there. A
maximized window covers the whole screen while the taskbar is auto-hidden,
so Islet treats it as fullscreen and hides: put a smaller window in front
to measure the island while it shows.

## Baseline

`main` at `939f2ad` (0.4.2 and the art-tinted capsule), release build.
Windows 11 Pro 26300, WebView2 158.0.4370.61, GeForce GTX 1660 Ti, 16 GB,
one 1920×1080 monitor at 100%, winter theme, a video playing in Chrome.

Private MB:

| State | islet | browser | GPU | renderer | network | storage | crashpad | **total** |
|---|---|---|---|---|---|---|---|---|
| Hidden behind a maximized window | 16.3 | 31.6 | 92.2 | 57.1 | 12.4 | 8.4 | 3.2 | **221.9** |
| Showing, collapsed | 20.5 | 32.5 | 96.4 | 55.0 | 12.0 | 8.3 | 3.0 | **227.8** |
| Pointer on the now-playing capsule | 20.4 | 31.8 | 94.2 | 55.5 | 12.1 | 8.3 | 3.0 | **225.4** |
| Launcher open, its whole list scrolled | 41.5 | 32.1 | 104.4 | 69.6 | 12.0 | 8.3 | 3.0 | **270.8** |
| Collapsed again, after every panel | 41.0 | 31.9 | 98.2 | 70.1 | 12.0 | 8.3 | 3.0 | **264.5** |

Private working set, as Task Manager shows it: 131.0 hidden, 133.2
collapsed, 168.3 with the launcher open, 170.2 after every panel.

"Every panel" is the launcher, the tray's hidden icons, the input
languages, the calendar with notifications, sound, and a window preview.

### What it shows

- WebView2 is about 85% of the total, and its GPU process is the largest
  part, at 92 to 104 MB.
- Hiding the island frees almost nothing: hidden is only 6 MB below
  showing. WebView2 is not told that nothing of it is on screen.
- Opening panels costs about 37 MB that never comes back. Most of it is
  the launcher: `islet.exe` doubles from 20 to 41 MB while it reads the
  installed apps' icons, and the renderer grows by 15 MB. Both stay there
  after the launcher closes.
- Nothing launched from the island was running, so Task Manager had no
  other apps to count under Islet here.

### An hour

The same build, sampled once a minute for an hour of ordinary use after
the panels above (`-Minutes 60`), from 23:24 to 00:23.

| | Private MB | Private WS MB |
|---|---|---|
| First ten minutes, on average | 272.2 | about 170 |
| Last ten minutes, on average | 305.7 | about 120 |
| Lowest and highest | 264.5 and 388.8 | 81.3 and 177.9 |

At the end, by kind of process: islet 46.1, browser 33.9, GPU 113.9,
renderer 81.7, network 12.3, storage 8.4, crashpad 3.0, total **299.5**.
Against "collapsed again, after every panel" that is islet +5, GPU +16
and renderer +12.

- Private bytes crept up by about 30 MB over the hour. Part of that may
  be the panels used along the way, so this needs a longer run with the
  same steps repeated before it can be called a leak.
- The GPU process jumps by up to 90 MB for a minute at a time and comes
  back down. These are frames being drawn, not kept.
- Windows trims the working set of a process that sits unused: what Task
  Manager shows fell from about 175 to 95 MB within half an hour, and rose
  to 136 MB again when the island was used. The private bytes stayed.

## Compact window and launcher

Compared release builds of `64e57ad` and the same revision with the
compact window, panel cleanup and icon changes. Both ran on Windows 11
at 100% scale with winter active and a video playing. A separate test
profile kept the island visible with taskbar takeover, automatic hiding,
the launcher shortcut and tray collection off. The memory script matched
the renamed test executable and its six WebView2 processes.

| State | Private MB before | After | Private WS MB before | After |
|---|---:|---:|---:|---:|
| Collapsed, after startup settled | 239.2 | 242.8 | 147.4 | 145.9 |
| Launcher open, scrolled to the last app | 336.8 | 257.7 | 236.7 | 160.2 |
| Collapsed again after Escape | 283.8 | 248.3 | 187.5 | 157.3 |

The idle row uses five samples one second apart on a warm start. The
launcher rows use three samples one second apart, scrolling a page at
a time through the same list. The largest difference was in the renderer.
After closing, its private working set went from 67.8 to 47.0 MB.
The native process still held 39.9 MB after closing, up from 8.8 MB
before opening the launcher.

Idle memory varied between launches, especially GPU private bytes.
The smaller surface did not show a clear reduction in idle private
bytes. These short runs do not establish an upper bound or long-term
memory stability.
