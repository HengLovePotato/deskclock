import { describe, expect, it } from "vitest";
import { clock } from "../test/fixtures";
import { clockText, primaryClock } from "./sla";

const now = new Date("2026-12-24T10:00:00Z");

describe("clockText", () => {
  it("counts down running clocks", () => {
    expect(clockText(clock({ due_at: "2026-12-24T11:30:00Z" }), now)).toBe("due in 1h 30m");
    expect(clockText(clock({ state: "at_risk", due_at: "2026-12-24T10:20:00Z" }), now)).toBe(
      "due in 20m",
    );
  });

  it("shows how far past the deadline a breached clock is", () => {
    expect(clockText(clock({ state: "breached", due_at: "2026-12-24T07:00:00Z" }), now)).toBe(
      "overdue 3h",
    );
  });

  it("describes paused and finished clocks", () => {
    expect(clockText(clock({ state: "paused", due_at: null }), now)).toBe("paused");
    expect(clockText(clock({ state: "met", minutes_used: 25 }), now)).toBe("met in 25m");
    expect(clockText(clock({ state: "met", minutes_used: 0 }), now)).toBe(
      "met before opening hours",
    );
    expect(clockText(clock({ state: "missed", minutes_used: 540 }), now)).toBe("missed, took 9h");
  });
});

describe("primaryClock", () => {
  it("prefers an unfinished first response", () => {
    const fr = clock({ state: "at_risk" });
    expect(primaryClock({ first_response: fr, resolution: clock() })).toEqual({
      label: "Reply",
      clock: fr,
    });
  });

  it("falls back to resolution once the first reply is done", () => {
    const res = clock({ state: "breached" });
    expect(primaryClock({ first_response: clock({ state: "met" }), resolution: res }).label).toBe(
      "Resolve",
    );
  });
});
