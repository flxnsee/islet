import { Banner } from "./banner";
import { type BatteryAlert, type BatteryStatus, alertDuration, watchBattery } from "./battery";
import { BatteryView } from "./batteryView";
import { trackHitArea } from "./hitArea";
import { type MediaCommand, type NowPlaying, sendMediaCommand, watchMedia } from "./media";
import { NowPlayingView } from "./nowPlaying";
import { Pill } from "./pill";

const island = document.querySelector<HTMLDivElement>("#island");

if (island) {
  const refreshHitArea = trackHitArea(island);
  const pill = new Pill(island, refreshHitArea);
  const banner = new Banner(pill, island);
  let onCommand: (command: MediaCommand) => void = sendMediaCommand;
  const nowPlaying = new NowPlayingView(island, (command) => onCommand(command));
  const battery = new BatteryView(island);

  // A click dismisses a popup; otherwise it is a temporary trigger until
  // more activities drive the state.
  island.addEventListener("click", () => {
    if (banner.active) {
      banner.dismiss();
    } else {
      pill.toggle();
    }
  });

  const showMedia = (state: NowPlaying): void => {
    nowPlaying.render(state);
    if (!nowPlaying.active) {
      if (banner.active) {
        banner.resumeTo("collapsed");
      } else {
        pill.setState("collapsed");
      }
    }
  };

  const showBattery = (status: BatteryStatus, alert: BatteryAlert | null): void => {
    battery.setReading(status.battery);
    if (alert !== null && status.battery !== null) {
      battery.setAlert(alert);
      banner.show("battery", alertDuration(alert));
    }
  };

  watchMedia(showMedia).catch((err: unknown) => {
    console.error("failed to watch media", err);
  });
  watchBattery(showBattery).catch((err: unknown) => {
    console.error("failed to watch the battery", err);
  });

  // `npm run dev`, then open http://localhost:1420/?demo to style the
  // activities in a normal browser. Removed from production builds.
  if (import.meta.env.DEV && new URLSearchParams(location.search).has("demo")) {
    void import("./mediaDemo").then(({ startDemo }) => {
      onCommand = startDemo(showMedia);
    });
    void import("./batteryDemo").then(({ startBatteryDemo }) => {
      startBatteryDemo(showBattery);
    });
  }
}
