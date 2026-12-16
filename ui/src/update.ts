import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { element } from "./dom";
import { icon } from "./icons";

/** Where Islet stands with updates, as `UpdateState` in `islet-core`. */
export type UpdateState =
  | { kind: "unknown" }
  | { kind: "checking" }
  | { kind: "upToDate" }
  | { kind: "available"; version: string }
  | { kind: "downloading"; version: string; percent: number | null }
  | { kind: "installing"; version: string }
  | { kind: "failed"; version: string | null; error: string };

/** What Rust sends, as an `update-changed` event or from `update_state`. */
export interface UpdatePayload {
  revision: number;
  /** The version running now. */
  current: string;
  /**
   * Whether this copy is portable. Its updates are downloaded by hand:
   * "install" opens the release page with the new `.zip`.
   */
  portable: boolean;
  state: UpdateState;
}

export const NO_UPDATE: UpdatePayload = {
  revision: -1,
  current: "",
  portable: false,
  state: { kind: "unknown" },
};

/** The newer payload of the two; the first reply can race the first events. */
export function applyUpdatePayload(state: UpdatePayload, payload: UpdatePayload): UpdatePayload {
  return payload.revision > state.revision ? payload : state;
}

/** What a click on the update button does. */
export type UpdateCommand = "install" | "check";

/** How the update button looks, and what a click on it does. */
export interface UpdateButton {
  label: string;
  /** Turned off while a check, download or install is under way. */
  busy: boolean;
  command: UpdateCommand;
}

/** The newer version that can be installed, if any. */
function installable(state: UpdateState): string | null {
  if (state.kind === "available") {
    return state.version;
  }
  return state.kind === "failed" ? state.version : null;
}

function downloading(percent: number | null): string {
  return percent === null ? "Downloading…" : `Downloading ${percent}%`;
}

/**
 * The button the island's clock offers, or `null` while there is nothing
 * to install. The island stays quiet about checks.
 */
export function islandButton({ state, portable }: UpdatePayload): UpdateButton | null {
  switch (state.kind) {
    case "available": {
      const label = portable ? `Download ${state.version}` : `Update to ${state.version}`;
      return { label, busy: false, command: "install" };
    }
    case "downloading":
      return { label: downloading(state.percent), busy: true, command: "install" };
    case "installing":
      return { label: "Starting the installer…", busy: true, command: "install" };
    case "failed":
      return state.version === null
        ? null
        : { label: "Try the update again", busy: false, command: "install" };
    default:
      return null;
  }
}

/** How long "Islet X is out" stays in the line, in milliseconds. */
export const UPDATE_NOTICE_DURATION = 12_000;

interface UpdateNotice {
  version: string;
  action: string;
}

/** Remember only releases the user had a chance to see this session. */
export class UpdateNotices {
  private readonly announced = new Set<string>();
  private pending: string | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;

  /** Start counting only after the first frame. An intervening popup
   * must not silently consume the release. */
  displayed(): void {
    if (this.pending !== null) {
      clearTimeout(this.timer);
      this.timer = setTimeout(() => this.acknowledge(), 1000);
    }
  }

  acknowledge(): void {
    if (this.pending !== null) this.announced.add(this.pending);
    this.interrupt();
  }

  interrupt(): void {
    clearTimeout(this.timer);
    this.pending = null;
  }

  next({ state, portable }: UpdatePayload, canShow: boolean): UpdateNotice | null {
    if (
      !canShow ||
      state.kind !== "available" ||
      this.pending === state.version ||
      this.announced.has(state.version)
    ) {
      return null;
    }
    this.interrupt();
    this.pending = state.version;
    return { version: state.version, action: portable ? "Download" : "Update now" };
  }
}

/** The face of the "Islet X is out" popup; a click on it gets the update. */
export function updateFace({ version, action }: UpdateNotice): HTMLElement {
  const face = element("div", "pop-face opens");
  face.innerHTML = icon("download");
  element("b", "", face).textContent = `Islet ${version} is out`;
  element("span", "", face).textContent = action;
  return face;
}

/** What the settings window says about updates. */
export interface UpdateLine {
  text: string;
  button: UpdateButton;
}

export function settingsLine({ current, portable, state }: UpdatePayload): UpdateLine {
  const check = (label: string): UpdateButton => ({ label, busy: false, command: "check" });
  const install = (label: string): UpdateButton => ({ label, busy: false, command: "install" });
  const busy = (label: string): UpdateButton => ({ label, busy: true, command: "check" });
  switch (state.kind) {
    case "unknown":
      return { text: `Islet ${current}`, button: check("Check now") };
    case "checking":
      return { text: `Islet ${current}`, button: busy("Checking…") };
    case "upToDate":
      return { text: `Islet ${current} is the newest`, button: check("Check again") };
    case "available":
      return {
        text: `Islet ${state.version} is out`,
        button: install(portable ? "Download" : "Update"),
      };
    case "downloading":
      return { text: `Getting Islet ${state.version}`, button: busy(downloading(state.percent)) };
    case "installing":
      return { text: `Getting Islet ${state.version}`, button: busy("Installing…") };
    case "failed": {
      const version = installable(state);
      return version === null
        ? { text: "Could not look for updates", button: check("Try again") }
        : { text: `Could not update to ${version}`, button: install("Try again") };
    }
  }
}

/** Calls `onPayload` with where Islet stands now and whenever it changes. */
export async function watchUpdate(onPayload: (payload: UpdatePayload) => void): Promise<void> {
  if (!isTauri()) {
    return;
  }
  // Listen first so no change between the two calls is lost.
  await listen<UpdatePayload>("update-changed", (event) => onPayload(event.payload));
  onPayload(await invoke<UpdatePayload>("update_state"));
}

/**
 * Looks for a newer version, or installs it. Installing quits Islet, and
 * the installer starts it again; a portable copy opens the release page.
 */
export function runUpdate(command: UpdateCommand): void {
  if (!isTauri()) {
    return;
  }
  const call = command === "install" ? "install_update" : "check_for_update";
  invoke(call).catch((err: unknown) => {
    console.error(`${call} failed`, err);
  });
}
