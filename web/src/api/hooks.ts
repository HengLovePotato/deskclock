// TanStack Query hooks over the API. Mutations refresh whatever they can affect.

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, qs } from "./client";
import type {
  BusinessDay,
  CannedResponse,
  CurrentUser,
  Customer,
  Dashboard,
  Holiday,
  Priority,
  SlaPolicy,
  SlaReport,
  Status,
  TicketDetail,
  TicketPage,
  User,
  WorkspaceSettings,
} from "./types";

export const keys = {
  me: ["me"] as const,
  tickets: (params: object) => ["tickets", params] as const,
  ticket: (id: number) => ["ticket", id] as const,
  dashboard: ["dashboard"] as const,
  customers: (q: string) => ["customers", q] as const,
  customer: (id: string) => ["customer", id] as const,
  users: ["users"] as const,
  settings: ["settings"] as const,
  hours: ["business-hours"] as const,
  holidays: ["holidays"] as const,
  policies: ["sla-policies"] as const,
  canned: ["canned"] as const,
  report: (days: number) => ["report", days] as const,
  workspace: ["public-workspace"] as const,
};

export function useMe() {
  return useQuery({
    queryKey: keys.me,
    queryFn: async () => (await api<{ user: CurrentUser | null }>("GET", "/auth/session")).user,
    retry: false,
    staleTime: 5 * 60_000,
  });
}

export function useLogin() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (input: { email: string; password: string }) =>
      api<CurrentUser>("POST", "/auth/login", input),
    onSuccess: (user) => {
      qc.clear();
      qc.setQueryData(keys.me, user);
    },
  });
}

export function useLogout() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: () => api<void>("POST", "/auth/logout"),
    onSettled: () => {
      qc.clear();
      qc.setQueryData(keys.me, null);
    },
  });
}

export function useChangePassword() {
  return useMutation({
    mutationFn: (input: { current_password: string; new_password: string }) =>
      api<void>("POST", "/auth/password", input),
  });
}

export interface TicketQuery {
  status?: string;
  priority?: Priority | "";
  assignee?: string;
  customer_id?: string;
  sla?: "breached" | "at_risk" | "";
  q?: string;
  sort?: "due" | "updated" | "created";
  page?: number;
  per_page?: number;
}

export function useTickets(params: TicketQuery) {
  return useQuery({
    queryKey: keys.tickets(params),
    queryFn: () => api<TicketPage>("GET", `/tickets${qs({ ...params })}`),
    refetchInterval: 60_000,
    placeholderData: (prev) => prev,
  });
}

export function useTicket(id: number) {
  return useQuery({
    queryKey: keys.ticket(id),
    queryFn: () => api<TicketDetail>("GET", `/tickets/${id}`),
    refetchInterval: 60_000,
  });
}

function useTicketMutation<V>(id: number, fn: (vars: V) => Promise<TicketDetail>) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: fn,
    onSuccess: (detail) => {
      qc.setQueryData(keys.ticket(id), detail);
      void qc.invalidateQueries({ queryKey: ["tickets"] });
      void qc.invalidateQueries({ queryKey: keys.dashboard });
    },
  });
}

export function useAddMessage(id: number) {
  return useTicketMutation(
    id,
    (v: { kind: "reply" | "note" | "customer"; body: string; status?: Status }) =>
      api<TicketDetail>("POST", `/tickets/${id}/messages`, v),
  );
}

export function useChangeStatus(id: number) {
  return useTicketMutation(id, (status: Status) =>
    api<TicketDetail>("POST", `/tickets/${id}/status`, { status }),
  );
}

export function useUpdateTicket(id: number) {
  return useTicketMutation(
    id,
    (patch: { subject?: string; priority?: Priority; assignee_id?: string | null }) =>
      api<TicketDetail>("PATCH", `/tickets/${id}`, patch),
  );
}

export interface NewTicketInput {
  customer_id?: string;
  customer_email?: string;
  customer_name?: string;
  subject: string;
  message: string;
  priority: Priority;
  channel: "web" | "email" | "phone";
  assignee_id?: string;
}

export function useCreateTicket() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (input: NewTicketInput) => api<TicketDetail>("POST", "/tickets", input),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: ["tickets"] });
      void qc.invalidateQueries({ queryKey: keys.dashboard });
      void qc.invalidateQueries({ queryKey: ["customers"] });
    },
  });
}

export function useDashboard() {
  return useQuery({
    queryKey: keys.dashboard,
    queryFn: () => api<Dashboard>("GET", "/dashboard"),
    refetchInterval: 60_000,
  });
}

export function useReport(days: number) {
  return useQuery({
    queryKey: keys.report(days),
    queryFn: () => api<SlaReport>("GET", `/reports/sla${qs({ days })}`),
  });
}

export function useCustomers(q: string) {
  return useQuery({
    queryKey: keys.customers(q),
    queryFn: () => api<Customer[]>("GET", `/customers${qs({ q })}`),
    placeholderData: (prev) => prev,
  });
}

export function useCustomer(id: string) {
  return useQuery({
    queryKey: keys.customer(id),
    queryFn: () => api<Customer>("GET", `/customers/${id}`),
  });
}

export interface CustomerInput {
  name: string;
  email: string;
  company?: string | null;
  notes?: string;
}

export function useSaveCustomer(id?: string) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (input: CustomerInput) =>
      id
        ? api<Customer>("PATCH", `/customers/${id}`, input)
        : api<Customer>("POST", "/customers", input),
    onSuccess: (c) => {
      qc.setQueryData(keys.customer(c.id), c);
      void qc.invalidateQueries({ queryKey: ["customers"] });
    },
  });
}

export function useDeleteCustomer() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => api<void>("DELETE", `/customers/${id}`),
    onSuccess: () => void qc.invalidateQueries({ queryKey: ["customers"] }),
  });
}

export function useUsers() {
  return useQuery({ queryKey: keys.users, queryFn: () => api<User[]>("GET", "/users") });
}

export function useCreateUser() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (input: {
      email: string;
      name: string;
      password: string;
      role: "admin" | "agent";
    }) => api<User>("POST", "/users", input),
    onSuccess: () => void qc.invalidateQueries({ queryKey: keys.users }),
  });
}

export function useUpdateUser() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: ({
      id,
      ...patch
    }: {
      id: string;
      role?: "admin" | "agent";
      active?: boolean;
      name?: string;
    }) => api<User>("PATCH", `/users/${id}`, patch),
    onSuccess: () => void qc.invalidateQueries({ queryKey: keys.users }),
  });
}

/** Settings changes move deadlines, so refresh every ticket view too. */
function useSettingsMutation<V, R>(key: readonly unknown[], fn: (v: V) => Promise<R>) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: fn,
    onSuccess: (data) => {
      qc.setQueryData(key, data);
      void qc.invalidateQueries({ queryKey: ["tickets"] });
      void qc.invalidateQueries({ queryKey: ["ticket"] });
      void qc.invalidateQueries({ queryKey: keys.dashboard });
    },
  });
}

export function useSettings() {
  return useQuery({
    queryKey: keys.settings,
    queryFn: () => api<WorkspaceSettings>("GET", "/settings"),
  });
}

export function useSaveSettings() {
  return useSettingsMutation(keys.settings, (s: WorkspaceSettings) =>
    api<WorkspaceSettings>("PUT", "/settings", s),
  );
}

export function useBusinessHours() {
  return useQuery({
    queryKey: keys.hours,
    queryFn: () => api<{ days: BusinessDay[] }>("GET", "/settings/business-hours"),
  });
}

export function useSaveBusinessHours() {
  return useSettingsMutation(keys.hours, (days: BusinessDay[]) =>
    api<{ days: BusinessDay[] }>("PUT", "/settings/business-hours", { days }),
  );
}

export function useHolidays() {
  return useQuery({
    queryKey: keys.holidays,
    queryFn: () => api<Holiday[]>("GET", "/settings/holidays"),
  });
}

export function useAddHoliday() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (h: { day: string; name: string }) => api<Holiday>("POST", "/settings/holidays", h),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: keys.holidays });
      void qc.invalidateQueries({ queryKey: ["tickets"] });
    },
  });
}

export function useDeleteHoliday() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => api<void>("DELETE", `/settings/holidays/${id}`),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: keys.holidays });
      void qc.invalidateQueries({ queryKey: ["tickets"] });
    },
  });
}

export function usePolicies() {
  return useQuery({
    queryKey: keys.policies,
    queryFn: () => api<SlaPolicy[]>("GET", "/settings/sla-policies"),
  });
}

export function useSavePolicies() {
  return useSettingsMutation(keys.policies, (p: SlaPolicy[]) =>
    api<SlaPolicy[]>("PUT", "/settings/sla-policies", p),
  );
}

export function useCanned() {
  return useQuery({
    queryKey: keys.canned,
    queryFn: () => api<CannedResponse[]>("GET", "/canned-responses"),
  });
}

export function useSaveCanned() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: ({ id, ...input }: { id?: string; title: string; body: string }) =>
      id
        ? api<CannedResponse>("PATCH", `/canned-responses/${id}`, input)
        : api<CannedResponse>("POST", "/canned-responses", input),
    onSuccess: () => void qc.invalidateQueries({ queryKey: keys.canned }),
  });
}

export function useDeleteCanned() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => api<void>("DELETE", `/canned-responses/${id}`),
    onSuccess: () => void qc.invalidateQueries({ queryKey: keys.canned }),
  });
}

export function usePublicWorkspace() {
  return useQuery({
    queryKey: keys.workspace,
    queryFn: () => api<{ name: string; intake_enabled: boolean }>("GET", "/public/workspace"),
  });
}

export function useSubmitRequest() {
  return useMutation({
    mutationFn: (input: { name: string; email: string; subject: string; message: string }) =>
      api<{ ticket_id: number }>("POST", "/public/requests", input),
  });
}
