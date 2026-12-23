// Presentation rules for SLA clocks, shared by badges and the ticket page.

import type { ClockState, SlaClock } from "../api/types";
import { clockLabel, formatHours, relative } from "./format";

export const clockStyle: Record<ClockState, string> = {
  on_track: "bg-emerald-50 text-emerald-800 ring-emerald-200",
  at_risk: "bg-amber-50 text-amber-800 ring-amber-300",
  breached: "bg-red-50 text-red-700 ring-red-300",
  paused: "bg-stone-100 text-stone-600 ring-stone-200",
  met: "bg-emerald-50 text-emerald-700 ring-emerald-100",
  missed: "bg-red-50 text-red-700 ring-red-100",
};

/** One line describing a clock, e.g. "due in 2h 5m", "overdue 3h", "met in 25m". */
export function clockText(clock: SlaClock, now: Date = new Date()): string {
  switch (clock.state) {
    case "on_track":
    case "at_risk":
      return clock.due_at ? `due ${relative(clock.due_at, now)}` : clockLabel[clock.state];
    case "breached":
      return clock.due_at
        ? `overdue ${relative(clock.due_at, now).replace(" ago", "")}`
        : "Breached";
    case "paused":
      return "paused";
    case "met":
      if (clock.minutes_used === 0) return "met before opening hours";
      return clock.minutes_used !== null ? `met in ${formatHours(clock.minutes_used)}` : "met";
    case "missed":
      return clock.minutes_used !== null
        ? `missed, took ${formatHours(clock.minutes_used)}`
        : "missed";
  }
}

/** The clock that matters most right now: an unfinished first response, else resolution. */
export function primaryClock(t: { first_response: SlaClock; resolution: SlaClock }): {
  label: string;
  clock: SlaClock;
} {
  const fr = t.first_response;
  if (!["met", "missed"].includes(fr.state)) return { label: "Reply", clock: fr };
  return { label: "Resolve", clock: t.resolution };
}
