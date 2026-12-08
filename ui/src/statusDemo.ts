import type { NetworkReading, StatusPayload } from "./status";

/** The networks `i` steps through. */
const NETWORKS: NetworkReading[] = [
  { connection: "wifi", internet: true, bars: 5, name: "Lighthouse" },
  { connection: "wifi", internet: true, bars: 2, name: "Lighthouse" },
  { connection: "wifi", internet: false, bars: 4, name: "Cafe Guest" },
  { connection: "ethernet", internet: true, bars: null, name: "Network 2" },
  { connection: "cellular", internet: true, bars: 3, name: "Carrier" },
  { connection: "offline", internet: false, bars: null, name: null },
];

/**
 * Development only: drives the network mark so it can be styled in a
 * normal browser.
 *
 * - `i` steps through Wi-Fi, weak Wi-Fi, no internet, Ethernet, cellular
 *   and offline
 */
export function startStatusDemo(show: (status: StatusPayload) => void): void {
  let network = 0;
  let revision = 0;

  const emit = (): void => {
    revision += 1;
    show({ revision, network: NETWORKS[network] ?? null });
  };

  addEventListener("keydown", (event) => {
    if (event.key === "i") {
      network = (network + 1) % NETWORKS.length;
      emit();
    }
  });

  emit();
}
