import type { MediaCommand, NowPlaying } from "./media";

/** A tiny gradient square standing in for album art. */
const ART =
  "data:image/svg+xml," +
  encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"><defs><linearGradient id="g" x2="1" y2="1"><stop stop-color="#ff7a59"/><stop offset="1" stop-color="#6a5cff"/></linearGradient></defs><rect width="1" height="1" fill="url(#g)"/></svg>',
  );

/**
 * Development only: feeds a fake media session to the UI so the media
 * activity can be styled in a normal browser. Transport buttons work on
 * the fake session.
 */
export function startDemo(show: (state: NowPlaying) => void): (command: MediaCommand) => void {
  const tracks = [
    { title: "Midnight Drive", artist: "Neon Coast" },
    { title: "A Very Long Song Title That Does Not Fit", artist: "Someone With A Long Name" },
  ];
  let index = 0;
  let playing = true;

  const render = (): void => {
    const track = tracks[index] ?? tracks[0];
    show({
      session: {
        title: track?.title ?? "",
        artist: track?.artist ?? "",
        album: "",
        status: playing ? "playing" : "paused",
        controls: { play: !playing, pause: playing, next: true, previous: true },
      },
      artwork: index === 0 ? ART : null,
      revision: 0,
      artworkRevision: 0,
    });
  };

  const command = (cmd: MediaCommand): void => {
    if (cmd === "togglePlayPause" || cmd === "play" || cmd === "pause") {
      playing = cmd === "togglePlayPause" ? !playing : cmd === "play";
    } else {
      index = (index + (cmd === "next" ? 1 : tracks.length - 1)) % tracks.length;
    }
    render();
  };

  render();
  return command;
}
