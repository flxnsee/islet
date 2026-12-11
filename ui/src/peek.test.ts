import { describe, expect, it } from "vitest";
import { peekWords } from "./peek";
import type { Notification } from "./system";

const note = (title: string, text: string): Notification => ({
  id: 1,
  appName: "Mail",
  title,
  text,
  image: null,
});

describe("peekWords", () => {
  it("shows the title and the first line of the text", () => {
    expect(peekWords(note("Olena", "Are we still on?\nAt seven"))).toEqual({
      title: "Olena",
      text: "Are we still on?",
    });
  });

  it("falls back to the app's name and leaves out what repeats", () => {
    expect(peekWords(note(" ", ""))).toEqual({ title: "Mail", text: "" });
    expect(peekWords(note("Done", "Done"))).toEqual({ title: "Done", text: "" });
  });
});
