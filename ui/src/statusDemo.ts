import type { Level } from "./level";
import type { NetworkReading, ShellPanel, SoundReading, StatusPayload } from "./status";

/** The networks `i` steps through. */
const NETWORKS: NetworkReading[] = [
  { connection: "wifi", internet: true, bars: 5, name: "Lighthouse" },
  { connection: "wifi", internet: true, bars: 2, name: "Lighthouse" },
  { connection: "wifi", internet: false, bars: 4, name: "Cafe Guest" },
  { connection: "ethernet", internet: true, bars: null, name: "Network 2" },
  { connection: "cellular", internet: true, bars: 3, name: "Carrier" },
  { connection: "offline", internet: false, bars: null, name: null },
];

/** What the demo hands back to the island. */
export interface StatusDemo {
  /** Logs the panel instead of opening it. */
  onPanel: (panel: ShellPanel) => void;
  /** Follows the volume demo, so the sound mark moves with the popup. */
  onLevel: (level: Level) => void;
}

/**
 * Development only: drives the network and sound marks so they can be
 * styled in a normal browser.
 *
 * - `i` steps through Wi-Fi, weak Wi-Fi, no internet, Ethernet, cellular
 *   and offline
 * - the volume keys of the level demo move the sound mark
 */
export function startStatusDemo(show: (status: StatusPayload) => void): StatusDemo {
  let network = 0;
  let sound: SoundReading = { percent: 40, muted: false };
  let revision = 0;

  const emit = (): void => {
    revision += 1;
    show({ revision, network: NETWORKS[network] ?? null, sound });
  };

  addEventListener("keydown", (event) => {
    if (event.key === "i") {
      network = (network + 1) % NETWORKS.length;
      emit();
    }
  });

  emit();
  return {
    onPanel: (panel) => console.info("open panel", panel),
    onLevel: (level) => {
      if (level.kind === "volume") {
        sound = { percent: level.percent, muted: level.muted };
        emit();
      }
    },
  };
}
