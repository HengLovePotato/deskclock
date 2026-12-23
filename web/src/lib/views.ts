// The ticket queues shown as tabs, and the filters behind each.

import type { TicketQuery } from "../api/hooks";

export const views = {
  open: { label: "All open", query: {} },
  mine: { label: "Mine", query: { assignee: "me", status: "new,open,pending" } },
  unassigned: {
    label: "Unassigned",
    query: { assignee: "unassigned", status: "new,open,pending" },
  },
  at_risk: { label: "At risk", query: { sla: "at_risk" } },
  breached: { label: "Breached", query: { sla: "breached" } },
  pending: { label: "Pending", query: { status: "pending" } },
  resolved: { label: "Resolved", query: { status: "resolved" } },
  closed: { label: "Closed", query: { status: "closed" } },
} satisfies Record<string, { label: string; query: TicketQuery }>;

export type ViewKey = keyof typeof views;
