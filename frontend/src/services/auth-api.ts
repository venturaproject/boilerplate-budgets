import type { AccessPermission, AccessRole, Account, ApiClient, CreatedApiClient, UserActivityPage, UserCreateInput } from "../types";
import { notifySessionExpired } from "./session-events";
import { requestSignal } from "./request-signal";
export type { Account } from "../types";

export class HttpError extends Error {
  constructor(message: string, readonly status: number) {
    super(message);
  }
}

let sessionRequest: Promise<Account> | null = null;
let avatarRequest: Promise<Blob | null> | null = null;

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`/api/v1${path}`, {
    credentials: "same-origin",
    ...init,
    signal: requestSignal(init?.signal ?? undefined),
    headers: { ...(init?.body ? { "Content-Type": "application/json" } : {}), ...init?.headers },
  });
  if (response.status === 204) return undefined as T;
  const body = await response.json().catch(() => ({})) as { error?: string };
  if (!response.ok) {
    notifySessionExpired(path, response.status);
    throw new HttpError(body.error || `Error de solicitud (${response.status}).`, response.status);
  }
  return body as T;
}

export const authApi = {
  me: () => {
    if (!sessionRequest) {
      sessionRequest = request<Account>("/auth/me").finally(() => {
        sessionRequest = null;
      });
    }
    return sessionRequest;
  },
  login: (email: string, password: string) =>
    request<Account>("/auth/login", { method: "POST", body: JSON.stringify({ email, password }) }),
  logout: () => request<void>("/auth/logout", { method: "POST" }),
  changePassword: (current_password: string, new_password: string) =>
    request<void>("/auth/password", {
      method: "POST",
      body: JSON.stringify({ current_password, new_password }),
    }),
  avatar(): Promise<Blob | null> {
    if (!avatarRequest) {
      avatarRequest = (async () => {
        const response = await fetch("/api/v1/auth/avatar", { credentials: "same-origin", signal: requestSignal() });
        if (response.status === 404) return null;
        if (!response.ok) {
          notifySessionExpired("/auth/avatar", response.status);
          throw new HttpError(`Error de solicitud (${response.status}).`, response.status);
        }
        return response.blob();
      })().finally(() => {
        avatarRequest = null;
      });
    }
    return avatarRequest;
  },
  async uploadAvatar(file: File): Promise<void> {
    const data = new FormData();
    data.append("avatar", file);
    const response = await fetch("/api/v1/auth/avatar", {
      method: "POST",
      credentials: "same-origin",
      signal: requestSignal(),
      body: data,
    });
    if (response.ok) return;
    notifySessionExpired("/auth/avatar", response.status);
    const body = await response.json().catch(() => ({})) as { error?: string };
    throw new HttpError(body.error || `Error de solicitud (${response.status}).`, response.status);
  },
  users: () => request<Account[]>("/admin/users"),
  createUser: (input: UserCreateInput) =>
    request<Account>("/admin/users", { method: "POST", body: JSON.stringify(input) }),
  updateUser: (id: string, input: { display_name: string; email: string }) =>
    request<Account>(`/admin/users/${id}`, { method: "PATCH", body: JSON.stringify(input) }),
  setActive: (id: string, active: boolean) =>
    request<void>(`/admin/users/${id}/active`, { method: "PATCH", body: JSON.stringify({ active }) }),
  roles: () => request<AccessRole[]>("/admin/roles"),
  permissions: () => request<AccessPermission[]>("/admin/permissions"),
  createRole: (input: { name: string; description: string; permissions: string[] }) =>
    request<AccessRole>("/admin/roles", { method: "POST", body: JSON.stringify(input) }),
  updateRole: (id: string, input: { description: string; permissions: string[] }) =>
    request<AccessRole>(`/admin/roles/${id}`, { method: "PATCH", body: JSON.stringify(input) }),
  deleteRole: (id: string) =>
    request<void>(`/admin/roles/${id}`, { method: "DELETE" }),
  userRoles: (id: string) => request<AccessRole[]>(`/admin/users/${id}/roles`),
  userActivity: (id: string, page = 1) => request<UserActivityPage>(`/admin/users/${id}/activity?page=${page}&page_size=20`),
  setUserRoles: (id: string, role_ids: string[]) =>
    request<void>(`/admin/users/${id}/roles`, { method: "PUT", body: JSON.stringify({ role_ids }) }),
  apiClients: () => request<ApiClient[]>("/api-clients"),
  apiClientScopes: () => request<string[]>("/api-clients/scopes"),
  createApiClient: (input: { name: string; scopes: string[] }) =>
    request<CreatedApiClient>("/api-clients", { method: "POST", body: JSON.stringify(input) }),
  revokeApiClient: (id: string) => request<void>(`/api-clients/${id}`, { method: "DELETE" }),
};
