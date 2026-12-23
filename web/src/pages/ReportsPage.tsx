import { useState } from "react";
import { useReport } from "../api/hooks";
import type { SlaReport } from "../api/types";
import { Card, ErrorNotice, Loading, PageHeader, Stat } from "../components/ui";
import { formatMinutes, percent, priorityLabel } from "../lib/format";

// Validated default categorical slots 1 and 2 (see the dataviz palette): created, resolved.
const SERIES = { created: "#257de0", resolved: "#f47230" } as const;

function Meter({ met, total }: { met: number; total: number }) {
  const pct = total ? Math.round((met / total) * 100) : 0;
  return (
    <div className="flex items-center gap-3">
      <div className="h-2 w-28 overflow-hidden rounded-full bg-stone-200" aria-hidden="true">
        <div className="h-full rounded-full bg-brand-500" style={{ width: `${pct}%` }} />
      </div>
      <span className="whitespace-nowrap text-sm tabular">
        {percent(met, total)}{" "}
        <span className="text-muted">
          ({met}/{total})
        </span>
      </span>
    </div>
  );
}

export function DailyVolume({ daily }: { daily: SlaReport["daily"] }) {
  const [hover, setHover] = useState<number | null>(null);
  const [asTable, setAsTable] = useState(false);
  // A round, even top so the middle gridline lands on a whole number.
  const peak = Math.max(1, ...daily.flatMap((d) => [d.created, d.resolved]));
  const max = Math.max(2, Math.ceil(peak / 2) * 2);
  const ticks = [0, max / 2, max];
  const fmtDay = (d: string) =>
    new Date(`${d}T00:00:00`).toLocaleDateString(undefined, { day: "numeric", month: "short" });

  return (
    <Card className="p-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="font-semibold">Tickets per day</h2>
        <div className="flex items-center gap-4 text-xs text-muted">
          {(["created", "resolved"] as const).map((k) => (
            <span key={k} className="flex items-center gap-1.5 capitalize">
              <span
                className="h-2.5 w-2.5 rounded-sm"
                style={{ background: SERIES[k] }}
                aria-hidden="true"
              />
              {k}
            </span>
          ))}
          <button
            type="button"
            className="font-medium text-brand-600 hover:underline"
            onClick={() => setAsTable((v) => !v)}
          >
            {asTable ? "Show chart" : "Show table"}
          </button>
        </div>
      </div>
      {asTable ? (
        <div className="mt-3 max-h-72 overflow-y-auto">
          <table className="w-full text-sm tabular">
            <thead>
              <tr className="text-left text-xs text-muted">
                <th className="py-1 font-medium">Day</th>
                <th className="py-1 text-right font-medium">Created</th>
                <th className="py-1 text-right font-medium">Resolved</th>
              </tr>
            </thead>
            <tbody>
              {daily.map((d) => (
                <tr key={d.day} className="border-t border-line">
                  <td className="py-1">{fmtDay(d.day)}</td>
                  <td className="py-1 text-right">{d.created}</td>
                  <td className="py-1 text-right">{d.resolved}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <div className="relative mt-4 flex gap-2">
          <div
            className="relative h-44 w-5 text-right text-[11px] text-muted tabular"
            aria-hidden="true"
          >
            {ticks.map((t) => (
              <span
                key={t}
                className="absolute right-0 translate-y-1/2"
                style={{ bottom: `${(t / max) * 100}%` }}
              >
                {t}
              </span>
            ))}
          </div>
          <div className="relative flex-1">
            <div className="pointer-events-none absolute inset-x-0 top-0 h-44" aria-hidden="true">
              {ticks.map((t) => (
                <div
                  key={t}
                  className="absolute inset-x-0 border-t border-dashed border-line"
                  style={{ bottom: `${(t / max) * 100}%` }}
                />
              ))}
            </div>
            <div
              className="relative flex h-44 items-end"
              role="img"
              aria-label="Tickets created and resolved per day; use Show table for the numbers."
            >
              {daily.map((d, i) => (
                <div
                  key={d.day}
                  className="flex h-full flex-1 items-end justify-center gap-[2px] px-[1px]"
                  onPointerEnter={() => setHover(i)}
                  onPointerLeave={() => setHover(null)}
                  tabIndex={0}
                  onFocus={() => setHover(i)}
                  onBlur={() => setHover(null)}
                  aria-label={`${fmtDay(d.day)}: ${d.created} created, ${d.resolved} resolved`}
                >
                  {(["created", "resolved"] as const).map((k) => (
                    <div
                      key={k}
                      className="w-full max-w-3 rounded-t-[4px]"
                      style={{
                        height: `${(d[k] / max) * 100}%`,
                        minHeight: d[k] ? 2 : 0,
                        background: SERIES[k],
                        opacity: hover === null || hover === i ? 1 : 0.45,
                      }}
                    />
                  ))}
                </div>
              ))}
            </div>
            {hover !== null && daily[hover] && (
              <div
                className="pointer-events-none absolute -top-2 z-10 -translate-x-1/2 -translate-y-full rounded-lg bg-ink px-3 py-2 text-xs text-white shadow-lg"
                style={{ left: `${((hover + 0.5) / daily.length) * 100}%` }}
                role="tooltip"
              >
                <p className="font-medium">{fmtDay(daily[hover].day)}</p>
                {(["created", "resolved"] as const).map((k) => (
                  <p key={k} className="mt-0.5 flex items-center gap-2 tabular">
                    <span
                      className="h-0.5 w-3"
                      style={{ background: SERIES[k] }}
                      aria-hidden="true"
                    />
                    <strong>{daily[hover]![k]}</strong> {k}
                  </p>
                ))}
              </div>
            )}
            <div
              className="mt-1.5 flex justify-between text-[11px] text-muted tabular"
              aria-hidden="true"
            >
              <span>{daily[0] && fmtDay(daily[0].day)}</span>
              <span>{daily.at(-1) && fmtDay(daily.at(-1)!.day)}</span>
            </div>
          </div>
        </div>
      )}
    </Card>
  );
}

export function ReportsPage() {
  const [days, setDays] = useState(30);
  const { data, isPending, error } = useReport(days);
  return (
    <>
      <PageHeader
        title="Reports"
        subtitle={
          data
            ? `SLA results for targets completed in the last ${data.days} days · days in ${data.timezone}`
            : undefined
        }
        actions={
          <div
            role="group"
            aria-label="Period"
            className="flex gap-1 rounded-lg bg-stone-200/60 p-1"
          >
            {[7, 30, 90].map((d) => (
              <button
                key={d}
                type="button"
                aria-pressed={d === days}
                onClick={() => setDays(d)}
                className={`rounded-md px-3 py-1.5 text-sm font-medium ${d === days ? "bg-surface shadow-sm" : "text-muted"}`}
              >
                {d} days
              </button>
            ))}
          </div>
        }
      />
      {isPending ? (
        <Loading />
      ) : error || !data ? (
        <ErrorNotice error={error} />
      ) : (
        <div className="space-y-6">
          <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
            <Stat
              label="First reply on time"
              value={percent(data.summary.first_response_met, data.summary.first_response_total)}
              hint={`${data.summary.first_response_total} first replies`}
            />
            <Stat
              label="Resolved on time"
              value={percent(data.summary.resolution_met, data.summary.resolution_total)}
              hint={`${data.summary.resolution_total} resolutions`}
            />
            <Stat
              label="Median first reply"
              value={
                data.summary.median_first_response_minutes === null
                  ? "—"
                  : formatMinutes(data.summary.median_first_response_minutes)
              }
              hint="business time"
            />
            <Stat
              label="Median resolution"
              value={
                data.summary.median_resolution_minutes === null
                  ? "—"
                  : formatMinutes(data.summary.median_resolution_minutes)
              }
              hint="business time, pauses excluded"
            />
          </div>
          <DailyVolume daily={data.daily} />
          <div className="space-y-6">
            <Card>
              <h2 className="border-b border-line px-4 py-3 font-semibold">By priority</h2>
              <table className="w-full text-sm">
                <thead>
                  <tr className="text-left text-xs uppercase tracking-wide text-muted">
                    <th className="px-4 py-2 font-medium">Priority</th>
                    <th className="px-2 py-2 font-medium">First reply</th>
                    <th className="px-2 py-2 font-medium">Resolution</th>
                  </tr>
                </thead>
                <tbody>
                  {data.by_priority.map((p) => (
                    <tr key={p.priority} className="border-t border-line">
                      <td className="px-4 py-2.5 font-medium">{priorityLabel[p.priority]}</td>
                      <td className="px-2 py-2.5">
                        <Meter met={p.first_response_met} total={p.first_response_total} />
                      </td>
                      <td className="px-2 py-2.5">
                        <Meter met={p.resolution_met} total={p.resolution_total} />
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </Card>
            <Card>
              <h2 className="border-b border-line px-4 py-3 font-semibold">By agent</h2>
              <table className="w-full text-sm">
                <thead>
                  <tr className="text-left text-xs uppercase tracking-wide text-muted">
                    <th className="px-4 py-2 font-medium">Agent</th>
                    <th className="px-2 py-2 text-right font-medium">Resolved</th>
                    <th className="px-2 py-2 font-medium">On time</th>
                    <th className="px-4 py-2 text-right font-medium">Median</th>
                  </tr>
                </thead>
                <tbody>
                  {data.by_agent.length === 0 && (
                    <tr>
                      <td colSpan={4} className="px-4 py-6 text-center text-muted">
                        Nothing resolved in this period.
                      </td>
                    </tr>
                  )}
                  {data.by_agent.map((a) => (
                    <tr key={a.agent?.id ?? "none"} className="border-t border-line">
                      <td className="px-4 py-2.5 font-medium">{a.agent?.name ?? "Unassigned"}</td>
                      <td className="px-2 py-2.5 text-right tabular">{a.resolved}</td>
                      <td className="px-2 py-2.5">
                        <Meter met={a.resolution_met} total={a.resolved} />
                      </td>
                      <td className="px-4 py-2.5 text-right tabular">
                        {a.median_resolution_minutes === null
                          ? "—"
                          : formatMinutes(a.median_resolution_minutes)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </Card>
          </div>
        </div>
      )}
    </>
  );
}
