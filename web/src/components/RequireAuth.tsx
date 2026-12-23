import { Navigate, useLocation } from "react-router";
import type { ReactNode } from "react";
import { useMe } from "../api/hooks";
import { Loading } from "./ui";

/** Renders its children for signed-in users and sends everyone else to /login. */
export function RequireAuth({ children }: { children: ReactNode }) {
  const { data: me, isPending } = useMe();
  const location = useLocation();
  if (isPending) return <Loading label="Checking your session…" />;
  if (!me)
    return <Navigate to="/login" replace state={{ from: location.pathname + location.search }} />;
  return children;
}
