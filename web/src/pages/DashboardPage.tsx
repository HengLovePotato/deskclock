import { Link } from "react-router";
import { useDashboard, useMe } from "../api/hooks";
import type { Ticket } from "../api/types";
import { TicketList } from "../components/TicketList";
import { Card, EmptyState, ErrorNotice, Loading, PageHeader, Stat } from "../components/ui";
import { percent } from "../lib/format";

function Section({
  title,
  to,
  tickets,
  empty,
}: {
  title: string;
  to: string;
  tickets: Ticket[];
  empty: string;
}) {
  return (
    <Card>
      <div className="flex items-center justify-between border-b border-line px-4 py-3">
        <h2 className="font-semibold">{title}</h2>
        <Link to={to} className="text-sm font-medium text-brand-600 hover:underline">
          View all
        </Link>
      </div>
      {tickets.length ? <TicketList tickets={tickets} /> : <EmptyState title={empty} />}
    </Card>
  );
}

export function DashboardPage() {
  const { data: me } = useMe();
  const { data, isPending, error } = useDashboard();
  if (isPending) return <Loading />;
  if (error || !data) return <ErrorNotice error={error} />;
  const c = data.compliance_30d;

  return (
    <>
      <PageHeader
        title={`Hello, ${me?.name.split(" ")[0] ?? "there"}`}
        subtitle="Here's what needs attention right now."
      />
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <Link to="/tickets?view=breached">
          <Stat
            label="Breached"
            value={data.breached}
            tone={data.breached ? "bad" : "default"}
            hint="past an SLA deadline"
          />
        </Link>
        <Link to="/tickets?view=at_risk">
          <Stat
            label="At risk"
            value={data.at_risk}
            tone={data.at_risk ? "warn" : "default"}
            hint="deadline close"
          />
        </Link>
        <Link to="/tickets?view=mine">
          <Stat label="Mine" value={data.mine} hint="assigned to you, unfinished" />
        </Link>
        <Link to="/tickets?view=unassigned">
          <Stat label="Unassigned" value={data.unassigned} hint="waiting for an owner" />
        </Link>
      </div>

      <div className="mt-3 grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <Stat
          label="First reply on time"
          value={percent(c.first_response_met, c.first_response_total)}
          tone="good"
          hint={`${c.first_response_met} of ${c.first_response_total}, last 30 days`}
        />
        <Stat
          label="Resolved on time"
          value={percent(c.resolution_met, c.resolution_total)}
          tone="good"
          hint={`${c.resolution_met} of ${c.resolution_total}, last 30 days`}
        />
        <div className="rounded-xl bg-surface p-4 ring-1 ring-line sm:col-span-2">
          <p className="text-xs font-medium uppercase tracking-wide text-muted">Queue</p>
          <dl className="mt-2 grid grid-cols-4 gap-2 text-center">
            {(["new", "open", "pending", "resolved"] as const).map((s) => (
              <div key={s}>
                <dt className="text-xs capitalize text-muted">{s}</dt>
                <dd className="text-2xl font-semibold tabular">{data.counts[s]}</dd>
              </div>
            ))}
          </dl>
        </div>
      </div>

      <div className="mt-8 space-y-6">
        <Section
          title="Breached"
          to="/tickets?view=breached"
          tickets={data.breached_tickets}
          empty="Nothing is past its deadline."
        />
        <Section
          title="At risk"
          to="/tickets?view=at_risk"
          tickets={data.at_risk_tickets}
          empty="No deadlines are close."
        />
        <Section
          title="My queue"
          to="/tickets?view=mine"
          tickets={data.my_queue}
          empty="Nothing assigned to you."
        />
      </div>
    </>
  );
}
