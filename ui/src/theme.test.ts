import { describe, expect, it } from "vitest";
import { type Activity, activeReactions } from "./theme";

const active = (...activities: Activity[]): Set<Activity> => new Set(activities);

describe("activeReactions", () => {
  const reactions = { mediaPlaying: "twinkle", charging: "glow" };

  it("turns on the reactions of the activities going on", () => {
    expect(activeReactions(reactions, active())).toEqual([]);
    expect(activeReactions(reactions, active("mediaPlaying"))).toEqual(["twinkle"]);
    expect(activeReactions(reactions, active("charging", "mediaPlaying"))).toEqual(["twinkle", "glow"]);
  });

  it("skips activities the theme does not react to", () => {
    expect(activeReactions(reactions, active("timerRunning"))).toEqual([]);
    expect(activeReactions({}, active("mediaPlaying", "charging"))).toEqual([]);
  });

  it("lists a reaction shared by two activities once", () => {
    const shared = { mediaPlaying: "busy", timerRunning: "busy" };
    expect(activeReactions(shared, active("mediaPlaying", "timerRunning"))).toEqual(["busy"]);
  });
});
