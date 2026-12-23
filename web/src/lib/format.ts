// Formatting helpers for durations, deadlines and labels.

import type { ClockState, Priority, Status } from "../api/types";

/** 95 → "1h 35m", 1500 → "1d 1h" (days of 24h), 0 → "0m". */
export function formatMinutes(total: number): string {
  const m = Math.max(0, Math.round(total));
  const days = Math.floor(m / 1440);
  const hours = Math.floor((m % 1440) / 60);
  const mins = m % 60;
  if (days > 0) return hours > 0 ? `${days}d ${hours}h` : `${days}d`;
  if (hours > 0) return mins > 0 ? `${hours}h ${mins}m` : `${hours}h`;
  return `${mins}m`;
}

/** Business-time durations never roll into days (a "day" isn't 24 business hours): 1500 → "25h". */
export function formatHours(total: number): string {
  const m = Math.max(0, Math.round(total));
  const hours = Math.floor(m / 60);
  const mins = m % 60;
  if (hours === 0) return `${mins}m`;
  return mins > 0 ? `${hours}h ${mins}m` : `${hours}h`;
}

/** A policy target in words: 480 → "8h", 2400 → "40h" (business hours read better unrolled). */
export function formatTarget(minutes: number): string {
  if (minutes % 60 === 0) return `${minutes / 60}h`;
  return formatMinutes(minutes);
}

/** Wall-clock distance between two instants, signed: "in 2h 5m" or "3h ago". */
export function relative(iso: string, now: Date = new Date()): string {
  const diff = Math.round((new Date(iso).getTime() - now.getTime()) / 60_000);
  if (Math.abs(diff) < 1) return "now";
  return diff > 0 ? `in ${formatMinutes(diff)}` : `${formatMinutes(-diff)} ago`;
}

/** "14:30" today, "Thu 10:00" this week, "28 Dec 10:00" otherwise. */
export function shortDateTime(iso: string, now: Date = new Date()): string {
  const d = new Date(iso);
  const time = d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  const sameDay = d.toDateString() === now.toDateString();
  if (sameDay) return time;
  const days = Math.abs(d.getTime() - now.getTime()) / 86_400_000;
  if (days < 6) return `${d.toLocaleDateString(undefined, { weekday: "short" })} ${time}`;
  return `${d.toLocaleDateString(undefined, { day: "numeric", month: "short" })} ${time}`;
}

export function fullDateTime(iso: string): string {
  return new Date(iso).toLocaleString(undefined, {
    weekday: "short",
    day: "numeric",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export const statusLabel: Record<Status, string> = {
  new: "New",
  open: "Open",
  pending: "Pending",
  resolved: "Resolved",
  closed: "Closed",
};

export const priorityLabel: Record<Priority, string> = {
  urgent: "Urgent",
  high: "High",
  normal: "Normal",
  low: "Low",
};

export const clockLabel: Record<ClockState, string> = {
  on_track: "On track",
  at_risk: "At risk",
  breached: "Breached",
  paused: "Paused",
  met: "Met",
  missed: "Missed",
};

/** Percentage with no decimals, or an em dash when there is nothing to measure. */
export function percent(part: number, whole: number): string {
  if (whole === 0) return "—";
  return `${Math.round((part / whole) * 100)}%`;
}

export const weekdays = [
  "Monday",
  "Tuesday",
  "Wednesday",
  "Thursday",
  "Friday",
  "Saturday",
  "Sunday",
];
