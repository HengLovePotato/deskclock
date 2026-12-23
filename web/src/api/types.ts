// Mirrors the API's JSON shapes (see docs/openapi.yaml).

export type Role = "admin" | "agent";
export type Status = "new" | "open" | "pending" | "resolved" | "closed";
export type Priority = "low" | "normal" | "high" | "urgent";
export type Channel = "web" | "email" | "phone";
export type ClockState = "on_track" | "at_risk" | "breached" | "paused" | "met" | "missed";

export interface CurrentUser {
  id: string;
  email: string;
  name: string;
  role: Role;
}

export interface UserRef {
  id: string;
  name: string;
}

export interface CustomerRef {
  id: string;
  name: string;
  email: string;
  company: string | null;
}

export interface SlaClock {
  state: ClockState;
  due_at: string | null;
  at_risk_at: string | null;
  completed_at: string | null;
  minutes_used: number | null;
}

export interface Ticket {
  id: number;
  subject: string;
  status: Status;
  priority: Priority;
  channel: Channel;
  customer: CustomerRef;
  assignee: UserRef | null;
  created_at: string;
  updated_at: string;
  resolved_at: string | null;
  closed_at: string | null;
  first_response: SlaClock;
  resolution: SlaClock;
}

export interface Message {
  id: string;
  author_type: "agent" | "customer";
  author: UserRef | null;
  internal: boolean;
  body: string;
  created_at: string;
}

export interface TicketEvent {
  id: string;
  kind: "created" | "status_changed" | "priority_changed" | "assigned" | "subject_changed";
  actor: UserRef | null;
  from_value: string | null;
  to_value: string | null;
  created_at: string;
}

export interface SlaPolicy {
  priority: Priority;
  first_response_minutes: number;
  resolution_minutes: number;
  business_hours_only: boolean;
}

export interface TicketDetail {
  ticket: Ticket;
  messages: Message[];
  events: TicketEvent[];
  allowed_statuses: Status[];
  policy: SlaPolicy;
  minutes_left: { first_response: number | null; resolution: number | null };
}

export interface TicketPage {
  items: Ticket[];
  total: number;
  page: number;
  per_page: number;
}

export interface Customer {
  id: string;
  name: string;
  email: string;
  company: string | null;
  notes: string;
  created_at: string;
  open_tickets: number;
  total_tickets: number;
}

export interface User {
  id: string;
  email: string;
  name: string;
  role: Role;
  active: boolean;
  created_at: string;
  open_tickets: number;
}

export interface Compliance {
  first_response_met: number;
  first_response_total: number;
  resolution_met: number;
  resolution_total: number;
}

export interface Dashboard {
  counts: { new: number; open: number; pending: number; resolved: number };
  mine: number;
  unassigned: number;
  at_risk: number;
  breached: number;
  breached_tickets: Ticket[];
  at_risk_tickets: Ticket[];
  my_queue: Ticket[];
  compliance_30d: Compliance;
}

export interface SlaReport {
  days: number;
  timezone: string;
  summary: Compliance & {
    median_first_response_minutes: number | null;
    median_resolution_minutes: number | null;
  };
  by_priority: (Compliance & { priority: Priority })[];
  by_agent: {
    agent: UserRef | null;
    resolved: number;
    resolution_met: number;
    median_resolution_minutes: number | null;
  }[];
  daily: { day: string; created: number; resolved: number }[];
}

export interface WorkspaceSettings {
  name: string;
  timezone: string;
  at_risk_percent: number;
  auto_close_days: number;
}

export interface BusinessDay {
  weekday: number;
  opens: string | null;
  closes: string | null;
}

export interface Holiday {
  id: string;
  day: string;
  name: string;
}

export interface CannedResponse {
  id: string;
  title: string;
  body: string;
  created_by: string | null;
  created_by_name: string | null;
  updated_at: string;
}
