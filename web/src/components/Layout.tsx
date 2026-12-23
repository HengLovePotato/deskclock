import { NavLink, Outlet, useNavigate } from "react-router";
import type { ReactNode } from "react";
import { useLogout, useMe } from "../api/hooks";
import { Wordmark } from "./Logo";
import { ChartIcon, CogIcon, HomeIcon, InboxIcon, LogoutIcon, UsersIcon } from "./icons";

const nav: { to: string; label: string; icon: ReactNode; end?: boolean }[] = [
  { to: "/", label: "Dashboard", icon: <HomeIcon />, end: true },
  { to: "/tickets", label: "Tickets", icon: <InboxIcon /> },
  { to: "/customers", label: "Customers", icon: <UsersIcon /> },
  { to: "/reports", label: "Reports", icon: <ChartIcon /> },
  { to: "/settings", label: "Settings", icon: <CogIcon /> },
];

const queues = [
  { to: "/tickets?view=mine", label: "My open tickets" },
  { to: "/tickets?view=unassigned", label: "Unassigned" },
  { to: "/tickets?view=at_risk", label: "At risk" },
  { to: "/tickets?view=breached", label: "Breached" },
];

export function Layout() {
  const { data: me } = useMe();
  const logout = useLogout();
  const navigate = useNavigate();

  const signOut = () =>
    logout.mutate(undefined, { onSettled: () => navigate("/login", { replace: true }) });

  return (
    <div className="min-h-dvh md:pl-60">
      <aside className="fixed inset-y-0 left-0 hidden w-60 flex-col border-r border-line bg-surface px-3 py-5 md:flex">
        <div className="px-2">
          <Wordmark />
        </div>
        <nav className="mt-8 flex flex-col gap-0.5" aria-label="Main">
          {nav.map((item) => (
            <NavLink
              key={item.to}
              to={item.to}
              end={item.end}
              className={({ isActive }) =>
                `flex items-center gap-3 rounded-lg px-2.5 py-2 text-sm font-medium ${
                  isActive
                    ? "bg-brand-50 text-brand-700"
                    : "text-muted hover:bg-stone-100 hover:text-ink"
                }`
              }
            >
              {item.icon}
              {item.label}
            </NavLink>
          ))}
        </nav>
        <p className="mt-7 px-2.5 text-xs font-medium uppercase tracking-wide text-muted">Queues</p>
        <nav className="mt-2 flex flex-col gap-0.5" aria-label="Queues">
          {queues.map((q) => (
            <NavLink
              key={q.to}
              to={q.to}
              className="rounded-lg px-2.5 py-1.5 text-sm text-muted hover:bg-stone-100 hover:text-ink"
            >
              {q.label}
            </NavLink>
          ))}
        </nav>
        <div className="mt-auto border-t border-line px-2 pt-4">
          <p className="truncate text-sm font-medium">{me?.name}</p>
          <p className="truncate text-xs text-muted">
            {me?.email} · {me?.role === "admin" ? "Admin" : "Agent"}
          </p>
          <button
            type="button"
            onClick={signOut}
            className="mt-3 flex items-center gap-2 text-sm text-muted hover:text-ink"
          >
            <LogoutIcon /> Sign out
          </button>
        </div>
      </aside>

      <header className="sticky top-0 z-10 flex items-center justify-between border-b border-line bg-surface/95 px-4 py-3 backdrop-blur md:hidden">
        <Wordmark />
        <button type="button" onClick={signOut} className="text-muted" aria-label="Sign out">
          <LogoutIcon />
        </button>
      </header>

      <main className="mx-auto w-full max-w-6xl flex-1 px-4 pb-24 pt-6 md:px-8 md:pb-10 md:pt-8">
        <Outlet />
      </main>

      <nav
        className="fixed inset-x-0 bottom-0 z-10 grid grid-cols-5 border-t border-line bg-surface pb-[env(safe-area-inset-bottom)] md:hidden"
        aria-label="Main"
      >
        {nav.map((item) => (
          <NavLink
            key={item.to}
            to={item.to}
            end={item.end}
            className={({ isActive }) =>
              `flex flex-col items-center gap-0.5 py-2 text-[11px] font-medium ${isActive ? "text-brand-600" : "text-muted"}`
            }
          >
            {item.icon}
            {item.label}
          </NavLink>
        ))}
      </nav>
    </div>
  );
}
