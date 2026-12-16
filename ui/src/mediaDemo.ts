import type { MediaCommand, NowPlaying } from "./media";

/** A tiny gradient square standing in for album art. */
function art(from: string, to: string): string {
  return (
    "data:image/svg+xml," +
    encodeURIComponent(
      `<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 1 1"><defs><linearGradient id="g" x2="1" y2="1"><stop stop-color="${from}"/><stop offset="1" stop-color="${to}"/></linearGradient></defs><rect width="1" height="1" fill="url(#g)"/></svg>`,
    )
  );
}

/**
 * Development only: feeds a fake media session to the UI so the media
 * activity can be styled in a normal browser. Transport buttons work on
 * the fake session.
 */
export function startDemo(show: (state: NowPlaying) => void): (command: MediaCommand) => void {
  const tracks = [
    { title: "Midnight Drive", artist: "Neon Coast", art: art("#ff7a59", "#6a5cff") },
    { title: "Evergreen", artist: "The Pines", art: art("#1f8a5b", "#0d3b2e") },
    { title: "Deep Water", artist: "Harbour", art: art("#2a6fdb", "#0b1f4d") },
    {
      title: "A Very Long Song Title That Does Not Fit",
      artist: "Someone With A Long Name",
      art: null,
    },
  ];
  let index = 0;
  let playing = true;
  // Every demo song is 3:20. Where playback was when it last started or
  // stopped, and when that was, as an app would report it.
  const duration = 200_000;
  let position = 0;
  let since = Date.now();
  const now = (): number =>
    playing ? Math.min(position + Date.now() - since, duration) : position;

  const render = (): void => {
    const track = tracks[index] ?? tracks[0];
    show({
      session: {
        title: track?.title ?? "",
        artist: track?.artist ?? "",
        album: "",
        status: playing ? "playing" : "paused",
        controls: { play: !playing, pause: playing, next: true, previous: true, seek: true },
        timeline: { positionMs: position, durationMs: duration, updatedAtMs: since, rateMilli: 1000 },
      },
      artwork: track?.art ?? null,
      revision: 0,
      artworkRevision: 0,
    });
  };

  const command = (cmd: MediaCommand): void => {
    position = now();
    since = Date.now();
    if (typeof cmd === "object") {
      position = Math.min(Math.max(0, Math.round(cmd.seek.positionMs)), duration);
    } else if (cmd === "togglePlayPause" || cmd === "play" || cmd === "pause") {
      playing = cmd === "togglePlayPause" ? !playing : cmd === "play";
    } else {
      index = (index + (cmd === "next" ? 1 : tracks.length - 1)) % tracks.length;
      position = 0;
    }
    render();
  };

  render();
  return command;
}
