import { lazy, Suspense, useEffect, useMemo, useState, type FormEvent } from "react";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Navigate, Route, Routes, useLocation, useNavigate, type Location } from "react-router-dom";
import { toast } from "sonner";
import { dispatchSessionExpired, onSessionExpired } from "./services/session-events";
import type { AdminPage } from "./components/AdminBackoffice";
import type { FinanceView } from "./components/BudgetWorkspace";
import type { FinanceEditor, FinanceSaveInput } from "./components/FinanceEditorPage";
import { ScreenLoading, SessionError, SessionLoading } from "./components/SessionStatus";
import type { ImportRow } from "./components/TransactionImportPage";
import { useI18n, type MessageKey } from "./i18n";
import { authApi, HttpError } from "./services/auth-api";
import { financeApi, type ImportTransactionInput, type ImportTransactionResult } from "./services/finance-api";
import { exportRecurringXlsx, exportTransactionsXlsx } from "./lib/finance-export";
import { ACCOUNT_ROLE, type Account, type BudgetCategory, type BudgetPlanLine, type FinancialAccount, type FinancialTransaction, type TransactionFilters, type UserCreateInput } from "./types";

const AdminBackoffice = lazy(() => import("./components/AdminBackoffice").then((module) => ({ default: module.AdminBackoffice })));
const AdminDashboard = lazy(() => import("./components/AdminBackoffice").then((module) => ({ default: module.AdminDashboard })));
const AdminUsersPage = lazy(() => import("./components/AdminUsersPage").then((module) => ({ default: module.AdminUsersPage })));
const BudgetWorkspace = lazy(() => import("./components/BudgetWorkspace").then((module) => ({ default: module.BudgetWorkspace })));
const FinanceEditorPage = lazy(() => import("./components/FinanceEditorPage").then((module) => ({ default: module.FinanceEditorPage })));
const LoginPage = lazy(() => import("./components/LoginPage").then((module) => ({ default: module.LoginPage })));
const TransactionImportPage = lazy(() => import("./components/TransactionImportPage").then((module) => ({ default: module.TransactionImportPage })));

function errorMessage(error: unknown, translate: (key: MessageKey) => string, fallback: string): string {
  if (error instanceof HttpError) {
    if (error.message in {
      invalid_credentials: true, forbidden: true, invalid_input: true,
      account_conflict: true, account_not_found: true, internal_error: true,
    }) return translate(error.message as MessageKey);
  }
  return fallback;
}

function monthStartKey(date: Date): string {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-01`;
}

function monthFromSearch(search: string): Date | null {
  const value = new URLSearchParams(search).get("month");
  if (!value || !/^\d{4}-\d{2}$/.test(value)) return null;
  const [year, monthIndex] = value.split("-").map(Number);
  return monthIndex >= 1 && monthIndex <= 12 ? new Date(year, monthIndex - 1, 1) : null;
}

function importPayload(row: ImportRow): ImportTransactionInput {
  return {
    line: row.line,
    idempotency_key: row.idempotencyKey,
    account_id: row.account.id,
    category_id: row.kind === "transfer" ? null : row.category?.id ?? null,
    kind: row.kind,
    amount_minor: row.amountMinor,
    budget_exchange_rate_scaled: row.exchangeRateScaled,
    occurred_on: row.date,
    note: row.note,
    transfer_account_id: row.kind === "transfer" ? row.transferAccount?.id ?? null : null,
  };
}

const adminRoutePages: Record<string, AdminPage> = {
  "/admin": "dashboard",
  "/admin/dashboard": "dashboard",
  "/admin/users": "users",
  "/admin/roles": "roles",
  "/admin/permissions": "permissions",
  "/admin/settings": "settings",
  "/admin/budgets": "budgets",
  "/admin/transactions": "movements",
  "/admin/transactions/recurring": "movements",
  "/admin/accounts": "accounts",
  "/admin/reports": "reports",
};

const adminPageRoutes: Record<AdminPage, string> = {
  dashboard: "/admin/dashboard",
  users: "/admin/users",
  roles: "/admin/roles",
  permissions: "/admin/permissions",
  settings: "/admin/settings",
  budgets: "/admin/budgets",
  movements: "/admin/transactions",
  accounts: "/admin/accounts",
  reports: "/admin/reports",
};

function isMonthScopedPath(path: string): boolean {
  return path === "/budgets" || path === "/close"
    || (path.startsWith("/transactions") && !path.startsWith("/transactions/recurring"))
    || path === "/admin/dashboard"
    || path.startsWith("/admin/budgets")
    || (path.startsWith("/admin/transactions") && !path.startsWith("/admin/transactions/recurring"));
}

function financeEditorPath(editor: FinanceEditor, prefix: string): string {
  const id = "item" in editor && editor.item ? encodeURIComponent(editor.item.id) : "";
  if (editor.kind === "category") return editor.item ? `${prefix}/categories/${id}/edit` : `${prefix}/categories/new`;
  if (editor.kind === "account") return editor.item ? `${prefix}/accounts/${id}/edit` : `${prefix}/accounts/new`;
  if (editor.kind === "transaction") return editor.item ? `${prefix}/transactions/${id}/edit` : `${prefix}/transactions/new`;
  if (editor.kind === "recurring") return editor.item
    ? `${prefix}/transactions/recurring/${encodeURIComponent(editor.item.id)}/edit`
    : `${prefix}/transactions/recurring/new`;
  if (editor.kind === "allocation") return `${prefix}/budgets/allocations/${encodeURIComponent(editor.categoryId)}`;
  if (editor.kind === "confirm-archive") return `${prefix}/accounts/${id}/archive`;
  if (editor.kind === "confirm-archive-category") return `${prefix}/categories/${id}/archive`;
  return `${prefix}/transactions/${id}/delete`;
}

export default function App() {
  const { t } = useI18n();
  const queryClient = useQueryClient();
  const [account, setAccount] = useState<Account | null>(null);
  const [checkingSession, setCheckingSession] = useState(true);
  const [sessionError, setSessionError] = useState("");
  const [sessionRetry, setSessionRetry] = useState(0);
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [authError, setAuthError] = useState("");
  const [authBusy, setAuthBusy] = useState(false);
  const location = useLocation();
  const routerNavigate = useNavigate();
  const [routeOverride, setRouteOverride] = useState<Location | null>(null);
  const routeLocation = routeOverride ?? location;
  const pathname = routeLocation.pathname;
  const [userSearch, setUserSearch] = useState("");
  const [userForm, setUserForm] = useState<UserCreateInput>({ display_name: "", email: "", password: "" });
  const [adminError, setAdminError] = useState("");
  const [month, setMonth] = useState(() => monthFromSearch(location.search) ?? new Date());
  const [transactionFilters, setTransactionFilters] = useState<TransactionFilters>({
    query: "", kind: "", account_id: "", category_id: "", tag: "", unclassified: false, unreconciled_only: false, date_from: "", date_to: "", page: 1, page_size: 25,
    sort_by: "date", sort_order: "desc",
  });
  const [financeEditor, setFinanceEditor] = useState<FinanceEditor | null>(null);
  const [importingTransactions, setImportingTransactions] = useState(false);
  const currentMonthKey = monthStartKey(month);
  const isRecurringFinanceRoute = /^\/(?:admin\/)?transactions\/recurring(?:\/|$)/.test(pathname);
  const isFinanceRoute = /^\/(?:budgets|categories|transactions|accounts|reports|close)(?:\/|$)/.test(pathname)
    || /^\/admin\/(?:dashboard|budgets|categories|transactions|accounts|reports)(?:\/|$)/.test(pathname);
  const needsArchivedCategories = /^\/(?:categories|budgets)(?:\/|$)/.test(pathname)
    || /^\/admin\/(?:budgets|categories)(?:\/|$)/.test(pathname);
  const needsArchivedAccounts = /^\/(?:accounts|budgets)(?:\/|$)/.test(pathname)
    || /^\/admin\/(?:accounts|budgets)(?:\/|$)/.test(pathname);
  const transactionEditorId = pathname.match(/\/transactions\/([^/]+)\/(?:edit|delete)$/)?.[1];
  const transactionEditorQuery = useQuery({
    queryKey: ["finance-transaction-editor", currentMonthKey, transactionEditorId],
    enabled: Boolean(account && transactionEditorId),
    queryFn: async ({ signal }) => {
      const filters: TransactionFilters = {
        query: "", kind: "", account_id: "", category_id: "", tag: "", unclassified: false, unreconciled_only: false, date_from: "", date_to: "",
        page: 1, page_size: 100, sort_by: "", sort_order: "desc",
      };
      const first = await financeApi.transactions(currentMonthKey, filters, signal);
      const items = [...first.items];
      for (let page = 2; page <= first.total_pages; page += 1) {
        items.push(...(await financeApi.transactions(currentMonthKey, { ...filters, page }, signal)).items);
      }
      return items.find((item) => item.id === decodeURIComponent(transactionEditorId!)) ?? null;
    },
  });

  function navigate(path: string, replace = false) {
    if (path === pathname) return;
    const params = new URLSearchParams(routeLocation.search);
    if (isMonthScopedPath(path)) params.set("month", monthStartKey(month).slice(0, 7));
    else params.delete("month");
    const search = params.toString();
    const nextSearch = search ? `?${search}` : "";
    setRouteOverride({ ...routeLocation, pathname: path, search: nextSearch });
    routerNavigate({ pathname: path, search: nextSearch }, { replace });
  }

  function navigateAdminPage(page: AdminPage) {
    navigate(adminPageRoutes[page]);
  }

  function navigateUserView(view: FinanceView) {
    const paths: Record<FinanceView, string> = {
      all: "/budgets",
      budgets: "/budgets",
      categories: "/categories",
      movements: "/transactions",
      accounts: "/accounts",
      reports: "/reports",
      close: "/close",
    };
    navigate(paths[view]);
  }

  function openFinanceEditor(editor: FinanceEditor) {
    setFinanceEditor(editor);
    navigate(financeEditorPath(editor, account?.role === ACCOUNT_ROLE.ADMIN ? "/admin" : ""));
  }

  function closeFinanceEditor() {
    setFinanceEditor(null);
    const prefix = account?.role === ACCOUNT_ROLE.ADMIN ? "/admin" : "";
    const path = pathname.includes("/transactions/recurring") ? `${prefix}/transactions/recurring`
      : pathname.includes("/transactions") ? `${prefix}/transactions`
      : pathname.includes("/accounts") ? `${prefix}/accounts`
        : pathname.includes("/categories") || pathname.includes("/budgets") ? `${prefix}/budgets`
          : `${prefix}/budgets`;
    navigate(path || "/budgets");
  }

  useEffect(() => {
    if (routeOverride && location.pathname === routeOverride.pathname && location.search === routeOverride.search) {
      setRouteOverride(null);
    }
  }, [location.pathname, location.search, routeOverride]);

  useEffect(() => {
    const params = new URLSearchParams(routeLocation.search);
    const monthParam = params.get("month");
    if (!isMonthScopedPath(pathname)) {
      if (!monthParam) return;
      params.delete("month");
      const search = params.toString();
      routerNavigate({ pathname, search: search ? `?${search}` : "" }, { replace: true });
      return;
    }
    const parsedMonth = monthFromSearch(routeLocation.search);
    if (parsedMonth) {
      if (monthStartKey(parsedMonth) !== monthStartKey(month)) setMonth(parsedMonth);
      return;
    }
    params.set("month", monthStartKey(month).slice(0, 7));
    routerNavigate({ pathname, search: `?${params.toString()}` }, { replace: true });
  }, [routeLocation.search, month, pathname, routerNavigate]);

  useEffect(() => {
    let mounted = true;
    void authApi.me().then((current) => {
      if (mounted) setAccount(current);
    }).catch((error: unknown) => {
      if (!mounted) return;
      if (error instanceof HttpError && error.status === 401) {
        setAccount(null);
        setSessionError("");
      } else {
        setSessionError(
          error instanceof HttpError && error.status >= 500
            ? t("serverUnavailable")
            : error instanceof TypeError
              ? t("serverUnavailable")
              : errorMessage(error, (key) => t(key), t("sessionCheckFailed")),
        );
      }
    }).finally(() => {
      if (mounted) setCheckingSession(false);
    });
    return () => { mounted = false; };
  }, [sessionRetry, t]);

  useEffect(() => onSessionExpired(() => {
    queryClient.clear();
    setAccount(null);
    setFinanceEditor(null);
    setImportingTransactions(false);
    setAdminError("");
    setPassword("");
    setAuthError(t("sessionExpired"));
  }), [queryClient, t]);

  useEffect(() => {
    if (!account) return;
    let checking = false;
    const verifySession = () => {
      if (checking || document.visibilityState === "hidden") return;
      checking = true;
      void authApi.me().then(() => undefined).catch((error: unknown) => {
        if (error instanceof HttpError && error.status === 401) {
          dispatchSessionExpired();
        }
      }).finally(() => { checking = false; });
    };
    const interval = window.setInterval(verifySession, 30_000);
    document.addEventListener("visibilitychange", verifySession);
    return () => {
      window.clearInterval(interval);
      document.removeEventListener("visibilitychange", verifySession);
    };
  }, [account]);

  const usersQuery = useQuery({
    queryKey: ["admin-users"],
    queryFn: authApi.users,
    enabled: Boolean(account?.permissions.includes("users:read")),
  });
  const users = usersQuery.data ?? [];
  const financeCategoriesQuery = useQuery({
    queryKey: ["finance-categories"],
    queryFn: financeApi.categories,
    enabled: Boolean(account && isFinanceRoute),
  });
  const archivedCategoriesQuery = useQuery({
    queryKey: ["finance-categories", "archived"],
    queryFn: financeApi.archivedCategories,
    enabled: Boolean(account && isFinanceRoute && needsArchivedCategories),
  });
  const financialAccountsQuery = useQuery({
    queryKey: ["finance-accounts"],
    queryFn: financeApi.accounts,
    enabled: Boolean(account && isFinanceRoute),
  });
  const archivedAccountsQuery = useQuery({
    queryKey: ["finance-accounts", "archived"],
    queryFn: financeApi.archivedAccounts,
    enabled: Boolean(account && isFinanceRoute && needsArchivedAccounts),
  });
  const monthOverviewQuery = useQuery({
    queryKey: ["finance-month", currentMonthKey],
    queryFn: ({ signal }) => financeApi.month(currentMonthKey, signal),
    enabled: Boolean(account && isFinanceRoute),
    placeholderData: keepPreviousData,
  });
  const recurringTransactionsQuery = useQuery({
    queryKey: ["finance-recurring"],
    queryFn: financeApi.recurringTransactions,
    enabled: Boolean(account && isRecurringFinanceRoute),
  });
  const financeCategories = financeCategoriesQuery.data ?? [];
  const archivedCategories = archivedCategoriesQuery.data ?? [];
  const financialAccounts = financialAccountsQuery.data ?? [];
  const archivedAccounts = archivedAccountsQuery.data ?? [];
  const overview = monthOverviewQuery.data ?? null;
  const recurringTransactions = recurringTransactionsQuery.data ?? [];
  const recurringEditorMatch = pathname.match(/^(?:\/admin)?\/transactions\/recurring\/([^/]+)\/edit$/);
  const editorMatch = pathname.match(/^(?:\/admin)?\/(categories|accounts|transactions|budgets)(?:\/([^/]+))?(?:\/([^/]+))?$/);
  const editorResource = editorMatch?.[1];
  const editorPart = editorMatch?.[2];
  const editorAction = editorMatch?.[3];
  const editorId = editorResource === "budgets" && editorPart === "allocations" ? editorAction : editorPart;
  const routedFinanceEditor: FinanceEditor | null = (() => {
    if (editorResource === "categories" && editorPart === "new") return { kind: "category" };
    if (editorResource === "accounts" && editorPart === "new") return { kind: "account" };
    if (editorResource === "transactions" && editorPart === "new") return { kind: "transaction" };
    if (editorResource === "transactions" && editorPart === "recurring" && editorAction === "new") return { kind: "recurring" };
    if (recurringEditorMatch) {
      const item = recurringTransactions.find((recurring) => recurring.id === decodeURIComponent(recurringEditorMatch[1]));
      if (item) return { kind: "recurring", item };
    }
    if (editorResource === "categories" && editorId) {
      const item = financeCategories.find((category) => category.id === decodeURIComponent(editorId));
      if (item && editorAction === "edit") return { kind: "category", item };
      if (item && editorAction === "archive") return { kind: "confirm-archive-category", item };
    }
    if (editorResource === "accounts" && editorId) {
      const item = financialAccounts.find((financialAccount) => financialAccount.id === decodeURIComponent(editorId));
      if (item && editorAction === "edit") return { kind: "account", item };
      if (item && editorAction === "archive") return { kind: "confirm-archive", item };
    }
    if (editorResource === "transactions" && editorId) {
      const item = transactionEditorQuery.data;
      if (item && editorAction === "edit") return { kind: "transaction", item };
      if (item && editorAction === "delete") return { kind: "confirm-delete", item };
    }
    if (editorResource === "budgets" && editorPart === "allocations" && editorId) {
      const line = overview?.categories.find((categoryLine) => categoryLine.category.id === decodeURIComponent(editorId));
      if (line) return { kind: "allocation", categoryId: line.category.id, amountMinor: line.planned_minor };
    }
    return null;
  })();
  const isRecurringListRoute = /^\/(?:admin\/)?transactions\/recurring\/?$/.test(pathname);
  const isFinanceEditorRoute = !isRecurringListRoute
    && /^(?:\/admin)?\/(?:categories|accounts|transactions|budgets)\//.test(pathname);
  const activeFinanceEditor = isFinanceEditorRoute ? financeEditor ?? routedFinanceEditor : null;
  const createUserMutation = useMutation({
    mutationFn: authApi.createUser,
    onSuccess: async () => {
      setUserForm({ display_name: "", email: "", password: "" });
      setAdminError("");
      await queryClient.invalidateQueries({ queryKey: ["admin-users"] });
      toast.success(t("userCreated"));
      navigateAdminPage("users");
    },
    onError: (error: unknown) => setAdminError(errorMessage(error, (key) => t(key), t("userCreateError"))),
  });
  const toggleUserMutation = useMutation({
    mutationFn: (user: Account) => authApi.setActive(user.id, !user.active),
    onSuccess: async (_data, user) => {
      setAdminError("");
      await queryClient.invalidateQueries({ queryKey: ["admin-users"] });
      toast.success(t(user.active ? "noticeUserDeactivated" : "noticeUserActivated"));
    },
    onError: (error: unknown) => setAdminError(errorMessage(error, (key) => t(key), t("userUpdateError"))),
  });
  const updateUserMutation = useMutation({
    mutationFn: ({ user, input }: {
      user: Account;
      input: { display_name: string; email: string };
    }) => authApi.updateUser(user.id, input),
    onSuccess: async () => {
      setAdminError("");
      await queryClient.invalidateQueries({ queryKey: ["admin-users"] });
      toast.success(t("userDetailsUpdated"));
    },
    onError: (error: unknown) => setAdminError(errorMessage(error, (key) => t(key), t("userUpdateError"))),
  });
  const toggleRecurringMutation = useMutation({
    mutationFn: ({ id, paused }: { id: string; paused: boolean }) =>
      financeApi.setRecurringPaused(id, paused),
    onSuccess: async (_data, variables) => {
      await queryClient.invalidateQueries({ queryKey: ["finance-recurring"] });
      toast.success(t(variables.paused ? "recurringPausedSuccess" : "recurringResumedSuccess"));
    },
  });

  const visibleUsers = useMemo(() => users.filter((user) =>
    `${user.display_name} ${user.email}`.toLowerCase().includes(userSearch.toLowerCase()),
  ), [users, userSearch]);

  async function submitLogin(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setAuthError("");
    setAuthBusy(true);
    try {
      const authenticated = await authApi.login(email, password);
      setAccount(authenticated);
      setPassword("");
      navigate(authenticated.role === ACCOUNT_ROLE.ADMIN ? "/admin/dashboard" : "/budgets", true);
    } catch (error) {
      setAuthError(errorMessage(error, (key) => t(key), t("genericError")));
    } finally {
      setAuthBusy(false);
    }
  }

  async function logout() {
    try {
      await authApi.logout();
    } finally {
      queryClient.clear();
      setAccount(null);
      navigate("/login", true);
    }
  }

  async function createUser(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setAdminError("");
    createUserMutation.mutate(userForm);
  }

  function toggleUserActive(user: Account) {
    setAdminError("");
    toggleUserMutation.mutate(user);
  }

  async function saveFinanceEditor(input: FinanceSaveInput) {
    let successMessage: MessageKey;
    if (input.kind === "category") {
      if (input.item) {
        await financeApi.updateCategory(input.item.id, { name: input.name.trim(), color: input.color });
      } else {
        await financeApi.createCategory({ name: input.name.trim(), kind: input.categoryKind, color: input.color, parent_id: input.parentId || null });
      }
      await queryClient.invalidateQueries({ queryKey: ["finance-categories"] });
      await queryClient.invalidateQueries({ queryKey: ["finance-categories", "archived"] });
      await reloadMonth();
      successMessage = input.item ? "categoryUpdated" : "categoryCreated";
    } else if (input.kind === "account") {
      if (input.item) {
        await financeApi.updateAccount(input.item.id, { name: input.name.trim(), opening_balance_minor: input.openingBalanceMinor });
      } else {
        await financeApi.createAccount({ name: input.name.trim(), currency: input.currencyCode, opening_balance_minor: input.openingBalanceMinor });
      }
      await queryClient.invalidateQueries({ queryKey: ["finance-accounts"] });
      await queryClient.invalidateQueries({ queryKey: ["finance-transactions"] });
      await queryClient.invalidateQueries({ queryKey: ["financial-alerts"] });
      successMessage = input.item ? "accountUpdated" : "accountCreated";
    } else if (input.kind === "allocation") {
      const allocations = (overview?.categories ?? []).filter((line) => !line.category.archived).map((line) => ({
        category_id: line.category.id,
        planned_minor: line.category.id === input.categoryId ? input.amountMinor : line.planned_minor,
      }));
      if (!allocations.some((item) => item.category_id === input.categoryId)) allocations.push({ category_id: input.categoryId, planned_minor: input.amountMinor });
      await financeApi.saveAllocations(`${month.getFullYear()}-${String(month.getMonth() + 1).padStart(2, "0")}-01`, allocations);
      await reloadMonth();
      successMessage = "budgetUpdated";
    } else if (input.kind === "recurring") {
      const recurringInput = {
        account_id: input.accountId,
        category_id: input.transactionKind === "transfer" ? null : input.categoryId || null,
        kind: input.transactionKind,
        amount_minor: input.amountMinor,
        budget_exchange_rate_scaled: input.exchangeRateScaled,
        occurred_on: input.date,
        note: input.note,
        transfer_account_id: input.transactionKind === "transfer" ? input.transferAccountId : null,
        frequency: input.frequency,
      };
      if (input.item) await financeApi.updateRecurringTransaction(input.item.id, recurringInput);
      else await financeApi.createRecurringTransaction(recurringInput);
      await queryClient.invalidateQueries({ queryKey: ["finance-recurring"] });
      successMessage = input.item ? "recurringUpdated" : "recurringCreated";
    } else {
      const payload = {
        account_id: input.accountId,
        category_id: input.transactionKind === "transfer" ? null : input.categoryId || null,
        kind: input.transactionKind,
        amount_minor: input.amountMinor,
        budget_exchange_rate_scaled: input.exchangeRateScaled,
        occurred_on: input.date,
        note: input.note,
        transfer_account_id: input.transactionKind === "transfer" ? input.transferAccountId : null,
        tags: input.tags,
      };
      if (input.item) await financeApi.updateTransaction(input.item.id, payload);
      else await financeApi.createTransaction(payload);
      await reloadMonth();
      successMessage = input.item ? "transactionUpdated" : "transactionCreated";
    }
    closeFinanceEditor();
    toast.success(t(successMessage));
  }

  async function confirmFinanceAction() {
    if (activeFinanceEditor?.kind === "confirm-archive") {
      await financeApi.archiveAccount(activeFinanceEditor.item.id);
      await queryClient.invalidateQueries({ queryKey: ["finance-accounts"] });
      await queryClient.invalidateQueries({ queryKey: ["finance-accounts", "archived"] });
      await queryClient.invalidateQueries({ queryKey: ["financial-alerts"] });
      setTransactionFilters((current) => current.account_id === activeFinanceEditor.item.id ? { ...current, account_id: "", page: 1 } : current);
      toast.success(t("accountArchived"));
    } else if (activeFinanceEditor?.kind === "confirm-archive-category") {
      await financeApi.archiveCategory(activeFinanceEditor.item.id);
      await queryClient.invalidateQueries({ queryKey: ["finance-categories"] });
      await queryClient.invalidateQueries({ queryKey: ["finance-categories", "archived"] });
      await reloadMonth();
      toast.success(t("categoryArchived"));
    } else if (activeFinanceEditor?.kind === "confirm-delete") {
      await financeApi.deleteTransaction(activeFinanceEditor.item.id);
      await reloadMonth();
      toast.success(t("transactionDeleted"));
    }
    closeFinanceEditor();
  }

  async function restoreArchivedAccount(item: FinancialAccount) {
    await financeApi.restoreAccount(item.id);
    await queryClient.invalidateQueries({ queryKey: ["finance-accounts"] });
    await queryClient.invalidateQueries({ queryKey: ["finance-accounts", "archived"] });
    await queryClient.invalidateQueries({ queryKey: ["financial-alerts"] });
    toast.success(t("accountRestored"));
  }

  async function restoreArchivedCategory(item: BudgetCategory) {
    await financeApi.restoreCategory(item.id);
    await queryClient.invalidateQueries({ queryKey: ["finance-categories"] });
    await queryClient.invalidateQueries({ queryKey: ["finance-categories", "archived"] });
    await reloadMonth();
    toast.success(t("categoryRestored"));
  }

  async function exportFilteredTransactions(selectedIds?: string[]) {
    const monthKey = `${month.getFullYear()}-${String(month.getMonth() + 1).padStart(2, "0")}-01`;
    const filters = { ...transactionFilters, page: 1, page_size: 100 };
    const firstPage = await financeApi.transactions(monthKey, filters);
    const rows: FinancialTransaction[] = [...firstPage.items];
    for (let page = 2; page <= firstPage.total_pages; page += 1) {
      const result = await financeApi.transactions(monthKey, { ...filters, page });
      rows.push(...result.items);
    }
    await exportTransactionsXlsx(rows, monthKey, selectedIds, t);
    toast.success(t("exportCompleted"));
  }

  async function exportRecurringTransactions(selectedIds?: string[]) {
    await exportRecurringXlsx(recurringTransactions, financialAccounts, financeCategories, selectedIds, t);
    toast.success(t("exportCompleted"));
  }

  async function reloadMonth() {
    await queryClient.invalidateQueries({ queryKey: ["finance-month", currentMonthKey] });
    await queryClient.invalidateQueries({ queryKey: ["finance-transactions"] });
    await queryClient.invalidateQueries({ queryKey: ["savings-goals"] });
    await queryClient.invalidateQueries({ queryKey: ["financial-alerts"] });
  }

  async function copyPreviousMonthPlan(targetMonth: string, sourcePlan: BudgetPlanLine[]) {
    const plannedByCategory = new Map(sourcePlan.map((line) => [line.category.id, line.planned_minor]));
    const allocations = financeCategories
      .filter((category) => !category.archived && (category.kind === "expense" || category.kind === "savings"))
      .map((category) => ({
        category_id: category.id,
        planned_minor: plannedByCategory.get(category.id) ?? 0,
      }));
    await financeApi.saveAllocations(targetMonth, allocations);
    await queryClient.invalidateQueries({ queryKey: ["finance-month", targetMonth] });
    await queryClient.invalidateQueries({ queryKey: ["financial-alerts"] });
    toast.success(t("copyPlanSuccess"));
  }

  async function findImportDuplicates(rows: ImportRow[]): Promise<number[]> {
    if (rows.length === 0) return [];
    const candidates = rows.map(importPayload);
    const duplicateLines: number[] = [];
    for (let index = 0; index < candidates.length; index += 250) {
      duplicateLines.push(...await financeApi.findImportDuplicates(candidates.slice(index, index + 250)));
    }
    return duplicateLines;
  }

  async function importTransactions(rows: ImportTransactionInput[]): Promise<ImportTransactionResult[]> {
    return financeApi.importTransactions(rows);
  }

  async function processRecurringTransaction(id: string, action: "record" | "skip") {
    await financeApi.processRecurringTransaction(id, action);
    await queryClient.invalidateQueries({ queryKey: ["finance-recurring"] });
    if (action === "record") await reloadMonth();
    toast.success(t(action === "record" ? "recurringRecorded" : "recurringSkipped"));
  }

  async function toggleRecurringPaused(id: string, paused: boolean) {
    await toggleRecurringMutation.mutateAsync({ id, paused });
  }

  function renderFinanceWorkspace(currentAccount: Account, embedded = false, view: FinanceView = "all", onNavigateView?: (view: FinanceView) => void) {
    if (isFinanceEditorRoute && !activeFinanceEditor) return <div className="finance-form-error" role="alert">{t("financeEditorNotFound")}</div>;
    if (importingTransactions) return <TransactionImportPage
      accountId={currentAccount.id}
      accounts={financialAccounts}
      categories={financeCategories}
      currency={overview?.currency ?? "EUR"}
      onBack={() => { setImportingTransactions(false); void reloadMonth(); }}
      onFindDuplicates={findImportDuplicates}
      onImport={importTransactions}
    />;
    if (activeFinanceEditor) {
      const editorPage = <FinanceEditorPage
        key={`${activeFinanceEditor.kind}-${"item" in activeFinanceEditor ? activeFinanceEditor.item?.id ?? "" : "categoryId" in activeFinanceEditor ? activeFinanceEditor.categoryId : ""}`}
        editor={activeFinanceEditor}
        accounts={financialAccounts}
        categories={financeCategories}
        currency={overview?.currency ?? "EUR"}
        onBack={closeFinanceEditor}
        onSave={saveFinanceEditor}
        onConfirm={confirmFinanceAction}
      />;
      return embedded ? editorPage : <div className="user-shell finance-editor-shell" data-sidebar-collapsed="false">
        <main className="user-main"><div className="budget-content">{editorPage}</div></main>
      </div>;
    }
    return <BudgetWorkspace
      account={currentAccount}
      categories={overview?.categories ?? []}
      allCategories={financeCategories}
      accounts={financialAccounts}
      archivedAccounts={archivedAccounts}
      archivedCategories={archivedCategories}
      recurringTransactions={recurringTransactions}
      transactionFilters={transactionFilters}
       onTransactionFiltersChange={(update) => setTransactionFilters((current) => ({ ...current, ...update, page: 1 }))}
       onTransactionPageChange={(page) => setTransactionFilters((current) => ({ ...current, page }))}
        onOpenMovements={() => {
           if (embedded && currentAccount.role === ACCOUNT_ROLE.ADMIN) navigateAdminPage("movements");
          else if (pathname === "/close") navigate("/transactions");
          else requestAnimationFrame(() => document.getElementById("transaction-history")?.scrollIntoView({ behavior: "smooth" }));
        }}
        onOpenUnclassified={() => {
          setTransactionFilters((current) => ({ ...current, unclassified: true, unreconciled_only: false, page: 1 }));
          if (embedded && currentAccount.role === ACCOUNT_ROLE.ADMIN) navigateAdminPage("movements");
          else navigate("/transactions");
        }}
        onOpenUnreconciled={() => {
          setTransactionFilters((current) => ({ ...current, unclassified: false, unreconciled_only: true, page: 1 }));
          if (embedded && currentAccount.role === ACCOUNT_ROLE.ADMIN) navigateAdminPage("movements");
          else navigate("/transactions");
        }}
        onOpenBudgets={() => {
          if (embedded && currentAccount.role === ACCOUNT_ROLE.ADMIN) navigateAdminPage("budgets");
          else navigate("/budgets");
        }}
       incomeMinor={overview?.income_minor ?? 0}
        expenseMinor={overview?.expense_minor ?? 0}
        unconvertedTransactionsCount={overview?.unconverted_transactions_count ?? 0}
       currency={overview?.currency ?? "EUR"}
       overview={overview}
       month={month}
       onMoveMonth={(offset) => {
         const nextMonth = new Date(month.getFullYear(), month.getMonth() + offset, 1);
         const params = new URLSearchParams(routeLocation.search);
         params.set("month", monthStartKey(nextMonth).slice(0, 7));
         setMonth(nextMonth);
         const search = `?${params.toString()}`;
         setRouteOverride({ ...routeLocation, pathname, search });
         routerNavigate({ pathname, search }, { replace: true });
         setTransactionFilters((current) => ({ ...current, date_from: "", date_to: "", page: 1 }));
       }}
      onAddCategory={() => openFinanceEditor({ kind: "category" })}
      onEditCategory={(item) => openFinanceEditor({ kind: "category", item })}
      onArchiveCategory={(item) => openFinanceEditor({ kind: "confirm-archive-category", item })}
      onRestoreCategory={async (item) => restoreArchivedCategory(item)}
      onAddAccount={() => openFinanceEditor({ kind: "account" })}
      onEditAccount={(item) => openFinanceEditor({ kind: "account", item })}
      onArchiveAccount={(item) => openFinanceEditor({ kind: "confirm-archive", item })}
      onRestoreAccount={async (item) => restoreArchivedAccount(item)}
      onEditAllocation={(categoryId, amountMinor) => openFinanceEditor({ kind: "allocation", categoryId, amountMinor })}
      onCopyPreviousMonthPlan={copyPreviousMonthPlan}
      onAddTransaction={() => openFinanceEditor({ kind: "transaction" })}
      onEditTransaction={(item) => openFinanceEditor({ kind: "transaction", item })}
      onDeleteTransaction={(item) => openFinanceEditor({ kind: "confirm-delete", item })}
       onExportTransactions={exportFilteredTransactions}
       onExportRecurringTransactions={exportRecurringTransactions}
      onImportTransactions={() => setImportingTransactions(true)}
       transactionSection={pathname.includes("/transactions/recurring") ? "recurring" : "transactions"}
       onNavigateTransactionSection={(section) => navigate(`${embedded ? "/admin" : ""}/transactions${section === "recurring" ? "/recurring" : ""}`)}
       onAddRecurringTransaction={() => openFinanceEditor({ kind: "recurring" })}
       onEditRecurringTransaction={(item) => openFinanceEditor({ kind: "recurring", item })}
      onRecordRecurringTransaction={(id) => processRecurringTransaction(id, "record")}
      onSkipRecurringTransaction={(id) => processRecurringTransaction(id, "skip")}
      onToggleRecurring={(id, paused) => toggleRecurringPaused(id, paused)}
      recurringUpdatePending={toggleRecurringMutation.isPending}
      onLogout={() => void logout()}
      embedded={embedded}
      view={view}
      onNavigateView={onNavigateView}
    />;
  }

  if (checkingSession) return <SessionLoading />;
  if (sessionError) return <SessionError error={sessionError} onRetry={() => {
    setCheckingSession(true);
    setSessionError("");
    setSessionRetry((current) => current + 1);
  }} />;

  if (!account) {
    return <Routes location={routeLocation}>
      <Route path="/login" element={<Suspense fallback={<ScreenLoading />}>
        <LoginPage
          email={email}
          password={password}
          error={authError}
          busy={authBusy}
          onEmailChange={setEmail}
          onPasswordChange={setPassword}
          onSubmit={(event) => void submitLogin(event)}
        />
      </Suspense>} />
      <Route path="*" element={<Navigate to="/login" replace />} />
    </Routes>;
  }

  if (transactionEditorId && transactionEditorQuery.isPending) return <ScreenLoading />;

  if (account.role === ACCOUNT_ROLE.ADMIN) {
    const adminFinanceView = (page: AdminPage): FinanceView | null =>
      page === "budgets" || page === "movements" || page === "accounts" || page === "reports" ? page : null;
    const renderUsersPage = (mode: "list" | "create" | "view" | "edit", accessSection: "users" | "roles" | "permissions" = "users") => <AdminUsersPage
      key={`${mode}:${pathname}`}
      mode={mode}
      accessSection={accessSection}
      onAccessSectionChange={(section) => navigateAdminPage(section)}
      accountId={account.id}
      permissions={account.permissions}
      users={visibleUsers}
      allUsers={users}
      search={userSearch}
      onSearchChange={setUserSearch}
      form={userForm}
      onFormChange={setUserForm}
      error={adminError || (usersQuery.isError ? errorMessage(usersQuery.error, (key) => t(key), t("usersLoadError")) : "")}
      loading={usersQuery.isPending}
      creating={createUserMutation.isPending}
      updatingUser={toggleUserMutation.isPending}
      onCreate={(event) => void createUser(event)}
      onToggleActive={toggleUserActive}
      onUpdateUser={(user, input) => updateUserMutation.mutateAsync({ user, input }).then(() => undefined)}
      savingUser={updateUserMutation.isPending}
      onNavigateCreate={() => { setAdminError(""); navigate("/admin/users/new"); }}
      onNavigateList={() => navigateAdminPage("users")}
      onNavigateUser={(userId, action) => navigate(`/admin/users/${encodeURIComponent(userId)}${action === "edit" ? "/edit" : ""}`)}
    />;
    const renderAdminPage = (page: AdminPage) => {
      if (page === "dashboard") return <AdminDashboard
        accountId={account.id}
        overview={overview}
        month={month}
        onNavigate={navigateAdminPage}
        onSelectCategory={(categoryId) => setTransactionFilters((current) => ({ ...current, category_id: categoryId, page: 1 }))}
      />;
      if (page === "users") return renderUsersPage("list");
      if (page === "roles" || page === "permissions") return renderUsersPage("list", page);
      const view = adminFinanceView(page);
      return view ? renderFinanceWorkspace(account, true, view) : null;
    };

    const activeAdminPage: AdminPage = adminRoutePages[pathname]
      ?? (pathname.startsWith("/admin/users/") ? "users"
        : pathname.startsWith("/admin/transactions/") ? "movements"
          : pathname.startsWith("/admin/accounts/") ? "accounts"
            : pathname.startsWith("/admin/categories/") || pathname.startsWith("/admin/budgets/") ? "budgets"
              : "dashboard");
    return <Suspense fallback={<ScreenLoading />}>
      <AdminBackoffice
        account={account}
        users={users}
        page={activeAdminPage}
        onPageChange={navigateAdminPage}
        onSearchUsers={(query) => { setUserSearch(query); navigateAdminPage("users"); }}
        onLogout={() => void logout()}
      >
        <Routes location={routeLocation}>
          <Route path="/admin" element={<Navigate to="/admin/dashboard" replace />} />
          {Object.entries(adminRoutePages)
            .filter(([path]) => path !== "/admin" && path !== "/admin/users")
            .map(([path, page]) => <Route key={path} path={path} element={renderAdminPage(page)} />)}
      <Route path="/admin/users" element={renderUsersPage("list")} />
          <Route path="/admin/users/new" element={account.permissions.includes("users:write") ? renderUsersPage("create") : <Navigate to="/admin/users" replace />} />
          <Route path="/admin/users/:userId/edit" element={account.permissions.includes("users:write") ? renderUsersPage("edit") : <Navigate to="/admin/users" replace />} />
          <Route path="/admin/users/:userId" element={renderUsersPage("view")} />
          <Route path="/admin/transactions/*" element={renderAdminPage("movements")} />
          <Route path="/admin/accounts/*" element={renderAdminPage("accounts")} />
          <Route path="/admin/categories/*" element={renderAdminPage("budgets")} />
          <Route path="/admin/budgets/allocations/*" element={renderAdminPage("budgets")} />
          <Route path="*" element={<Navigate to="/admin/dashboard" replace />} />
        </Routes>
      </AdminBackoffice>
    </Suspense>;
  }

  const renderUserRoute = (view: FinanceView) => <Suspense fallback={<ScreenLoading />}>
    {renderFinanceWorkspace(account, false, view, navigateUserView)}
  </Suspense>;
  return <Routes location={routeLocation}>
    <Route path="/budgets" element={renderUserRoute("budgets")} />
    <Route path="/budgets/allocations/*" element={renderUserRoute("budgets")} />
    <Route path="/categories/*" element={renderUserRoute("categories")} />
    <Route path="/transactions/*" element={renderUserRoute("movements")} />
    <Route path="/accounts/*" element={renderUserRoute("accounts")} />
    <Route path="/reports" element={renderUserRoute("reports")} />
    <Route path="/close" element={renderUserRoute("close")} />
    <Route path="*" element={<Navigate to="/budgets" replace />} />
  </Routes>;
}
