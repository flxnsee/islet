import { trackHitArea } from "./hitArea";
import { Pill } from "./pill";

const island = document.querySelector<HTMLDivElement>("#island");

if (island) {
  const refreshHitArea = trackHitArea(island);
  const pill = new Pill(island, refreshHitArea);
  // Temporary trigger until live activities drive the state.
  island.addEventListener("click", () => pill.toggle());
}
