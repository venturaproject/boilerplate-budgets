import { createContext, useContext, useEffect, useMemo, useRef, useState, type MouseEvent, type PropsWithChildren } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Bell, Check, CheckCheck, CircleAlert, Trash2, X } from "lucide-react";
import { useI18n, type MessageKey } from "../i18n";
import { notificationsApi, type NotificationRecord } from "../services/notifications-api";
import { Button } from "./ui/button";
import "../notification-center.css";

const notificationKeys: Record<string, MessageKey> = {
  "budget.allocations_saved": "noticeBudgetUpdated",
  "financial_alert.budget_threshold": "noticeBudgetThreshold",
  "financial_alert.low_balance": "noticeLowBalance",
  "category.created": "noticeCategoryCreated",
  "category.updated": "noticeCategoryUpdated",
  "category.archived": "noticeCategoryArchived",
  "category.restored": "noticeCategoryRestored",
  "category.deleted": "noticeCategoryDeleted",
  "financial_account.created": "noticeAccountCreated",
  "financial_account.updated": "noticeAccountUpdated",
  "financial_account.archived": "noticeAccountArchived",
  "financial_account.restored": "noticeAccountRestored",
  "financial_account.deleted": "noticeAccountDeleted",
  "transaction.created": "noticeTransactionCreated",
  "transaction.updated": "noticeTransactionUpdated",
  "transaction.deleted": "noticeTransactionDeleted",
  "recurring.created": "noticeRecurringCreated",
  "recurring.updated": "noticeRecurringUpdated",
  "recurring.occurrence_processed": "noticeRecurringProcessed",
  "recurring.deleted": "noticeRecurringDeleted",
  "user.created": "noticeUserCreated",
  "user.activated": "noticeUserActivated",
  "user.deactivated": "noticeUserDeactivated",
};

const notificationQueryKey = ["notifications"];

function entityLabel(notification: NotificationRecord, t: (key: MessageKey) => string): string {
  const name = notification.payload.name;
  if (typeof name === "string" && name.trim()) return name;
  const note = notification.payload.note;
  if (typeof note === "string" && note.trim()) return note;
  if (notification.entity_type === "financial_account") return t("accounts");
  if (notification.entity_type === "category") return t("categories");
  if (notification.entity_type === "transaction") return t("movements");
  if (notification.entity_type === "recurring") return t("recurringTransactions");
  if (notification.entity_type === "budget_period") return t("budgetTitle");
  return t("users");
}

interface NotificationCenterContextValue {
  unreadCount: number;
  openNotifications: (trigger: HTMLElement) => void;
}

const NotificationCenterContext = createContext<NotificationCenterContextValue | null>(null);

export function NotificationCenterProvider({ children }: PropsWithChildren) {
  const { language, t } = useI18n();
  const queryClient = useQueryClient();
  const query = useQuery({
    queryKey: notificationQueryKey,
    queryFn: notificationsApi.list,
    staleTime: 30_000,
    refetchInterval: 30_000,
  });
  const notifications = query.data ?? [];
  const unreadCount = notifications.filter((notice) => !notice.read_at).length;
  const [open, setOpen] = useState(false);
  const [closing, setClosing] = useState(false);
  const panelRef = useRef<HTMLElement>(null);
  const returnFocusRef = useRef<HTMLElement>(null);
  const invalidate = () => queryClient.invalidateQueries({ queryKey: notificationQueryKey });
  const markRead = useMutation({ mutationFn: notificationsApi.markRead, onSuccess: invalidate });
  const markAllRead = useMutation({ mutationFn: notificationsApi.markAllRead, onSuccess: invalidate });
  const deleteOne = useMutation({ mutationFn: notificationsApi.delete, onSuccess: invalidate });
  const deleteAll = useMutation({ mutationFn: notificationsApi.deleteAll, onSuccess: invalidate });
  const locale = language === "es" ? "es-ES" : "en-GB";
  const formattedNotifications = useMemo(() => {
    const currencyFormatters = new Map<string, Intl.NumberFormat>();
    const dateFormatter = new Intl.DateTimeFormat(locale, { dateStyle: "medium" });
    const timestampFormatter = new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" });

    return notifications.map((notice) => {
      const amount = notice.payload.amount_minor;
      const currency = notice.payload.currency;
      let description: string | null = null;
      if (typeof amount === "number" && typeof currency === "string") {
        let formatter = currencyFormatters.get(currency);
        if (!formatter) {
          formatter = new Intl.NumberFormat(locale, { style: "currency", currency });
          currencyFormatters.set(currency, formatter);
        }
        const planned = notice.payload.planned_minor;
        const threshold = notice.payload.threshold_minor;
        const percent = notice.payload.percent_used;
        if (typeof planned === "number") {
          description = `${formatter.format(amount / 100)} ${t("spentOf")} ${formatter.format(planned / 100)}${typeof percent === "number" ? ` · ${percent}%` : ""}`;
        } else if (typeof threshold === "number") {
          description = `${formatter.format(amount / 100)} · ${t("alertThreshold")}: ${formatter.format(threshold / 100)}`;
        } else {
          description = formatter.format(amount / 100);
        }
      } else {
        const dueDate = notice.payload.next_due_on ?? notice.payload.occurred_on;
        if (typeof dueDate === "string") description = dateFormatter.format(new Date(`${dueDate}T12:00:00`));
      }

      return {
        notice,
        unread: !notice.read_at,
        title: notificationKeys[notice.event_type] ? t(notificationKeys[notice.event_type]) : t("genericNotification"),
        entity: entityLabel(notice, t),
        description,
        createdAt: timestampFormatter.format(new Date(notice.created_at)),
      };
    });
  }, [locale, notifications, t]);

  useEffect(() => {
    if (!closing) return;
    const timeout = window.setTimeout(() => {
      setOpen(false);
      setClosing(false);
    }, 180);
    return () => window.clearTimeout(timeout);
  }, [closing]);

  useEffect(() => {
    if (!open) return;
    const previousOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    panelRef.current?.querySelector<HTMLButtonElement>(".bo-notification-close")?.focus();
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.preventDefault();
        setClosing(true);
        return;
      }
      if (event.key !== "Tab" || !panelRef.current) return;
      const focusable = [...panelRef.current.querySelectorAll<HTMLElement>(
        'button:not([disabled]), a[href], input:not([disabled]), [tabindex]:not([tabindex="-1"])',
      )];
      if (!focusable.length) {
        event.preventDefault();
        panelRef.current.focus();
        return;
      }
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    }
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.body.style.overflow = previousOverflow;
      document.removeEventListener("keydown", onKeyDown);
      returnFocusRef.current?.focus();
    };
  }, [open]);

  function openNotifications(trigger: HTMLElement) {
    returnFocusRef.current = trigger;
    setClosing(false);
    setOpen(true);
  }

  return (
    <NotificationCenterContext.Provider value={{ unreadCount, openNotifications }}>
      {children}
      {open && (
        <div className="bo-notification-overlay" data-state={closing ? "closing" : "open"}>
          <button type="button" className="bo-notification-backdrop" aria-label={t("close")} onClick={() => setClosing(true)} />
          <aside
            ref={panelRef}
            className="bo-notification-drawer"
            role="dialog"
            aria-modal="true"
            aria-labelledby="bo-notification-title"
            tabIndex={-1}
          >
            <header className="bo-notification-header">
              <div>
                <h2 id="bo-notification-title">{t("notifications")}</h2>
                <p>{unreadCount ? `${unreadCount} ${t("unreadNotifications")}` : t("notificationUpdates")}</p>
              </div>
              <div className="bo-notification-header-actions">
                <Button type="button" variant="ghost" size="icon" className="size-9" aria-label={t("markAllRead")} title={t("markAllRead")} onClick={() => markAllRead.mutate()} disabled={!unreadCount || markAllRead.isPending}>
                  <CheckCheck />
                </Button>
                <Button type="button" variant="ghost" size="icon" className="bo-notification-close size-9" aria-label={t("close")} title={t("close")} onClick={() => setClosing(true)}>
                  <X />
                </Button>
              </div>
            </header>
            <div className="bo-notification-list">
              {query.isPending ? (
                <p className="bo-notification-message">{t("loadingMovements")}</p>
              ) : query.isError ? (
                <p className="bo-notification-message is-error" role="alert">{t("notificationsLoadError")}</p>
              ) : notifications.length ? (
                <ul>
                  {formattedNotifications.map(({ notice, unread, title, entity, description, createdAt }) => (
                      <li key={notice.id} className={`bo-notification-item ${unread ? "is-unread" : ""}`}>
                        <span className={`bo-notification-icon ${notice.event_type.includes("deleted") || notice.event_type.includes("archived") || notice.event_type.includes("deactivated") ? "is-warning" : ""}`}>
                          <CircleAlert className="size-4" />
                        </span>
                        <div className="bo-notification-item-content">
                          <p className="bo-notification-item-title">{title}</p>
                          <p className="bo-notification-item-description">{entity}{description ? ` · ${description}` : ""}</p>
                          <p className="bo-notification-item-date">{createdAt}</p>
                          <div className="bo-notification-item-actions">
                            {unread && <Button type="button" variant="ghost" size="sm" className="h-8 px-2 text-xs" onClick={() => markRead.mutate(notice.id)} disabled={markRead.isPending}><Check />{t("markRead")}</Button>}
                            <Button type="button" variant="ghost" size="sm" className="h-8 px-2 text-xs text-zinc-500" onClick={() => deleteOne.mutate(notice.id)} disabled={deleteOne.isPending}><X />{t("dismissNotification")}</Button>
                          </div>
                        </div>
                      </li>
                  ))}
                </ul>
              ) : (
                <div className="bo-notification-empty"><Check className="size-5" />{t("noNotifications")}</div>
              )}
            </div>
            {notifications.length > 0 && (
              <footer className="bo-notification-footer">
                <Button type="button" variant="ghost" size="sm" className="w-full text-zinc-500" onClick={() => deleteAll.mutate()} disabled={deleteAll.isPending}>
                  <Trash2 />{t("clearNotifications")}
                </Button>
              </footer>
            )}
          </aside>
        </div>
      )}
    </NotificationCenterContext.Provider>
  );
}

export function NotificationTrigger({ placement = "header" }: { placement?: "header" | "menu" }) {
  const context = useContext(NotificationCenterContext);
  const { t } = useI18n();
  if (!context) throw new Error("NotificationTrigger must be rendered inside NotificationCenterProvider");
  const { unreadCount, openNotifications } = context;

  function handleClick(event: MouseEvent<HTMLButtonElement>) {
    const details = event.currentTarget.closest("details");
    const returnFocus = details?.querySelector<HTMLElement>("summary") ?? event.currentTarget;
    if (details) details.open = false;
    openNotifications(returnFocus);
  }

  if (placement === "menu") {
    return (
      <Button
        type="button"
        variant="ghost"
        size="sm"
        className="bo-notification-menu-trigger"
        aria-label={`${t("notifications")}${unreadCount ? ` (${unreadCount})` : ""}`}
        onClick={handleClick}
      >
        <Bell />
        <span>{t("notifications")}</span>
        {unreadCount > 0 && <span className="bo-notification-menu-badge">{unreadCount > 99 ? "99+" : unreadCount}</span>}
      </Button>
    );
  }

  return (
    <Button
      type="button"
      variant="ghost"
      size="icon"
      className="relative"
      aria-label={`${t("notifications")}${unreadCount ? ` (${unreadCount})` : ""}`}
      title={t("notifications")}
      onClick={handleClick}
    >
      <Bell />
      {unreadCount > 0 && (
        <span className="bo-notification-badge">
          {unreadCount > 99 ? "99+" : unreadCount}
        </span>
      )}
    </Button>
  );
}

export function NotificationCenter() {
  return (
    <NotificationCenterProvider>
      <NotificationTrigger />
    </NotificationCenterProvider>
  );
}
