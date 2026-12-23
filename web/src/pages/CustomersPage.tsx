import { useState, type FormEvent } from "react";
import { Link } from "react-router";
import { useCustomers, useSaveCustomer } from "../api/hooks";
import { PlusIcon, SearchIcon } from "../components/icons";
import {
  Button,
  Card,
  EmptyState,
  ErrorNotice,
  Loading,
  PageHeader,
  TextField,
} from "../components/ui";
import { fieldError } from "../lib/errors";

function NewCustomerForm({ onDone }: { onDone: () => void }) {
  const save = useSaveCustomer();
  const [form, setForm] = useState({ name: "", email: "", company: "" });
  const submit = (e: FormEvent) => {
    e.preventDefault();
    save.mutate({ ...form, company: form.company || null }, { onSuccess: onDone });
  };
  return (
    <Card className="mb-4 p-4">
      <form
        onSubmit={submit}
        className="grid gap-3 sm:grid-cols-[1fr_1fr_1fr_auto] sm:items-end"
        noValidate
      >
        <TextField
          label="Name"
          value={form.name}
          onChange={(e) => setForm({ ...form, name: e.target.value })}
          error={fieldError(save.error, "name")}
        />
        <TextField
          label="Email"
          type="email"
          value={form.email}
          onChange={(e) => setForm({ ...form, email: e.target.value })}
          error={fieldError(save.error, "email")}
        />
        <TextField
          label="Company"
          value={form.company}
          onChange={(e) => setForm({ ...form, company: e.target.value })}
          hint="Optional"
        />
        <div className="flex gap-2 sm:pb-0.5">
          <Button type="submit" disabled={save.isPending}>
            Add
          </Button>
          <Button variant="ghost" onClick={onDone}>
            Cancel
          </Button>
        </div>
      </form>
    </Card>
  );
}

export function CustomersPage() {
  const [q, setQ] = useState("");
  const [adding, setAdding] = useState(false);
  const { data, isPending, error } = useCustomers(q);
  return (
    <>
      <PageHeader
        title="Customers"
        subtitle="Everyone who has raised a ticket, and anyone you've added."
        actions={
          <Button onClick={() => setAdding(true)}>
            <PlusIcon /> New customer
          </Button>
        }
      />
      {adding && <NewCustomerForm onDone={() => setAdding(false)} />}
      <Card>
        <div className="border-b border-line p-3">
          <div className="relative max-w-md">
            <span className="pointer-events-none absolute left-2.5 top-2 text-muted">
              <SearchIcon />
            </span>
            <input
              type="search"
              value={q}
              onChange={(e) => setQ(e.target.value)}
              placeholder="Search name, email or company"
              aria-label="Search customers"
              className="w-full rounded-lg border-0 bg-paper py-2 pl-9 pr-3 text-sm ring-1 ring-inset ring-line focus:ring-2 focus:ring-brand-500"
            />
          </div>
        </div>
        {isPending ? (
          <Loading />
        ) : error ? (
          <div className="p-4">
            <ErrorNotice error={error} />
          </div>
        ) : data && data.length ? (
          <ul className="divide-y divide-line">
            {data.map((c) => (
              <li key={c.id}>
                <Link
                  to={`/customers/${c.id}`}
                  className="flex items-center justify-between gap-4 px-4 py-3 hover:bg-stone-50"
                >
                  <div className="min-w-0">
                    <p className="truncate font-medium">{c.name}</p>
                    <p className="truncate text-sm text-muted">
                      {c.email}
                      {c.company && ` · ${c.company}`}
                    </p>
                  </div>
                  <div className="shrink-0 text-right text-sm tabular">
                    <p className={c.open_tickets ? "font-medium" : "text-muted"}>
                      {c.open_tickets} open
                    </p>
                    <p className="text-xs text-muted">{c.total_tickets} total</p>
                  </div>
                </Link>
              </li>
            ))}
          </ul>
        ) : (
          <EmptyState title="No customers found" />
        )}
      </Card>
    </>
  );
}
