import type { Priority, SlaClock, Status } from "../api/types";
import { clockLabel, priorityLabel, statusLabel } from "../lib/format";
import { clockStyle, clockText } from "../lib/sla";

const statusStyle: Record<Status, string> = {
  new: "bg-brand-100 text-brand-700",
  open: "bg-sky-100 text-sky-800",
  pending: "bg-stone-200 text-stone-700",
  resolved: "bg-emerald-100 text-emerald-800",
  closed: "bg-stone-100 text-stone-500",
};

export function StatusBadge({ status }: { status: Status }) {
  return (
    <span
      className={`inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium ${statusStyle[status]}`}
    >
      {statusLabel[status]}
    </span>
  );
}

const priorityDot: Record<Priority, string> = {
  urgent: "bg-red-600",
  high: "bg-orange-500",
  normal: "bg-sky-500",
  low: "bg-stone-400",
};

export function PriorityBadge({ priority }: { priority: Priority }) {
  return (
    <span className="inline-flex items-center gap-1.5 text-xs font-medium text-ink">
      <span className={`size-2 rounded-full ${priorityDot[priority]}`} aria-hidden="true" />
      {priorityLabel[priority]}
    </span>
  );
}

export function SlaPill({ clock, label, now }: { clock: SlaClock; label?: string; now?: Date }) {
  return (
    <span
      className={`inline-flex items-center gap-1 whitespace-nowrap rounded-md px-1.5 py-0.5 text-xs font-medium ring-1 ring-inset tabular ${clockStyle[clock.state]}`}
      title={`${label ? `${label}: ` : ""}${clockLabel[clock.state]}`}
    >
      {label && <span className="opacity-70">{label}</span>}
      {clockText(clock, now)}
    </span>
  );
}
