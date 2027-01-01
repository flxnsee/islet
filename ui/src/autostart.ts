import { invoke, isTauri } from "@tauri-apps/api/core";

/**
 * Whether Islet starts when the user signs in. It is "blocked" when they
 * turned it off in Windows' own settings, which only they can undo there.
 */
export type Autostart = "on" | "off" | "blocked";

/** What the switch needs from Rust. */
export interface AutostartCalls {
  /** The state now, or `null` if this build cannot start at login. */
  read: () => Promise<Autostart | null>;
  /** Turns it on or off, and answers with the state after it. */
  write: (on: boolean) => Promise<Autostart>;
  /** Opens Windows' own list of startup apps. */
  openStartupApps: () => Promise<void>;
}

/**
 * The launch at login switch. A click shows at once, before Windows has
 * taken it, and one that fails goes back. Nothing is remembered here or
 * in the settings file, since Windows' own settings can change it too.
 */
export class AutostartModel {
  private state: Autostart | null = null;
  private writing = false;
  /** How many clicks were sent to Windows. */
  private writes = 0;

  constructor(
    private readonly calls: AutostartCalls,
    private readonly onChange: (state: Autostart | null) => void,
  ) {}

  /** Reads the state again, as after the user was in Windows' settings. */
  async refresh(): Promise<void> {
    if (this.writing) {
      return;
    }
    const writes = this.writes;
    try {
      const state = await this.calls.read();
      // A click in the meantime knows better, even one already taken.
      if (writes === this.writes) {
        this.show(state);
      }
    } catch (err: unknown) {
      console.error("failed to read launch at login", err);
    }
  }

  /** Turns it on or off, or opens the place where the user can. */
  async toggle(): Promise<void> {
    const before = this.state;
    if (before === null || this.writing) {
      return;
    }
    if (before === "blocked") {
      await this.calls.openStartupApps().catch((err: unknown) => {
        console.error("failed to open the startup apps", err);
      });
      return;
    }
    const on = before === "off";
    this.writing = true;
    this.writes++;
    this.show(on ? "on" : "off");
    try {
      this.show(await this.calls.write(on));
    } catch (err: unknown) {
      console.error("failed to change launch at login", err);
      this.show(before);
    } finally {
      this.writing = false;
    }
  }

  private show(state: Autostart | null): void {
    this.state = state;
    this.onChange(state);
  }
}

/** Asks Rust, or just plays along in a normal browser. */
export function autostartCalls(): AutostartCalls {
  if (isTauri()) {
    return {
      read: () => invoke("autostart_state"),
      write: (on) => invoke("set_autostart", { on }),
      openStartupApps: () => invoke("open_startup_apps"),
    };
  }
  let state: Autostart = "off";
  return {
    read: async () => state,
    write: async (on) => (state = on ? "on" : "off"),
    openStartupApps: async () => {},
  };
}
