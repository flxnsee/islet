import { trackHitArea } from "./hitArea";
import { type MediaCommand, type NowPlaying, sendMediaCommand, watchMedia } from "./media";
import { NowPlayingView } from "./nowPlaying";
import { Pill } from "./pill";

const island = document.querySelector<HTMLDivElement>("#island");

if (island) {
  const refreshHitArea = trackHitArea(island);
  const pill = new Pill(island, refreshHitArea);
  let onCommand: (command: MediaCommand) => void = sendMediaCommand;
  const nowPlaying = new NowPlayingView(island, (command) => onCommand(command));

  // Temporary trigger until more activities drive the state.
  island.addEventListener("click", () => pill.toggle());

  const showMedia = (state: NowPlaying): void => {
    nowPlaying.render(state);
    if (!nowPlaying.active) {
      pill.setState("collapsed");
    }
  };

  watchMedia(showMedia).catch((err: unknown) => {
    console.error("failed to watch media", err);
  });

  // `npm run dev`, then open http://localhost:1420/?demo to style the media
  // activity in a normal browser. Removed from production builds.
  if (import.meta.env.DEV && new URLSearchParams(location.search).has("demo")) {
    void import("./mediaDemo").then(({ startDemo }) => {
      onCommand = startDemo(showMedia);
    });
  }
}
