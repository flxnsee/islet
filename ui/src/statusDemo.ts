import type { Level } from "./level";
import type {
  InputLanguage,
  NetworkReading,
  ShellPanel,
  SoundReading,
  StatusPayload,
} from "./status";

/** The input languages `l` and a click on the language step through. */
const LANGUAGES: (InputLanguage | null)[] = [
  { code: "ENG", name: "English (United States)" },
  { code: "UKR", name: "Ukrainian (Ukraine)" },
  { code: "DEU", name: "German (Germany)" },
  null,
];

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
 * - `l` steps through input languages, and none, as with one keyboard
 *   layout; a click on the language moves to the next one with a layout
 * - the volume keys of the level demo move the sound mark
 */
export function startStatusDemo(show: (status: StatusPayload) => void): StatusDemo {
  let network = 0;
  let language = 0;
  let sound: SoundReading = { percent: 40, muted: false };
  let revision = 0;

  const emit = (): void => {
    revision += 1;
    show({
      revision,
      network: NETWORKS[network] ?? null,
      sound,
      language: LANGUAGES[language] ?? null,
    });
  };
  const nextLanguage = (): void => {
    language = (language + 1) % LANGUAGES.length;
    emit();
  };

  addEventListener("keydown", (event) => {
    if (event.key === "i") {
      network = (network + 1) % NETWORKS.length;
      emit();
    } else if (event.key === "l") {
      nextLanguage();
    }
  });

  emit();
  return {
    onPanel: (panel) => {
      console.info("open panel", panel);
      if (panel === "inputSwitcher") {
        // Windows moves among the languages that have a layout.
        language = (language + 1) % (LANGUAGES.length - 1);
        emit();
      }
    },
    onLevel: (level) => {
      if (level.kind === "volume") {
        sound = { percent: level.percent, muted: level.muted };
        emit();
      }
    },
  };
}
