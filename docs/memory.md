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

To be measured.
