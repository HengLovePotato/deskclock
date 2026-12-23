import { Link, useSearchParams } from "react-router";
import { type TicketQuery, useTickets } from "../api/hooks";
import { type ViewKey, views } from "../lib/views";
import type { Priority } from "../api/types";
import { TicketList } from "../components/TicketList";
import { PlusIcon, SearchIcon } from "../components/icons";
import { Button, Card, EmptyState, ErrorNotice, Loading, PageHeader } from "../components/ui";

export function TicketsPage() {
  const [params, setParams] = useSearchParams();
  const view = (params.get("view") ?? "open") as ViewKey;
  const current = views[view] ?? views.open;
  const q = params.get("q") ?? "";
  const priority = (params.get("priority") ?? "") as Priority | "";
  const sort = (params.get("sort") ?? "due") as TicketQuery["sort"];
  const page = Number(params.get("page") ?? "1") || 1;

  const query: TicketQuery = { ...current.query, q, priority, sort, page, per_page: 25 };
  const { data, isPending, error, isFetching } = useTickets(query);

  const update = (changes: Record<string, string | null>) => {
    const next = new URLSearchParams(params);
    for (const [k, v] of Object.entries(changes)) {
      if (v === null || v === "") next.delete(k);
      else next.set(k, v);
    }
    if (!("page" in changes)) next.delete("page");
    setParams(next);
  };

  const pages = data ? Math.max(1, Math.ceil(data.total / data.per_page)) : 1;

  return (
    <>
      <PageHeader
        title="Tickets"
        subtitle={
          data
            ? `${data.total} ${data.total === 1 ? "ticket" : "tickets"} · ${current.label.toLowerCase()}`
            : " "
        }
        actions={
          <Link to="/tickets/new">
            <Button>
              <PlusIcon /> New ticket
            </Button>
          </Link>
        }
      />
      <div className="-mx-4 mb-4 overflow-x-auto px-4 md:mx-0 md:px-0">
        <div
          role="tablist"
          aria-label="Queues"
          className="flex w-max gap-1 rounded-lg bg-stone-200/60 p-1"
        >
          {(Object.keys(views) as ViewKey[]).map((key) => (
            <button
              key={key}
              type="button"
              role="tab"
              aria-selected={key === view}
              onClick={() => update({ view: key === "open" ? null : key })}
              className={`whitespace-nowrap rounded-md px-3 py-1.5 text-sm font-medium ${
                key === view ? "bg-surface text-ink shadow-sm" : "text-muted hover:text-ink"
              }`}
            >
              {views[key].label}
            </button>
          ))}
        </div>
      </div>

      <Card>
        <div className="flex flex-wrap items-center gap-2 border-b border-line p-3">
          <form
            key={q}
            role="search"
            className="relative min-w-52 flex-1"
            onSubmit={(e) => {
              e.preventDefault();
              update({ q: String(new FormData(e.currentTarget).get("q") ?? "").trim() });
            }}
          >
            <span className="pointer-events-none absolute left-2.5 top-2 text-muted">
              <SearchIcon />
            </span>
            <input
              type="search"
              name="q"
              defaultValue={q}
              placeholder="Search subject, customer or #number"
              aria-label="Search tickets"
              className="w-full rounded-lg border-0 bg-paper py-2 pl-9 pr-3 text-sm ring-1 ring-inset ring-line focus:ring-2 focus:ring-brand-500"
            />
          </form>
          <select
            aria-label="Priority"
            value={priority}
            onChange={(e) => update({ priority: e.target.value })}
            className="rounded-lg border-0 bg-paper py-2 pl-3 pr-8 text-sm ring-1 ring-inset ring-line"
          >
            <option value="">Any priority</option>
            <option value="urgent">Urgent</option>
            <option value="high">High</option>
            <option value="normal">Normal</option>
            <option value="low">Low</option>
          </select>
          <select
            aria-label="Sort"
            value={sort}
            onChange={(e) => update({ sort: e.target.value === "due" ? null : e.target.value })}
            className="rounded-lg border-0 bg-paper py-2 pl-3 pr-8 text-sm ring-1 ring-inset ring-line"
          >
            <option value="due">Soonest deadline</option>
            <option value="updated">Recently updated</option>
            <option value="created">Newest</option>
          </select>
        </div>
        {isPending ? (
          <Loading />
        ) : error ? (
          <div className="p-4">
            <ErrorNotice error={error} />
          </div>
        ) : data && data.items.length ? (
          <div className={isFetching ? "opacity-70 transition-opacity" : ""}>
            <TicketList tickets={data.items} />
          </div>
        ) : (
          <EmptyState title="No tickets here">
            {q ? "Try a different search." : "When tickets match this queue they'll show up here."}
          </EmptyState>
        )}
        {data && pages > 1 && (
          <div className="flex items-center justify-between border-t border-line px-4 py-3 text-sm">
            <span className="text-muted tabular">
              Page {data.page} of {pages}
            </span>
            <div className="flex gap-2">
              <Button
                variant="secondary"
                disabled={page <= 1}
                onClick={() => update({ page: String(page - 1) })}
              >
                Previous
              </Button>
              <Button
                variant="secondary"
                disabled={page >= pages}
                onClick={() => update({ page: String(page + 1) })}
              >
                Next
              </Button>
            </div>
          </div>
        )}
      </Card>
    </>
  );
}
