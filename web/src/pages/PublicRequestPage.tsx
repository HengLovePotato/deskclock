import { useState, type FormEvent } from "react";
import { Link } from "react-router";
import { usePublicWorkspace, useSubmitRequest } from "../api/hooks";
import { Logo } from "../components/Logo";
import { Button, Card, ErrorNotice, TextArea, TextField } from "../components/ui";
import { fieldError } from "../lib/errors";

export function PublicRequestPage() {
  const workspace = usePublicWorkspace();
  const submit = useSubmitRequest();
  const [form, setForm] = useState({ name: "", email: "", subject: "", message: "" });
  const set = (k: keyof typeof form) => (e: { target: { value: string } }) =>
    setForm((f) => ({ ...f, [k]: e.target.value }));

  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    submit.mutate(form);
  };

  const name = workspace.data?.name ?? "Support";

  return (
    <div className="min-h-dvh px-4 py-10 sm:py-16">
      <div className="mx-auto max-w-xl">
        <div className="flex items-center gap-3">
          <Logo size={36} />
          <div>
            <p className="font-semibold">{name}</p>
            <p className="text-xs text-muted">Powered by Deskclock</p>
          </div>
        </div>

        {submit.data ? (
          <Card className="mt-8 p-8 text-center">
            <p className="text-sm font-medium uppercase tracking-wide text-emerald-700">
              Request received
            </p>
            <p className="mt-2 text-3xl font-semibold tabular">#{submit.data.ticket_id}</p>
            <p className="mt-3 text-sm text-muted">
              Thanks, {form.name.split(" ")[0]}. We'll reply to <strong>{form.email}</strong>. Quote
              your ticket number if you get in touch about this again.
            </p>
            <Button
              variant="secondary"
              className="mt-6"
              onClick={() => {
                submit.reset();
                setForm({ name: form.name, email: form.email, subject: "", message: "" });
              }}
            >
              Send another request
            </Button>
          </Card>
        ) : workspace.data && !workspace.data.intake_enabled ? (
          <Card className="mt-8 p-8">
            <p className="font-medium">The request form is closed.</p>
            <p className="mt-1 text-sm text-muted">Please contact the team another way.</p>
          </Card>
        ) : (
          <Card className="mt-8 p-6 sm:p-8">
            <h1 className="text-xl font-semibold tracking-tight">How can we help?</h1>
            <p className="mt-1 text-sm text-muted">
              Tell us what's going on and we'll get back to you by email.
            </p>
            <form onSubmit={onSubmit} className="mt-6 space-y-4" noValidate>
              <div className="grid gap-4 sm:grid-cols-2">
                <TextField
                  label="Your name"
                  value={form.name}
                  onChange={set("name")}
                  autoComplete="name"
                  error={fieldError(submit.error, "name")}
                />
                <TextField
                  label="Email"
                  type="email"
                  value={form.email}
                  onChange={set("email")}
                  autoComplete="email"
                  error={fieldError(submit.error, "email")}
                />
              </div>
              <TextField
                label="Subject"
                value={form.subject}
                onChange={set("subject")}
                error={fieldError(submit.error, "subject")}
              />
              <TextArea
                label="Message"
                rows={6}
                value={form.message}
                onChange={set("message")}
                error={fieldError(submit.error, "message")}
              />
              <ErrorNotice error={submit.error} />
              <Button type="submit" disabled={submit.isPending}>
                {submit.isPending ? "Sending…" : "Send request"}
              </Button>
            </form>
          </Card>
        )}
        <p className="mt-6 text-center text-xs text-muted">
          Team member?{" "}
          <Link to="/login" className="underline">
            Sign in
          </Link>
        </p>
      </div>
    </div>
  );
}
