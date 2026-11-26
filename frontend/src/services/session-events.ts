const SESSION_EXPIRED_EVENT = "budgets:session-expired";

export function notifySessionExpired(path: string, status: number): void {
  if (status !== 401 || path === "/auth/me" || path === "/auth/login") return;
  dispatchSessionExpired();
}

export function dispatchSessionExpired(): void {
  window.dispatchEvent(new Event(SESSION_EXPIRED_EVENT));
}

export function onSessionExpired(handler: () => void): () => void {
  window.addEventListener(SESSION_EXPIRED_EVENT, handler);
  return () => window.removeEventListener(SESSION_EXPIRED_EVENT, handler);
}
