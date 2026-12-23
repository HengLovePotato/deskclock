import { useState, type FormEvent } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { useCustomer, useDeleteCustomer, useMe, useSaveCustomer, useTickets } from "../api/hooks";
import type { Customer } from "../api/types";
import { TicketList } from "../components/TicketList";
import { ArrowLeftIcon } from "../components/icons";
import {
  Button,
  Card,
  EmptyState,
  ErrorNotice,
  Loading,
  TextArea,
  TextField,
} from "../components/ui";
import { fieldError } from "../lib/errors";

function CustomerForm({ customer: c, admin }: { customer: Customer; admin: boolean }) {
  const navigate = useNavigate();
  const save = useSaveCustomer(c.id);
  const remove = useDeleteCustomer();
  const [form, setForm] = useState({
    name: c.name,
    email: c.email,
    company: c.company ?? "",
    notes: c.notes,
  });
  const submit = (e: FormEvent) => {
    e.preventDefault();
    save.mutate({ ...form, company: form.company || null });
  };
  return (
    <Card className="p-4">
      <form onSubmit={submit} className="space-y-3" noValidate>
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
        />
        <TextArea
          label="Notes"
          rows={4}
          value={form.notes}
          onChange={(e) => setForm({ ...form, notes: e.target.value })}
          hint="Visible to your team only."
        />
        {save.isSuccess && (
          <p className="text-sm text-emerald-700" role="status">
            Saved.
          </p>
        )}
        <ErrorNotice error={save.error ?? remove.error} />
        <div className="flex flex-wrap gap-2">
          <Button type="submit" disabled={save.isPending}>
            Save
          </Button>
          {admin && c.total_tickets === 0 && (
            <Button
              variant="danger"
              onClick={() => remove.mutate(c.id, { onSuccess: () => navigate("/customers") })}
            >
              Delete customer
            </Button>
          )}
        </div>
      </form>
    </Card>
  );
}

export function CustomerDetailPage() {
  const id = useParams().id ?? "";
  const { data: me } = useMe();
  const customer = useCustomer(id);
  const tickets = useTickets({ customer_id: id, status: "all", sort: "created", per_page: 50 });
  if (customer.isPending) return <Loading />;
  if (customer.error || !customer.data) return <ErrorNotice error={customer.error} />;
  const c = customer.data;

  return (
    <>
      <Link
        to="/customers"
        className="inline-flex items-center gap-1.5 text-sm text-muted hover:text-ink"
      >
        <ArrowLeftIcon /> Customers
      </Link>
      <header className="mb-6 mt-3">
        <h1 className="text-2xl font-semibold tracking-tight">{c.name}</h1>
        <p className="mt-1 text-sm text-muted">
          {c.email} · {c.open_tickets} open of {c.total_tickets} tickets
        </p>
      </header>
      <div className="grid gap-6 lg:grid-cols-[1fr_20rem]">
        <Card>
          <h2 className="border-b border-line px-4 py-3 font-semibold">Tickets</h2>
          {tickets.data?.items.length ? (
            <TicketList tickets={tickets.data.items} />
          ) : (
            <EmptyState title="No tickets yet" />
          )}
        </Card>
        <CustomerForm key={c.id} customer={c} admin={me?.role === "admin"} />
      </div>
    </>
  );
}
