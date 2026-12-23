import { describe, expect, it } from "vitest";
import { formatHours, formatMinutes, formatTarget, percent, relative } from "./format";

describe("formatMinutes", () => {
  it.each([
    [0, "0m"],
    [45, "45m"],
    [60, "1h"],
    [95, "1h 35m"],
    [1440, "1d"],
    [1500, "1d 1h"],
    [-5, "0m"],
  ])("%i → %s", (input, expected) => {
    expect(formatMinutes(input)).toBe(expected);
  });
});

describe("formatTarget", () => {
  it("keeps business-hour targets in hours", () => {
    expect(formatTarget(480)).toBe("8h");
    expect(formatTarget(2400)).toBe("40h");
    expect(formatTarget(90)).toBe("1h 30m");
  });
});

describe("relative", () => {
  const now = new Date("2026-12-24T10:00:00Z");
  it("describes future and past instants", () => {
    expect(relative("2026-12-24T12:05:00Z", now)).toBe("in 2h 5m");
    expect(relative("2026-12-24T07:00:00Z", now)).toBe("3h ago");
    expect(relative("2026-12-24T10:00:20Z", now)).toBe("now");
  });
});

describe("percent", () => {
  it("rounds and handles empty totals", () => {
    expect(percent(2, 3)).toBe("67%");
    expect(percent(0, 0)).toBe("—");
  });
});

describe("formatHours", () => {
  it("never rolls business time into days", () => {
    expect(formatHours(1500)).toBe("25h");
    expect(formatHours(245)).toBe("4h 5m");
    expect(formatHours(20)).toBe("20m");
  });
});
