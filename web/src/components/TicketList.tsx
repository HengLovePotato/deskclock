import { Link } from "react-router";
import type { Ticket } from "../api/types";
import { PriorityBadge, SlaPill, StatusBadge } from "./badges";
import { primaryClock } from "../lib/sla";
import { relative } from "../lib/format";

/** Tickets as a table on wide screens and as stacked cards on phones. */
export function TicketList({ tickets, now = new Date() }: { tickets: Ticket[]; now?: Date }) {
  return (
    <>
      <table className="hidden w-full text-sm md:table">
        <thead>
          <tr className="border-b border-line text-left text-xs font-medium uppercase tracking-wide text-muted">
            <th className="px-4 py-2.5 font-medium">Ticket</th>
            <th className="px-3 py-2.5 font-medium">Customer</th>
            <th className="px-3 py-2.5 font-medium">Status</th>
            <th className="px-3 py-2.5 font-medium">Priority</th>
            <th className="px-3 py-2.5 font-medium">SLA</th>
            <th className="px-3 py-2.5 font-medium">Assignee</th>
            <th className="px-4 py-2.5 text-right font-medium">Updated</th>
          </tr>
        </thead>
        <tbody>
          {tickets.map((t) => {
            const { label, clock } = primaryClock(t);
            return (
              <tr key={t.id} className="border-b border-line last:border-0 hover:bg-stone-50">
                <td className="max-w-80 px-4 py-3">
                  <Link to={`/tickets/${t.id}`} className="font-medium hover:text-brand-600">
                    <span className="mr-1.5 text-muted tabular">#{t.id}</span>
                    {t.subject}
                  </Link>
                </td>
                <td className="whitespace-nowrap px-3 py-3 text-muted">{t.customer.name}</td>
                <td className="px-3 py-3">
                  <StatusBadge status={t.status} />
                </td>
                <td className="px-3 py-3">
                  <PriorityBadge priority={t.priority} />
                </td>
                <td className="px-3 py-3">
                  <SlaPill clock={clock} label={label} now={now} />
                </td>
                <td className="whitespace-nowrap px-3 py-3 text-muted">
                  {t.assignee?.name ?? "—"}
                </td>
                <td className="whitespace-nowrap px-4 py-3 text-right text-muted tabular">
                  {relative(t.updated_at, now)}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <ul className="divide-y divide-line md:hidden">
        {tickets.map((t) => {
          const { label, clock } = primaryClock(t);
          return (
            <li key={t.id}>
              <Link to={`/tickets/${t.id}`} className="block px-4 py-3 active:bg-stone-50">
                <div className="flex items-start justify-between gap-3">
                  <p className="font-medium leading-snug">
                    <span className="mr-1 text-muted tabular">#{t.id}</span>
                    {t.subject}
                  </p>
                  <StatusBadge status={t.status} />
                </div>
                <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1.5 text-xs text-muted">
                  <span>{t.customer.name}</span>
                  <PriorityBadge priority={t.priority} />
                  <SlaPill clock={clock} label={label} now={now} />
                </div>
              </Link>
            </li>
          );
        })}
      </ul>
    </>
  );
}
