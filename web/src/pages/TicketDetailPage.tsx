import { useState, type FormEvent } from "react";
import { Link, useParams } from "react-router";
import {
  useAddMessage,
  useCanned,
  useChangeStatus,
  useMe,
  useTicket,
  useUpdateTicket,
  useUsers,
} from "../api/hooks";
import type { Message, SlaClock, Status, TicketDetail, TicketEvent } from "../api/types";
import { PriorityBadge, StatusBadge } from "../components/badges";
import { clockStyle, clockText } from "../lib/sla";
import { ArrowLeftIcon, ClockIcon } from "../components/icons";
import { Button, Card, ErrorNotice, Loading } from "../components/ui";
import {
  clockLabel,
  formatHours,
  formatTarget,
  fullDateTime,
  priorityLabel,
  relative,
  statusLabel,
} from "../lib/format";

type Kind = "reply" | "note" | "customer";

const kindLabels: Record<Kind, string> = {
  reply: "Reply",
  note: "Internal note",
  customer: "Log customer message",
};

function ClockCard({
  title,
  clock,
  target,
  minutesLeft,
}: {
  title: string;
  clock: SlaClock;
  target: number;
  minutesLeft: number | null;
}) {
  return (
    <div
      className={`rounded-lg p-3 ring-1 ring-inset ${clockStyle[clock.state]}`}
      data-testid={`clock-${title}`}
    >
      <div className="flex items-center justify-between gap-2">
        <p className="text-sm font-semibold">{title}</p>
        <span className="text-xs font-semibold uppercase tracking-wide">
          {clockLabel[clock.state]}
        </span>
      </div>
      <p className="mt-1 text-sm tabular">
        {minutesLeft !== null
          ? `${formatHours(minutesLeft)} of business time left`
          : clockText(clock)}
      </p>
      <p className="mt-1 text-xs opacity-80">
        Target {formatTarget(target)}
        {clock.due_at && ` · due ${fullDateTime(clock.due_at)}`}
        {clock.state === "paused" && " · clock stopped while waiting"}
      </p>
    </div>
  );
}

function describeEvent(e: TicketEvent): string {
  const who = e.actor?.name ?? "Deskclock";
  switch (e.kind) {
    case "created":
      return `Ticket created via ${e.to_value ?? "web"}${e.actor ? ` by ${who}` : ""}`;
    case "status_changed":
      return `${who} changed status from ${statusLabel[e.from_value as Status] ?? e.from_value} to ${statusLabel[e.to_value as Status] ?? e.to_value}`;
    case "priority_changed":
      return `${who} changed priority from ${priorityLabel[e.from_value as keyof typeof priorityLabel] ?? e.from_value} to ${priorityLabel[e.to_value as keyof typeof priorityLabel] ?? e.to_value}`;
    case "assigned":
      if (!e.to_value) return `${who} unassigned ${e.from_value ?? "it"}`;
      return e.actor && e.to_value === e.actor.name
        ? `${who} took it`
        : `${who} assigned it to ${e.to_value}`;
    case "subject_changed":
      return `${who} renamed it to “${e.to_value}”`;
  }
}

function MessageBubble({ m, customer }: { m: Message; customer: string }) {
  const fromCustomer = m.author_type === "customer";
  const style = m.internal
    ? "bg-amber-50 ring-amber-200"
    : fromCustomer
      ? "bg-surface ring-line"
      : "bg-brand-50 ring-brand-100";
  return (
    <li className={`rounded-xl p-4 ring-1 ${style}`}>
      <div className="flex flex-wrap items-baseline justify-between gap-2 text-sm">
        <p className="font-semibold">
          {fromCustomer ? customer : (m.author?.name ?? "Former team member")}
          {m.internal && (
            <span className="ml-2 text-xs font-medium text-amber-800">Internal note</span>
          )}
        </p>
        <time
          dateTime={m.created_at}
          title={fullDateTime(m.created_at)}
          className="text-xs text-muted tabular"
        >
          {relative(m.created_at)}
        </time>
      </div>
      <p className="mt-2 whitespace-pre-wrap text-sm leading-relaxed">{m.body}</p>
    </li>
  );
}

function Composer({ detail }: { detail: TicketDetail }) {
  const id = detail.ticket.id;
  const add = useAddMessage(id);
  const canned = useCanned();
  const [kind, setKind] = useState<Kind>("reply");
  const [body, setBody] = useState("");
  const [after, setAfter] = useState<"" | Status>("");

  if (detail.ticket.status === "closed") {
    return (
      <Card className="p-4 text-sm text-muted">
        This ticket is closed. If the customer writes again, open a new ticket.
      </Card>
    );
  }

  const afterOptions = (["pending", "resolved"] as Status[]).filter(
    (s) => s !== detail.ticket.status && detail.allowed_statuses.includes(s),
  );

  const submit = (e: FormEvent) => {
    e.preventDefault();
    add.mutate(
      { kind, body, status: kind !== "customer" && after ? after : undefined },
      {
        onSuccess: () => {
          setBody("");
          setAfter("");
        },
      },
    );
  };

  return (
    <Card>
      <form onSubmit={submit}>
        <div
          role="tablist"
          aria-label="Message type"
          className="flex gap-1 border-b border-line px-2 pt-2"
        >
          {(Object.keys(kindLabels) as Kind[]).map((k) => (
            <button
              key={k}
              type="button"
              role="tab"
              aria-selected={kind === k}
              onClick={() => setKind(k)}
              className={`rounded-t-md px-3 py-2 text-sm font-medium ${
                kind === k ? "border-b-2 border-brand-600 text-ink" : "text-muted hover:text-ink"
              }`}
            >
              {kindLabels[k]}
            </button>
          ))}
        </div>
        <div className="p-3">
          <label htmlFor="composer" className="sr-only">
            {kindLabels[kind]}
          </label>
          <textarea
            id="composer"
            rows={5}
            value={body}
            onChange={(e) => setBody(e.target.value)}
            placeholder={
              kind === "reply"
                ? `Reply to ${detail.ticket.customer.name}…`
                : kind === "note"
                  ? "Only your team will see this."
                  : "Paste or summarise what the customer said (e.g. on a call)."
            }
            className={`block w-full resize-y rounded-lg border-0 p-3 text-sm ring-1 ring-inset focus:ring-2 focus:ring-brand-500 ${
              kind === "note" ? "bg-amber-50 ring-amber-200" : "bg-surface ring-line"
            }`}
          />
          {add.error ? (
            <div className="mt-2">
              <ErrorNotice error={add.error} />
            </div>
          ) : null}
          <div className="mt-3 flex flex-wrap items-center gap-2">
            {kind === "reply" && canned.data && canned.data.length > 0 && (
              <select
                aria-label="Insert canned response"
                value=""
                onChange={(e) => {
                  const picked = canned.data?.find((c) => c.id === e.target.value);
                  if (picked) setBody((b) => (b ? `${b}\n\n${picked.body}` : picked.body));
                }}
                className="rounded-lg border-0 bg-paper py-2 pl-3 pr-8 text-sm ring-1 ring-inset ring-line"
              >
                <option value="">Insert canned response…</option>
                {canned.data.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.title}
                  </option>
                ))}
              </select>
            )}
            <div className="ml-auto flex items-center gap-2">
              {kind !== "customer" && afterOptions.length > 0 && (
                <select
                  aria-label="Status after sending"
                  value={after}
                  onChange={(e) => setAfter(e.target.value as Status | "")}
                  className="rounded-lg border-0 bg-paper py-2 pl-3 pr-8 text-sm ring-1 ring-inset ring-line"
                >
                  <option value="">Keep status</option>
                  {afterOptions.map((s) => (
                    <option key={s} value={s}>
                      and set {statusLabel[s].toLowerCase()}
                    </option>
                  ))}
                </select>
              )}
              <Button type="submit" disabled={!body.trim() || add.isPending}>
                {add.isPending
                  ? "Sending…"
                  : kind === "reply"
                    ? "Send reply"
                    : kind === "note"
                      ? "Add note"
                      : "Log message"}
              </Button>
            </div>
          </div>
        </div>
      </form>
    </Card>
  );
}

function Sidebar({ detail }: { detail: TicketDetail }) {
  const { ticket, policy, minutes_left } = detail;
  const { data: me } = useMe();
  const users = useUsers();
  const update = useUpdateTicket(ticket.id);
  const status = useChangeStatus(ticket.id);
  const closed = ticket.status === "closed";
  const active = users.data?.filter((u) => u.active) ?? [];

  return (
    <aside className="space-y-4">
      <Card className="space-y-3 p-4">
        <h2 className="flex items-center gap-2 text-sm font-semibold">
          <ClockIcon /> SLA
        </h2>
        <ClockCard
          title="First response"
          clock={ticket.first_response}
          target={policy.first_response_minutes}
          minutesLeft={minutes_left.first_response}
        />
        <ClockCard
          title="Resolution"
          clock={ticket.resolution}
          target={policy.resolution_minutes}
          minutesLeft={minutes_left.resolution}
        />
        <p className="text-xs text-muted">
          {policy.business_hours_only
            ? "Counted in business hours."
            : "Counted around the clock (24/7)."}
        </p>
      </Card>

      <Card className="space-y-4 p-4">
        <div>
          <p className="text-xs font-medium uppercase tracking-wide text-muted">Status</p>
          <div className="mt-2 flex flex-wrap items-center gap-2">
            <StatusBadge status={ticket.status} />
            {detail.allowed_statuses.map((s) => (
              <Button
                key={s}
                variant="secondary"
                className="px-2.5 py-1 text-xs"
                disabled={status.isPending}
                onClick={() => status.mutate(s)}
              >
                {s === "open" && ticket.status === "resolved"
                  ? "Reopen"
                  : `Mark ${statusLabel[s].toLowerCase()}`}
              </Button>
            ))}
          </div>
          {status.error ? (
            <div className="mt-2">
              <ErrorNotice error={status.error} />
            </div>
          ) : null}
        </div>
        <div>
          <label
            htmlFor="priority"
            className="text-xs font-medium uppercase tracking-wide text-muted"
          >
            Priority
          </label>
          <select
            id="priority"
            disabled={closed || update.isPending}
            value={ticket.priority}
            onChange={(e) => update.mutate({ priority: e.target.value as typeof ticket.priority })}
            className="mt-1 block w-full rounded-lg border-0 bg-paper py-2 pl-3 pr-8 text-sm ring-1 ring-inset ring-line"
          >
            {(["urgent", "high", "normal", "low"] as const).map((p) => (
              <option key={p} value={p}>
                {priorityLabel[p]}
              </option>
            ))}
          </select>
        </div>
        <div>
          <label
            htmlFor="assignee"
            className="text-xs font-medium uppercase tracking-wide text-muted"
          >
            Assignee
          </label>
          <select
            id="assignee"
            disabled={closed || update.isPending}
            value={ticket.assignee?.id ?? ""}
            onChange={(e) => update.mutate({ assignee_id: e.target.value || null })}
            className="mt-1 block w-full rounded-lg border-0 bg-paper py-2 pl-3 pr-8 text-sm ring-1 ring-inset ring-line"
          >
            <option value="">Unassigned</option>
            {active.map((u) => (
              <option key={u.id} value={u.id}>
                {u.name}
                {u.id === me?.id ? " (you)" : ""}
              </option>
            ))}
          </select>
          {!ticket.assignee && me && !closed && (
            <button
              type="button"
              onClick={() => update.mutate({ assignee_id: me.id })}
              className="mt-1.5 text-xs font-medium text-brand-600 hover:underline"
            >
              Assign to me
            </button>
          )}
        </div>
        {update.error ? <ErrorNotice error={update.error} /> : null}
      </Card>

      <Card className="p-4">
        <p className="text-xs font-medium uppercase tracking-wide text-muted">Customer</p>
        <Link
          to={`/customers/${ticket.customer.id}`}
          className="mt-1 block font-medium hover:text-brand-600"
        >
          {ticket.customer.name}
        </Link>
        <p className="text-sm text-muted">{ticket.customer.email}</p>
        {ticket.customer.company && <p className="text-sm text-muted">{ticket.customer.company}</p>}
        <dl className="mt-3 space-y-1 text-xs text-muted">
          <div className="flex justify-between gap-2">
            <dt>Channel</dt>
            <dd className="capitalize text-ink">{ticket.channel}</dd>
          </div>
          <div className="flex justify-between gap-2">
            <dt>Created</dt>
            <dd className="text-ink">{fullDateTime(ticket.created_at)}</dd>
          </div>
        </dl>
      </Card>
    </aside>
  );
}

export function TicketDetailPage() {
  const id = Number(useParams().id);
  const { data, isPending, error } = useTicket(id);
  if (isPending) return <Loading />;
  if (error || !data) return <ErrorNotice error={error} />;
  const { ticket } = data;

  type Item = { at: string; seq: number; message?: Message; event?: TicketEvent };
  const items: Item[] = [
    ...data.messages.map((m, i) => ({ at: m.created_at, seq: i * 2, message: m })),
    ...data.events
      .filter((e) => e.kind !== "created")
      .map((e, i) => ({ at: e.created_at, seq: i * 2 + 1, event: e })),
  ].sort((a, b) => a.at.localeCompare(b.at) || a.seq - b.seq);

  return (
    <>
      <Link
        to="/tickets"
        className="inline-flex items-center gap-1.5 text-sm text-muted hover:text-ink"
      >
        <ArrowLeftIcon /> Tickets
      </Link>
      <header className="mb-6 mt-3">
        <h1 className="text-2xl font-semibold tracking-tight">
          <span className="mr-2 text-muted tabular">#{ticket.id}</span>
          {ticket.subject}
        </h1>
        <div className="mt-2 flex flex-wrap items-center gap-3 text-sm text-muted">
          <StatusBadge status={ticket.status} />
          <PriorityBadge priority={ticket.priority} />
          <span>
            from {ticket.customer.name} · {relative(ticket.created_at)}
          </span>
        </div>
      </header>
      <div className="grid gap-6 lg:grid-cols-[1fr_20rem]">
        <div className="min-w-0 space-y-4">
          <ol className="space-y-3" aria-label="Conversation">
            {items.map((item) =>
              item.message ? (
                <MessageBubble
                  key={item.message.id}
                  m={item.message}
                  customer={ticket.customer.name}
                />
              ) : item.event ? (
                <li key={item.event.id} className="flex items-center gap-2 px-2 text-xs text-muted">
                  <span className="h-px flex-1 bg-line" aria-hidden="true" />
                  <span>
                    {describeEvent(item.event)} · {relative(item.event.created_at)}
                  </span>
                  <span className="h-px flex-1 bg-line" aria-hidden="true" />
                </li>
              ) : null,
            )}
          </ol>
          <Composer detail={data} />
        </div>
        <Sidebar detail={data} />
      </div>
    </>
  );
}
