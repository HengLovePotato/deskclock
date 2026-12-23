import type { CurrentUser, SlaClock, Ticket, TicketDetail } from "../api/types";

export const maya: CurrentUser = {
  id: "u-maya",
  email: "maya@deskclock.test",
  name: "Maya Rahman",
  role: "admin",
};

export const clock = (over: Partial<SlaClock> = {}): SlaClock => ({
  state: "on_track",
  due_at: "2026-12-24T12:00:00Z",
  at_risk_at: "2026-12-24T11:00:00Z",
  completed_at: null,
  minutes_used: null,
  ...over,
});

export const ticket = (over: Partial<Ticket> = {}): Ticket => ({
  id: 1042,
  subject: "Grinder arrived with a cracked hopper",
  status: "open",
  priority: "high",
  channel: "email",
  customer: { id: "c-1", name: "Nurul Huda", email: "nurul@example.com", company: null },
  assignee: { id: "u-maya", name: "Maya Rahman" },
  created_at: "2026-12-24T08:00:00Z",
  updated_at: "2026-12-24T09:00:00Z",
  resolved_at: null,
  closed_at: null,
  first_response: clock({ state: "met", completed_at: "2026-12-24T08:20:00Z", minutes_used: 20 }),
  resolution: clock(),
  ...over,
});

export const detail = (over: Partial<TicketDetail> = {}): TicketDetail => ({
  ticket: ticket(),
  messages: [
    {
      id: "m1",
      author_type: "customer",
      author: null,
      internal: false,
      body: "The hopper has a crack down the side.",
      created_at: "2026-12-24T08:00:00Z",
    },
  ],
  events: [],
  allowed_statuses: ["pending", "resolved"],
  policy: {
    priority: "high",
    first_response_minutes: 120,
    resolution_minutes: 960,
    business_hours_only: true,
  },
  minutes_left: { first_response: null, resolution: 245 },
  ...over,
});
