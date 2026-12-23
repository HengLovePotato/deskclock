import { useState, type FormEvent } from "react";
import { Link, Navigate, useLocation, useNavigate } from "react-router";
import { useLogin, useMe } from "../api/hooks";
import { Wordmark } from "../components/Logo";
import { Button, ErrorNotice, TextField } from "../components/ui";
import { fieldError } from "../lib/errors";

const showDemoHint = import.meta.env.VITE_DEMO_HINT === "true";

export function LoginPage() {
  const { data: me } = useMe();
  const login = useLogin();
  const navigate = useNavigate();
  const location = useLocation();
  const from = (location.state as { from?: string } | null)?.from ?? "/";
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");

  if (me) return <Navigate to={from} replace />;

  const submit = (e: FormEvent) => {
    e.preventDefault();
    login.mutate({ email, password }, { onSuccess: () => navigate(from, { replace: true }) });
  };

  return (
    <div className="grid min-h-dvh lg:grid-cols-2">
      <section className="hidden flex-col justify-between bg-brand-700 p-12 text-white lg:flex">
        <span className="[&_span]:text-white">
          <Wordmark />
        </span>
        <div>
          <p className="text-4xl font-semibold leading-tight tracking-tight">
            Every ticket has a clock.
            <br />
            <span className="text-brand-100">Know which one is about to run out.</span>
          </p>
          <ul className="mt-10 space-y-3 text-sm">
            {[
              ["bg-emerald-400", "Reply targets and resolution targets for each priority"],
              ["bg-amber-400", "Clocks count your business hours and skip holidays"],
              ["bg-red-400", "Waiting on the customer pauses the clock automatically"],
            ].map(([dot, text]) => (
              <li key={text} className="flex items-center gap-3 text-brand-50">
                <span className={`size-2.5 rounded-full ${dot}`} aria-hidden="true" />
                {text}
              </li>
            ))}
          </ul>
        </div>
        <p className="text-xs text-brand-100">
          A small-team helpdesk. Open source under the MIT licence.
        </p>
      </section>

      <section className="flex flex-col justify-center px-6 py-12 sm:px-12">
        <div className="mx-auto w-full max-w-sm">
          <div className="lg:hidden">
            <Wordmark />
          </div>
          <h1 className="mt-8 text-2xl font-semibold tracking-tight lg:mt-0">Sign in</h1>
          <p className="mt-1 text-sm text-muted">Use the account your admin created for you.</p>
          <form onSubmit={submit} className="mt-8 space-y-4" noValidate>
            <TextField
              label="Email"
              type="email"
              autoComplete="username"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              error={fieldError(login.error, "email")}
              required
            />
            <TextField
              label="Password"
              type="password"
              autoComplete="current-password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              required
            />
            {login.error && !fieldError(login.error, "email") && (
              <ErrorNotice error={login.error} />
            )}
            <Button type="submit" className="w-full" disabled={login.isPending}>
              {login.isPending ? "Signing in…" : "Sign in"}
            </Button>
          </form>
          {showDemoHint && (
            <p className="mt-6 rounded-lg bg-brand-50 px-3 py-2 text-xs text-brand-700">
              Demo: <strong>maya@deskclock.test</strong> (admin) or{" "}
              <strong>aisyah@deskclock.test</strong>, password <strong>deskclock-demo</strong>.
            </p>
          )}
          <p className="mt-8 text-sm text-muted">
            Need help from the team?{" "}
            <Link to="/request" className="font-medium text-brand-600 hover:underline">
              Submit a request
            </Link>
          </p>
        </div>
      </section>
    </div>
  );
}
