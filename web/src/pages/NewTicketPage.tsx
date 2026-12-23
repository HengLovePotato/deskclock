import { useState, type FormEvent } from "react";
import { useNavigate } from "react-router";
import { type NewTicketInput, useCreateTicket, useCustomers, useMe } from "../api/hooks";
import type { Channel, Priority } from "../api/types";
import {
  Button,
  Card,
  ErrorNotice,
  PageHeader,
  SelectField,
  TextArea,
  TextField,
} from "../components/ui";
import { fieldError } from "../lib/errors";

export function NewTicketPage() {
  const navigate = useNavigate();
  const { data: me } = useMe();
  const create = useCreateTicket();
  const [mode, setMode] = useState<"existing" | "new">("existing");
  const [customerQuery, setCustomerQuery] = useState("");
  const customers = useCustomers(customerQuery);
  const [customerId, setCustomerId] = useState("");
  const [email, setEmail] = useState("");
  const [name, setName] = useState("");
  const [subject, setSubject] = useState("");
  const [message, setMessage] = useState("");
  const [priority, setPriority] = useState<Priority>("normal");
  const [channel, setChannel] = useState<Channel>("phone");
  const [assignToMe, setAssignToMe] = useState(true);

  const submit = (e: FormEvent) => {
    e.preventDefault();
    const input: NewTicketInput = {
      subject,
      message,
      priority,
      channel,
      assignee_id: assignToMe ? me?.id : undefined,
      ...(mode === "existing" && customerId
        ? { customer_id: customerId }
        : { customer_email: email, customer_name: name }),
    };
    create.mutate(input, { onSuccess: (d) => navigate(`/tickets/${d.ticket.id}`) });
  };

  return (
    <>
      <PageHeader title="New ticket" subtitle="Log a request that came in by phone or email." />
      <Card className="max-w-2xl p-6">
        <form onSubmit={submit} className="space-y-5" noValidate>
          <fieldset>
            <legend className="mb-2 text-sm font-medium">Customer</legend>
            <div className="mb-3 flex gap-4 text-sm">
              {(["existing", "new"] as const).map((m) => (
                <label key={m} className="flex items-center gap-2">
                  <input
                    type="radio"
                    name="mode"
                    checked={mode === m}
                    onChange={() => setMode(m)}
                  />
                  {m === "existing" ? "Existing customer" : "New customer"}
                </label>
              ))}
            </div>
            {mode === "existing" ? (
              <div className="grid gap-3 sm:grid-cols-2">
                <TextField
                  label="Find customer"
                  value={customerQuery}
                  onChange={(e) => setCustomerQuery(e.target.value)}
                  placeholder="Name, email or company"
                />
                <SelectField
                  label="Choose"
                  value={customerId}
                  onChange={(e) => setCustomerId(e.target.value)}
                  error={
                    fieldError(create.error, "customer_email") ??
                    fieldError(create.error, "customer_id")
                  }
                >
                  <option value="">Select a customer…</option>
                  {customers.data?.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name} ({c.email})
                    </option>
                  ))}
                </SelectField>
              </div>
            ) : (
              <div className="grid gap-3 sm:grid-cols-2">
                <TextField
                  label="Email"
                  type="email"
                  value={email}
                  onChange={(e) => setEmail(e.target.value)}
                  error={fieldError(create.error, "customer_email")}
                />
                <TextField
                  label="Name"
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  hint="Optional"
                  error={fieldError(create.error, "customer_name")}
                />
              </div>
            )}
          </fieldset>
          <TextField
            label="Subject"
            value={subject}
            onChange={(e) => setSubject(e.target.value)}
            error={fieldError(create.error, "subject")}
          />
          <TextArea
            label="What the customer said"
            rows={5}
            value={message}
            onChange={(e) => setMessage(e.target.value)}
            error={fieldError(create.error, "message")}
          />
          <div className="grid gap-3 sm:grid-cols-2">
            <SelectField
              label="Priority"
              value={priority}
              onChange={(e) => setPriority(e.target.value as Priority)}
            >
              <option value="urgent">Urgent</option>
              <option value="high">High</option>
              <option value="normal">Normal</option>
              <option value="low">Low</option>
            </SelectField>
            <SelectField
              label="Channel"
              value={channel}
              onChange={(e) => setChannel(e.target.value as Channel)}
            >
              <option value="phone">Phone</option>
              <option value="email">Email</option>
              <option value="web">Web</option>
            </SelectField>
          </div>
          <label className="flex items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={assignToMe}
              onChange={(e) => setAssignToMe(e.target.checked)}
            />
            Assign to me
          </label>
          <ErrorNotice error={create.error} />
          <div className="flex gap-2">
            <Button type="submit" disabled={create.isPending}>
              {create.isPending ? "Creating…" : "Create ticket"}
            </Button>
            <Button variant="ghost" onClick={() => navigate(-1)}>
              Cancel
            </Button>
          </div>
        </form>
      </Card>
    </>
  );
}
