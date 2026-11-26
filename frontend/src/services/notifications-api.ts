import { requestSignal } from "./request-signal";
import { notifySessionExpired } from "./session-events";

export interface NotificationRecord {
  id: string;
  workspace_id: string | null;
  event_type: string;
  entity_type: string;
  entity_id: string;
  payload: Record<string, string | number | null>;
  created_at: string;
  read_at: string | null;
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`/api/v1/notifications${path}`, {
    credentials: "same-origin",
    ...init,
    signal: requestSignal(init?.signal ?? undefined),
  });
  if (response.status === 204) return undefined as T;
  const body = await response.json().catch(() => ({}));
  if (!response.ok) {
    notifySessionExpired(`/notifications${path}`, response.status);
    throw new Error("notification_request_failed");
  }
  return body as T;
}

export const notificationsApi = {
  list: () => request<NotificationRecord[]>(""),
  markRead: (id: string) => request<void>(`/${encodeURIComponent(id)}/read`, { method: "PATCH" }),
  markAllRead: () => request<void>("/read-all", { method: "PATCH" }),
  delete: (id: string) => request<void>(`/${encodeURIComponent(id)}`, { method: "DELETE" }),
  deleteAll: () => request<void>("", { method: "DELETE" }),
};
