import { trackHitArea } from "./hitArea";

const island = document.querySelector<HTMLDivElement>("#island");

if (island) {
  island.dataset.state = "collapsed";
  trackHitArea(island);
}
