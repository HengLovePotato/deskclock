import { useState, type FormEvent } from "react";
import {
  useAddHoliday,
  useBusinessHours,
  useCanned,
  useChangePassword,
  useCreateUser,
  useDeleteCanned,
  useDeleteHoliday,
  useHolidays,
  useMe,
  usePolicies,
  useSaveBusinessHours,
  useSaveCanned,
  useSavePolicies,
  useSaveSettings,
  useSettings,
  useUpdateUser,
  useUsers,
} from "../api/hooks";
import type { BusinessDay, SlaPolicy, WorkspaceSettings } from "../api/types";
import {
  Button,
  Card,
  ErrorNotice,
  Loading,
  PageHeader,
  SelectField,
  TextArea,
  TextField,
} from "../components/ui";
import { fieldError } from "../lib/errors";
import { formatTarget, priorityLabel, weekdays } from "../lib/format";

function Section({
  id,
  title,
  description,
  children,
}: {
  id: string;
  title: string;
  description: string;
  children: React.ReactNode;
}) {
  return (
    <section
      id={id}
      className="grid gap-4 border-b border-line py-8 first:pt-0 last:border-0 lg:grid-cols-[16rem_1fr]"
    >
      <div>
        <h2 className="font-semibold">{title}</h2>
        <p className="mt-1 text-sm text-muted">{description}</p>
      </div>
      <div className="min-w-0">{children}</div>
    </section>
  );
}

function Saved({ show }: { show: boolean }) {
  return show ? (
    <span className="text-sm text-emerald-700" role="status">
      Saved
    </span>
  ) : null;
}

function WorkspaceForm({ admin }: { admin: boolean }) {
  const { data } = useSettings();
  const save = useSaveSettings();
  if (!data) return <Loading />;
  return <WorkspaceFields key={JSON.stringify(data)} admin={admin} initial={data} save={save} />;
}

function WorkspaceFields({
  admin,
  initial,
  save,
}: {
  admin: boolean;
  initial: WorkspaceSettings;
  save: ReturnType<typeof useSaveSettings>;
}) {
  const [form, setForm] = useState<WorkspaceSettings>(initial);
  const submit = (e: FormEvent) => {
    e.preventDefault();
    save.mutate(form);
  };
  return (
    <Card className="p-4">
      <form onSubmit={submit} className="grid gap-3 sm:grid-cols-2" noValidate>
        <TextField
          label="Workspace name"
          value={form.name}
          disabled={!admin}
          onChange={(e) => setForm({ ...form, name: e.target.value })}
          error={fieldError(save.error, "name")}
        />
        <TextField
          label="Time zone"
          value={form.timezone}
          disabled={!admin}
          onChange={(e) => setForm({ ...form, timezone: e.target.value })}
          hint="IANA name, e.g. Asia/Kuala_Lumpur"
          error={fieldError(save.error, "timezone")}
        />
        <TextField
          label="At risk when this % is left"
          type="number"
          min={5}
          max={90}
          value={form.at_risk_percent}
          disabled={!admin}
          onChange={(e) => setForm({ ...form, at_risk_percent: Number(e.target.value) })}
          error={fieldError(save.error, "at_risk_percent")}
        />
        <TextField
          label="Close resolved tickets after (days)"
          type="number"
          min={1}
          max={90}
          value={form.auto_close_days}
          disabled={!admin}
          onChange={(e) => setForm({ ...form, auto_close_days: Number(e.target.value) })}
          error={fieldError(save.error, "auto_close_days")}
        />
        {admin && (
          <div className="flex items-center gap-3 sm:col-span-2">
            <Button type="submit" disabled={save.isPending}>
              Save workspace
            </Button>
            <Saved show={save.isSuccess} />
          </div>
        )}
      </form>
    </Card>
  );
}

export function BusinessHoursSection({ admin }: { admin: boolean }) {
  const hours = useBusinessHours();
  const save = useSaveBusinessHours();
  if (!hours.data) return <Loading />;
  return (
    <BusinessHoursForm
      key={JSON.stringify(hours.data.days)}
      admin={admin}
      initial={hours.data.days}
      save={save}
    />
  );
}

function BusinessHoursForm({
  admin,
  initial,
  save,
}: {
  admin: boolean;
  initial: BusinessDay[];
  save: ReturnType<typeof useSaveBusinessHours>;
}) {
  const [days, setDays] = useState(initial);
  const setDay = (i: number, patch: Partial<BusinessDay>) =>
    setDays((ds) => ds.map((d, j) => (j === i ? { ...d, ...patch } : d)));
  const submit = (e: FormEvent) => {
    e.preventDefault();
    save.mutate(days);
  };
  const errors = save.error
    ? ((save.error as { fields?: Record<string, string> }).fields ?? {})
    : {};
  return (
    <Card className="p-4">
      <form onSubmit={submit} noValidate>
        <ul className="divide-y divide-line">
          {days.map((d, i) => {
            const open = d.opens !== null;
            const err =
              errors[`days[${i}]`] ?? errors[`days[${i}].opens`] ?? errors[`days[${i}].closes`];
            return (
              <li key={d.weekday} className="flex flex-wrap items-center gap-3 py-2.5">
                <label className="flex w-36 items-center gap-2 text-sm font-medium">
                  <input
                    type="checkbox"
                    checked={open}
                    disabled={!admin}
                    onChange={(e) =>
                      setDay(
                        i,
                        e.target.checked
                          ? { opens: "09:00", closes: "17:00" }
                          : { opens: null, closes: null },
                      )
                    }
                  />
                  {weekdays[d.weekday]}
                </label>
                {open ? (
                  <span className="flex items-center gap-2 text-sm">
                    <input
                      type="time"
                      aria-label={`${weekdays[d.weekday]} opens`}
                      value={d.opens ?? ""}
                      disabled={!admin}
                      onChange={(e) => setDay(i, { opens: e.target.value })}
                      className="rounded-lg border-0 bg-paper px-2 py-1.5 ring-1 ring-inset ring-line"
                    />
                    to
                    <input
                      type="time"
                      aria-label={`${weekdays[d.weekday]} closes`}
                      value={d.closes ?? ""}
                      disabled={!admin}
                      onChange={(e) => setDay(i, { closes: e.target.value })}
                      className="rounded-lg border-0 bg-paper px-2 py-1.5 ring-1 ring-inset ring-line"
                    />
                  </span>
                ) : (
                  <span className="text-sm text-muted">Closed</span>
                )}
                {err && <span className="text-xs text-red-700">{err}</span>}
              </li>
            );
          })}
        </ul>
        {errors.days && <p className="mt-2 text-sm text-red-700">{errors.days}</p>}
        {admin && (
          <div className="mt-3 flex items-center gap-3">
            <Button type="submit" disabled={save.isPending}>
              Save hours
            </Button>
            <Saved show={save.isSuccess} />
          </div>
        )}
      </form>
    </Card>
  );
}

function Holidays({ admin }: { admin: boolean }) {
  const { data } = useHolidays();
  const add = useAddHoliday();
  const del = useDeleteHoliday();
  const [day, setDay] = useState("");
  const [name, setName] = useState("");
  return (
    <Card>
      <ul className="divide-y divide-line">
        {data?.length === 0 && <li className="px-4 py-3 text-sm text-muted">No holidays yet.</li>}
        {data?.map((h) => (
          <li key={h.id} className="flex items-center justify-between gap-3 px-4 py-2.5 text-sm">
            <span>
              <span className="font-medium tabular">
                {new Date(`${h.day}T00:00:00`).toLocaleDateString(undefined, {
                  weekday: "short",
                  day: "numeric",
                  month: "short",
                  year: "numeric",
                })}
              </span>
              <span className="ml-2 text-muted">{h.name}</span>
            </span>
            {admin && (
              <Button
                variant="ghost"
                className="px-2 py-1 text-xs"
                onClick={() => del.mutate(h.id)}
              >
                Remove
              </Button>
            )}
          </li>
        ))}
      </ul>
      {admin && (
        <form
          className="flex flex-wrap items-end gap-2 border-t border-line p-4"
          onSubmit={(e) => {
            e.preventDefault();
            add.mutate(
              { day, name },
              {
                onSuccess: () => {
                  setDay("");
                  setName("");
                },
              },
            );
          }}
        >
          <TextField
            label="Date"
            type="date"
            value={day}
            onChange={(e) => setDay(e.target.value)}
          />
          <div className="flex-1">
            <TextField
              label="Name"
              value={name}
              onChange={(e) => setName(e.target.value)}
              error={fieldError(add.error, "name")}
            />
          </div>
          <Button type="submit" disabled={!day || add.isPending}>
            Add holiday
          </Button>
          <div className="basis-full">
            <ErrorNotice error={add.error && !fieldError(add.error, "name") ? add.error : null} />
          </div>
        </form>
      )}
    </Card>
  );
}

function Policies({ admin }: { admin: boolean }) {
  const { data } = usePolicies();
  const save = useSavePolicies();
  if (!data) return <Loading />;
  return <PolicyTable key={JSON.stringify(data)} admin={admin} initial={data} save={save} />;
}

function PolicyTable({
  admin,
  initial,
  save,
}: {
  admin: boolean;
  initial: SlaPolicy[];
  save: ReturnType<typeof useSavePolicies>;
}) {
  const [rows, setRows] = useState<SlaPolicy[]>(initial);
  const set = (i: number, patch: Partial<SlaPolicy>) =>
    setRows((rs) => rs.map((r, j) => (j === i ? { ...r, ...patch } : r)));
  const errors = (save.error as { fields?: Record<string, string> } | null)?.fields ?? {};
  return (
    <Card className="overflow-x-auto">
      <form
        onSubmit={(e) => {
          e.preventDefault();
          save.mutate(rows);
        }}
        noValidate
      >
        <table className="w-full min-w-[34rem] text-sm">
          <thead>
            <tr className="text-left text-xs uppercase tracking-wide text-muted">
              <th className="px-4 py-2 font-medium">Priority</th>
              <th className="px-2 py-2 font-medium">First reply (min)</th>
              <th className="px-2 py-2 font-medium">Resolve (min)</th>
              <th className="px-4 py-2 font-medium">Business hours only</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((p, i) => (
              <tr key={p.priority} className="border-t border-line align-top">
                <td className="px-4 py-2.5 font-medium">{priorityLabel[p.priority]}</td>
                <td className="px-2 py-2">
                  <input
                    type="number"
                    min={1}
                    aria-label={`${p.priority} first reply minutes`}
                    disabled={!admin}
                    value={p.first_response_minutes}
                    onChange={(e) => set(i, { first_response_minutes: Number(e.target.value) })}
                    className="w-24 rounded-lg border-0 bg-paper px-2 py-1.5 ring-1 ring-inset ring-line tabular"
                  />
                  <span className="ml-2 text-xs text-muted">
                    {formatTarget(p.first_response_minutes)}
                  </span>
                  {errors[`[${i}].first_response_minutes`] && (
                    <p className="mt-1 text-xs text-red-700">
                      {errors[`[${i}].first_response_minutes`]}
                    </p>
                  )}
                </td>
                <td className="px-2 py-2">
                  <input
                    type="number"
                    min={1}
                    aria-label={`${p.priority} resolution minutes`}
                    disabled={!admin}
                    value={p.resolution_minutes}
                    onChange={(e) => set(i, { resolution_minutes: Number(e.target.value) })}
                    className="w-24 rounded-lg border-0 bg-paper px-2 py-1.5 ring-1 ring-inset ring-line tabular"
                  />
                  <span className="ml-2 text-xs text-muted">
                    {formatTarget(p.resolution_minutes)}
                  </span>
                  {errors[`[${i}].resolution_minutes`] && (
                    <p className="mt-1 text-xs text-red-700">
                      {errors[`[${i}].resolution_minutes`]}
                    </p>
                  )}
                </td>
                <td className="px-4 py-2.5">
                  <input
                    type="checkbox"
                    aria-label={`${p.priority} business hours only`}
                    disabled={!admin}
                    checked={p.business_hours_only}
                    onChange={(e) => set(i, { business_hours_only: e.target.checked })}
                  />
                  <span className="ml-2 text-xs text-muted">
                    {p.business_hours_only ? "business hours" : "24/7"}
                  </span>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        {admin && (
          <div className="flex items-center gap-3 border-t border-line p-4">
            <Button type="submit" disabled={save.isPending}>
              Save policies
            </Button>
            <Saved show={save.isSuccess} />
          </div>
        )}
      </form>
    </Card>
  );
}

function Team({ admin, meId }: { admin: boolean; meId?: string }) {
  const { data } = useUsers();
  const create = useCreateUser();
  const update = useUpdateUser();
  const [form, setForm] = useState({
    name: "",
    email: "",
    password: "",
    role: "agent" as "agent" | "admin",
  });
  return (
    <Card>
      <ul className="divide-y divide-line">
        {data?.map((u) => (
          <li
            key={u.id}
            className="flex flex-wrap items-center justify-between gap-3 px-4 py-2.5 text-sm"
          >
            <div className={u.active ? "" : "opacity-60"}>
              <p className="font-medium">
                {u.name}
                {u.id === meId && <span className="ml-1 text-muted">(you)</span>}
              </p>
              <p className="text-xs text-muted">
                {u.email} · {u.open_tickets} open tickets{!u.active && " · deactivated"}
              </p>
            </div>
            {admin ? (
              <div className="flex items-center gap-2">
                <select
                  aria-label={`${u.name} role`}
                  value={u.role}
                  onChange={(e) =>
                    update.mutate({ id: u.id, role: e.target.value as "agent" | "admin" })
                  }
                  className="rounded-lg border-0 bg-paper py-1.5 pl-2 pr-7 text-xs ring-1 ring-inset ring-line"
                >
                  <option value="agent">Agent</option>
                  <option value="admin">Admin</option>
                </select>
                {u.id !== meId && (
                  <Button
                    variant="ghost"
                    className="px-2 py-1 text-xs"
                    onClick={() => update.mutate({ id: u.id, active: !u.active })}
                  >
                    {u.active ? "Deactivate" : "Reactivate"}
                  </Button>
                )}
              </div>
            ) : (
              <span className="text-xs capitalize text-muted">{u.role}</span>
            )}
          </li>
        ))}
      </ul>
      {update.error ? (
        <div className="px-4 pb-3">
          <ErrorNotice error={update.error} />
        </div>
      ) : null}
      {admin && (
        <form
          className="grid gap-3 border-t border-line p-4 sm:grid-cols-2"
          noValidate
          onSubmit={(e) => {
            e.preventDefault();
            create.mutate(form, {
              onSuccess: () => setForm({ name: "", email: "", password: "", role: "agent" }),
            });
          }}
        >
          <TextField
            label="Name"
            value={form.name}
            onChange={(e) => setForm({ ...form, name: e.target.value })}
            error={fieldError(create.error, "name")}
          />
          <TextField
            label="Email"
            type="email"
            value={form.email}
            onChange={(e) => setForm({ ...form, email: e.target.value })}
            error={fieldError(create.error, "email")}
          />
          <TextField
            label="Temporary password"
            type="password"
            autoComplete="new-password"
            value={form.password}
            onChange={(e) => setForm({ ...form, password: e.target.value })}
            hint="At least 10 characters"
            error={fieldError(create.error, "password")}
          />
          <SelectField
            label="Role"
            value={form.role}
            onChange={(e) => setForm({ ...form, role: e.target.value as "agent" | "admin" })}
          >
            <option value="agent">Agent</option>
            <option value="admin">Admin</option>
          </SelectField>
          <div className="sm:col-span-2">
            <Button type="submit" disabled={create.isPending}>
              Add team member
            </Button>
          </div>
        </form>
      )}
    </Card>
  );
}

function Canned({ admin, meId }: { admin: boolean; meId?: string }) {
  const { data } = useCanned();
  const save = useSaveCanned();
  const del = useDeleteCanned();
  const [editing, setEditing] = useState<{ id?: string; title: string; body: string } | null>(null);
  return (
    <Card>
      <ul className="divide-y divide-line">
        {data?.map((c) => (
          <li key={c.id} className="px-4 py-3 text-sm">
            <div className="flex items-start justify-between gap-3">
              <div className="min-w-0">
                <p className="font-medium">{c.title}</p>
                <p className="mt-0.5 line-clamp-2 text-muted">{c.body}</p>
                <p className="mt-1 text-xs text-muted">
                  by {c.created_by_name ?? "a former teammate"}
                </p>
              </div>
              {(admin || c.created_by === meId) && (
                <div className="flex shrink-0 gap-1">
                  <Button
                    variant="ghost"
                    className="px-2 py-1 text-xs"
                    onClick={() => setEditing({ id: c.id, title: c.title, body: c.body })}
                  >
                    Edit
                  </Button>
                  <Button
                    variant="ghost"
                    className="px-2 py-1 text-xs"
                    onClick={() => del.mutate(c.id)}
                  >
                    Delete
                  </Button>
                </div>
              )}
            </div>
          </li>
        ))}
      </ul>
      <div className="border-t border-line p-4">
        {editing ? (
          <form
            className="space-y-3"
            noValidate
            onSubmit={(e) => {
              e.preventDefault();
              save.mutate(editing, { onSuccess: () => setEditing(null) });
            }}
          >
            <TextField
              label="Title"
              value={editing.title}
              onChange={(e) => setEditing({ ...editing, title: e.target.value })}
              error={fieldError(save.error, "title")}
            />
            <TextArea
              label="Reply text"
              rows={4}
              value={editing.body}
              onChange={(e) => setEditing({ ...editing, body: e.target.value })}
              error={fieldError(save.error, "body")}
            />
            <div className="flex gap-2">
              <Button type="submit" disabled={save.isPending}>
                {editing.id ? "Save" : "Add"}
              </Button>
              <Button variant="ghost" onClick={() => setEditing(null)}>
                Cancel
              </Button>
            </div>
          </form>
        ) : (
          <Button
            variant="secondary"
            onClick={() => {
              save.reset();
              setEditing({ title: "", body: "" });
            }}
          >
            New canned response
          </Button>
        )}
      </div>
    </Card>
  );
}

function Account() {
  const change = useChangePassword();
  const [form, setForm] = useState({ current_password: "", new_password: "" });
  return (
    <Card className="p-4">
      <form
        className="grid gap-3 sm:grid-cols-2"
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          change.mutate(form, {
            onSuccess: () => setForm({ current_password: "", new_password: "" }),
          });
        }}
      >
        <TextField
          label="Current password"
          type="password"
          autoComplete="current-password"
          value={form.current_password}
          onChange={(e) => setForm({ ...form, current_password: e.target.value })}
          error={fieldError(change.error, "current_password")}
        />
        <TextField
          label="New password"
          type="password"
          autoComplete="new-password"
          value={form.new_password}
          onChange={(e) => setForm({ ...form, new_password: e.target.value })}
          error={fieldError(change.error, "new_password")}
          hint="At least 10 characters. Signs out your other devices."
        />
        <div className="flex items-center gap-3 sm:col-span-2">
          <Button type="submit" disabled={change.isPending}>
            Change password
          </Button>
          {change.isSuccess && (
            <span className="text-sm text-emerald-700" role="status">
              Password changed
            </span>
          )}
        </div>
      </form>
    </Card>
  );
}

export function SettingsPage() {
  const { data: me } = useMe();
  const admin = me?.role === "admin";
  return (
    <>
      <PageHeader
        title="Settings"
        subtitle={
          admin
            ? "Changes to hours, holidays or policies re-time every unclosed ticket."
            : "Only admins can change workspace settings."
        }
      />
      <Section
        id="workspace"
        title="Workspace"
        description="Name, time zone and how early tickets are flagged."
      >
        <WorkspaceForm admin={admin} />
      </Section>
      <Section
        id="hours"
        title="Business hours"
        description="Clocks for business-hours policies only run inside these windows, in the workspace time zone."
      >
        <BusinessHoursSection admin={admin} />
      </Section>
      <Section
        id="holidays"
        title="Holidays"
        description="Whole days when business-hours clocks stop."
      >
        <Holidays admin={admin} />
      </Section>
      <Section
        id="policies"
        title="SLA policies"
        description="Targets per priority. Urgent tickets usually run 24/7."
      >
        <Policies admin={admin} />
      </Section>
      <Section
        id="team"
        title="Team"
        description="Agents work tickets; admins also manage settings and the team."
      >
        <Team admin={admin} meId={me?.id} />
      </Section>
      <Section
        id="canned"
        title="Canned responses"
        description="Snippets anyone can insert into a reply. Authors and admins can edit them."
      >
        <Canned admin={admin} meId={me?.id} />
      </Section>
      <Section id="account" title="Your account" description={me ? `${me.name} · ${me.email}` : ""}>
        <Account />
      </Section>
    </>
  );
}
