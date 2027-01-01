# Theme packs

A theme changes how the island looks. It is a small folder: a `theme.json`
that describes it, a stylesheet that goes over the island's own, and a few
images, fonts or other files.

## Built-in themes

| Id | In season | What it does |
|---|---|---|
| `spring` | March 20 to May 31 | Pink petals fall over a leafy vine, and the daisies beside the clock bloom while music plays. |
| `autumn` | September 1 to November 30 | Amber and rust leaves drift down, and a leaf beside the clock rustles while music plays. Halloween takes over from October 24 to 31. |
| `halloween` | October 24 to 31 | Bats flutter on hover, embers rise, and a carved pumpkin glows beside the clock while music plays. |
| `plain` | never, only when picked | Neutral greys, thin lines instead of notches, and no decoration, particles or song colours. What is on takes the accent colour. |
| `winter` | December 1 to January 6 | Icy colours, falling and settled snow, a candy cane beside the clock, and fairy lights while music plays. |

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="themes/spring-dark.png">
  <img src="themes/spring-light.png" width="719" alt="Spring with pink petals and two daisies in bloom beside the clock while music plays.">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="themes/halloween-dark.png">
  <img src="themes/halloween-light.png" width="719" alt="Halloween with bats, rising embers and a glowing carved pumpkin beside the clock while music plays.">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="themes/winter-dark.png">
  <img src="themes/winter-light.png" width="719" alt="Winter with falling snow, a candy cane beside the clock and fairy lights while music plays.">
</picture>

They come with Islet, from the [`themes`](../themes) folder of the repo,
which is a good place to start from for your own. A theme of your own with
the same id replaces a built-in one; if yours cannot be read, the built-in
one is worn.

## Trying a theme

1. Put the theme's folder in `%APPDATA%\app.islet.desktop\themes`, or in
   `data\config\themes` next to a portable `islet.exe`. Islet makes that
   folder the first time it starts. The folder's name must be
   the theme's id, so a theme with the id `harvest` lives in
   `themes\harvest\theme.json`.
2. If the theme has a `schedule`, that is all: Islet wears it on the days
   it covers. To wear a theme every day instead, pick it in the settings
   window, which the gear in the clock's dropdown opens. That sets
   `theme.id` in `%APPDATA%\app.islet.desktop\settings.json`, where you
   can also set it by hand while Islet is not running:

   ```json
   {
     "version": 1,
     "theme": { "id": "harvest", "auto": true }
   }
   ```

## Which theme is worn

| `theme.id` | `theme.auto` | The island wears |
|---|---|---|
| a theme's id | either | that theme, whatever the date |
| `null` | `true` (the default) | the theme in season, or its own look if none is |
| `null` | `false` | its own look |

A theme is in season on the days its `schedule` covers. When several are,
the one with the shortest season wins, so a theme for Christmas week takes
over from a theme for the whole winter, and gives it back afterwards.
Themes with seasons of the same length go by id. If that theme cannot be
loaded, the next one in season is worn instead. A theme without a
schedule is never in season; it is only worn when `theme.id` names it.

Islet looks again just after midnight and when it comes back from sleep,
so a new season starts without a restart. It also looks again when you
change the theme in the settings window, which lists new themes as soon as
you come back to it. Changes made to `settings.json` by hand are read the
next time Islet starts.

A theme that cannot be loaded never breaks the island: Islet logs why and
keeps its own look. Run Islet from a terminal to see the log.

## Layout

```
harvest/
├─ theme.json
├─ style.css
└─ assets/
   ├─ lights.json
   └─ leaf.svg
```

## `theme.json`

```json
{
  "id": "harvest",
  "name": "Harvest",
  "version": "1.0.0",
  "schedule": { "from": "09-22", "to": "11-30" },
  "styles": "style.css",
  "particles": { "type": "leaves", "density": 0.4 },
  "assets": ["assets/lights.json"],
  "reactions": { "mediaPlaying": "lights-twinkle" }
}
```

| Field | Required | What it is |
|---|---|---|
| `id` | yes | Lowercase letters, digits and single hyphens, starting with a letter, at most 32 characters, like `cherry-blossom`. It is also the folder's name. |
| `name` | yes | The name the theme is shown by, at most 48 characters. |
| `version` | yes | The theme's own version, `major.minor.patch`. |
| `schedule` | no | When the theme is in season: `from` and `to` are days of the year written `MM-DD`, both included. A range whose end comes before its start runs across the new year, so `12-01` to `01-06` covers December and the first days of January. A theme without a schedule is only used when picked by hand. |
| `styles` | no | The theme's stylesheet, a `.css` file in the pack. |
| `particles` | no | Choose `snow`, `confetti`, `petals`, `leaves` or `embers` for `type` and a `density` from 0 to 1. `colors` is optional (see below). |
| `assets` | no | Other files the theme uses, such as animations, at most 32. Images and fonts the stylesheet points to need not be listed. |
| `reactions` | no | A reaction name for each activity the theme reacts to (see below). |

Paths inside the pack use `/` between folders. File and folder names use
letters, digits, `.`, `_` and `-`, and never start with a dot.

Fields Islet does not know are ignored. A field it knows with a value it
cannot use, such as a misspelled particle type, stops the theme from
loading, so a mistake shows up in the log instead of being skipped.

## Particles

Particles stay inside the line, behind its icons and text. Embers rise from
the bottom and the other kinds fall from the top. Moving the pointer over
the line or showing a popup brings them in for a few seconds. Drawing stops
when the last particles leave. Turning off animations in Windows also turns
off particles, and so does **Snow, petals and embers** in Islet's settings.

`density` is how many there are for the line's width. Around `0.4` is
calm; `0` shows none.

Each type has its own colours for light and for dark mode. `colors` replaces
them, such as with blue and yellow confetti:

```json
"particles": {
  "type": "confetti",
  "density": 0.4,
  "colors": {
    "light": ["#0057b7", "#ffd700"],
    "dark": ["#4d9bff", "#ffe14d"]
  }
}
```

Write every colour as `#rrggbb`. List 1 to 8 for each mode, and as many for
`dark` as for `light`: a particle keeps its place in the list when Windows
changes modes. Each particle picks one of the colours at random, so listing
one twice makes it more common.

## The stylesheet

The theme's stylesheet is applied after the island's own, so a rule with
the same selector wins. The easiest way to restyle the island is to set the
custom properties at the top of
[`ui/src/style.css`](../ui/src/style.css), in both light and dark mode:

```css
:root {
  --surface: #f3f8fd;
  --surface-2: #e4eef8;
  --ink: #26405a;
  --accent: #5d9bd6;
}

@media (prefers-color-scheme: dark) {
  :root {
    --surface: #1d2a3a;
    --surface-2: #26364a;
    --ink: #e6f0fa;
  }
}

.line {
  background-image: url(assets/snowflake.svg);
}
```

`--accent` colours what is on or in front, and `--glide` is the highlight
behind the app in front. When the user picks an **Accent colour** in the
settings, theirs replaces both, so leave anything that should always keep
its colour out of them. In the same way, a **Background** of the user's own
replaces `--surface`, `--surface-2`, `--ink`, `--ink-2`, `--ink-3` and
`--glide`, and brings the light or dark mode that goes with it.

**Corners** in the settings sets `--round`, from 1 for round corners down to
0.2. Multiply a radius of your own by it, as in
`border-radius: calc(12px * var(--round, 1))`, and it follows along.

While a theme is on, the page's root element names it in `data-theme`, so
`[data-theme="winter"]` matches.

- Point to images and fonts with `url(…)`, relative to the stylesheet,
  like `url(assets/snowflake.svg)` or `url("../fonts/frost.woff2")`.
  Islet puts each file into the stylesheet as a `data:` URL when the theme
  loads. A path that leads outside the pack stops the theme from loading.
- Images may be PNG, JPEG, GIF, WebP, AVIF or SVG, and fonts WOFF2, WOFF,
  TTF or OTF.
- The island never loads anything from the internet, so `http:` and
  `https:` addresses do not work, and `@import` rules are ignored.

## Reactions

A theme can change while something is happening on the island. Each entry
in `reactions` maps an activity to a name of your choice: lowercase
letters, digits and hyphens, starting with a letter. While the activity
goes on, the page's root element lists the name in its `data-reactions`
attribute.

| Activity | Goes on while |
|---|---|
| `mediaPlaying` | media is playing |
| `timerRunning` | a timer is counting, not paused |
| `charging` | the battery is charging |

```css
[data-reactions~="lights-twinkle"] .line {
  animation: twinkle 1.6s ease-in-out infinite alternate;
}
```

An animation that loops makes the island draw every frame for as long as
it runs, about a quarter of a CPU core. Loop only inside a reaction, so
the loop stops when the activity does. Islet also pauses every looping
animation, a theme's too, while the island rests: when the pointer is
elsewhere, nothing is open, and nothing changed for a few seconds. It
pauses them while the island is tucked away under a window as well.

## Limits

| What | Largest |
|---|---|
| `theme.json` | 64 KB |
| The stylesheet | 256 KB |
| Each image, font or asset | 2 MB |
| Every file of the theme together | 8 MB |
| The files a stylesheet points to, counted each time it does | about 12 MB |

## Trying a theme in a browser

`npm run dev`, then open `http://localhost:1420/?demo` and press `y` to go
through the themes in [`themes`](../themes), and back to the island's own
look. Put your own there to try it against the demo island.
