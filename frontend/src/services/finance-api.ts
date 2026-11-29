import type { BudgetCategory, CashFlowForecast, CategoryKind, Debt, DebtPlan, FinancialAccount, FinancialAlertSettings, FinancialAlertSnapshot, FinancialReport, MonthOverview, RecurringTransaction, SavingsGoal, TransactionClassificationRule, TransactionFilters, TransactionPage, Workspace } from "../types";
import { notifySessionExpired } from "./session-events";
import { requestSignal } from "./request-signal";

export class FinanceApiError extends Error {
  constructor(message: string, readonly status: number) {
    super(message);
  }
}

export interface ImportTransactionInput {
  line: number;
  idempotency_key: string;
  account_id: string;
  category_id: string | null;
  kind: "income" | "expense" | "transfer";
  amount_minor: number;
  budget_exchange_rate_scaled: number | null;
  occurred_on: string;
  note: string;
  transfer_account_id: string | null;
}

export interface ImportTransactionResult {
  line: number;
  status: "imported" | "duplicate" | "invalid" | "failed";
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`/api/v1${path}`, {
    credentials: "same-origin",
    ...init,
    signal: requestSignal(init?.signal ?? undefined),
    headers: {
      ...(init?.body ? { "Content-Type": "application/json" } : {}),
      ...init?.headers,
    },
  });
  if (response.status === 204) return undefined as T;
  const body = await response.json().catch(() => ({})) as { error?: string };
  if (!response.ok) {
    notifySessionExpired(path, response.status);
    throw new FinanceApiError(body.error || `Request failed (${response.status}).`, response.status);
  }
  return body as T;
}

export const financeApi = {
  workspace: () => request<Workspace>("/workspace"),
  categories: () => request<BudgetCategory[]>("/finance/categories"),
  archivedCategories: () => request<BudgetCategory[]>("/finance/categories/archived"),
  restoreCategory: (id: string) => request<void>(`/finance/categories/${encodeURIComponent(id)}/restore`, {
    method: "POST",
  }),
  createCategory: (input: {
    name: string;
    kind: CategoryKind;
    color: string;
    parent_id?: string | null;
  }) => request<BudgetCategory>("/finance/categories", {
    method: "POST",
    body: JSON.stringify(input),
  }),
  updateCategory: (id: string, input: { name: string; color: string }) =>
    request<BudgetCategory>(`/finance/categories/${encodeURIComponent(id)}`, {
      method: "PATCH",
      body: JSON.stringify(input),
    }),
  archiveCategory: (id: string) => request<void>(`/finance/categories/${encodeURIComponent(id)}`, {
    method: "DELETE",
  }),
  accounts: () => request<FinancialAccount[]>("/finance/accounts"),
  archivedAccounts: () => request<FinancialAccount[]>("/finance/accounts/archived"),
  restoreAccount: (id: string) => request<void>(`/finance/accounts/${encodeURIComponent(id)}/restore`, {
    method: "POST",
  }),
  createAccount: (input: {
    name: string;
    currency: string;
    opening_balance_minor: number;
  }) => request<FinancialAccount>("/finance/accounts", {
    method: "POST",
    body: JSON.stringify(input),
  }),
  updateAccount: (id: string, input: { name: string; opening_balance_minor: number }) =>
    request<FinancialAccount>(`/finance/accounts/${encodeURIComponent(id)}`, {
      method: "PATCH",
      body: JSON.stringify(input),
    }),
  archiveAccount: (id: string) => request<void>(`/finance/accounts/${encodeURIComponent(id)}`, {
    method: "DELETE",
  }),
  month: (month: string, signal?: AbortSignal) => request<MonthOverview>(`/finance/month?month=${encodeURIComponent(month)}`, { signal }),
  savingsGoals: () => request<SavingsGoal[]>("/finance/savings-goals"),
  createSavingsGoal: (input: { name: string; category_id: string; target_minor: number; monthly_contribution_minor: number; target_date: string | null }) =>
    request<SavingsGoal>("/finance/savings-goals", { method: "POST", body: JSON.stringify(input) }),
  updateSavingsGoal: (id: string, input: { name: string; category_id: string; target_minor: number; monthly_contribution_minor: number; target_date: string | null }) =>
    request<SavingsGoal>(`/finance/savings-goals/${encodeURIComponent(id)}`, { method: "PATCH", body: JSON.stringify(input) }),
  deleteSavingsGoal: (id: string) =>
    request<void>(`/finance/savings-goals/${encodeURIComponent(id)}`, { method: "DELETE" }),
  debts: () => request<Debt[]>("/finance/debts"),
  saveDebt: (input: Omit<Debt, "id" | "currency">, id?: string) =>
    request<Debt>(id ? `/finance/debts/${encodeURIComponent(id)}` : "/finance/debts", {
      method: id ? "PUT" : "POST",
      body: JSON.stringify(input),
    }),
  deleteDebt: (id: string) =>
    request<void>(`/finance/debts/${encodeURIComponent(id)}`, { method: "DELETE" }),
  debtPlan: (monthlyExtraMinor: number, signal?: AbortSignal) =>
    request<DebtPlan>(`/finance/debt-plan?monthly_extra_minor=${monthlyExtraMinor}`, { signal }),
  report: (filters: { date_from: string; date_to: string; account_id?: string; category_id?: string }, signal?: AbortSignal) => {
    const params = new URLSearchParams({ date_from: filters.date_from, date_to: filters.date_to });
    if (filters.account_id) params.set("account_id", filters.account_id);
    if (filters.category_id) params.set("category_id", filters.category_id);
    return request<FinancialReport>(`/finance/reports?${params}`, { signal });
  },
  cashFlowForecast: (days: 30 | 60 | 90, signal?: AbortSignal) =>
    request<CashFlowForecast>(`/finance/cash-flow?days=${days}`, { signal }),
  financialAlertSettings: () =>
    request<FinancialAlertSettings>("/finance/alert-settings"),
  financialAlerts: (month: string, signal?: AbortSignal) =>
    request<FinancialAlertSnapshot>(`/finance/alerts?month=${encodeURIComponent(month)}`, { signal }),
  saveFinancialAlertSettings: (settings: FinancialAlertSettings) =>
    request<FinancialAlertSettings>("/finance/alert-settings", {
      method: "PUT",
      body: JSON.stringify(settings),
    }),
  transactions: (month: string, filters: TransactionFilters, signal?: AbortSignal) => {
    const params = new URLSearchParams({
      month,
      page: String(filters.page),
      page_size: String(filters.page_size),
      sort_by: filters.sort_by,
      sort_order: filters.sort_order,
    });
    if (filters.query.trim()) params.set("query", filters.query.trim());
    if (filters.kind) params.set("kind", filters.kind);
    if (filters.account_id) params.set("account_id", filters.account_id);
    if (filters.category_id) params.set("category_id", filters.category_id);
    if (filters.tag.trim()) params.set("tag", filters.tag.trim());
    if (filters.unclassified) params.set("unclassified", "true");
    if (filters.unreconciled_only) params.set("unreconciled", "true");
    if (filters.date_from) params.set("date_from", filters.date_from);
    if (filters.date_to) params.set("date_to", filters.date_to);
    return request<TransactionPage>(`/finance/transactions?${params}`, { signal });
  },
  saveAllocations: (month: string, allocations: { category_id: string; planned_minor: number }[]) =>
    request<void>("/finance/allocations", {
      method: "POST",
      body: JSON.stringify({ month, allocations }),
    }),
  classificationRules: () => request<TransactionClassificationRule[]>("/finance/classification-rules"),
  saveClassificationRule: (input: {
    kind: "income" | "expense";
    match_text: string;
    category_id: string;
    enabled?: boolean;
  }, id?: string) => request<TransactionClassificationRule>(
    `/finance/classification-rules${id ? `/${encodeURIComponent(id)}` : ""}`,
    { method: id ? "PATCH" : "POST", body: JSON.stringify(input) },
  ),
  deleteClassificationRule: (id: string) =>
    request<void>(`/finance/classification-rules/${encodeURIComponent(id)}`, { method: "DELETE" }),
  createTransaction: (input: {
    account_id: string;
    category_id: string | null;
    kind: "income" | "expense" | "transfer";
    amount_minor: number;
    budget_exchange_rate_scaled: number | null;
    occurred_on: string;
    note: string;
    transfer_account_id: string | null;
    tags: string[];
  }) => request("/finance/transactions", { method: "POST", body: JSON.stringify(input) }),
  findImportDuplicates: (transactions: ImportTransactionInput[]) =>
    request<number[]>("/finance/transactions/import/duplicates", {
      method: "POST",
      body: JSON.stringify({ transactions }),
    }),
  importTransactions: (transactions: ImportTransactionInput[]) =>
    request<ImportTransactionResult[]>("/finance/transactions/import", {
      method: "POST",
      body: JSON.stringify({ transactions }),
    }),
  updateTransaction: (id: string, input: {
    account_id: string;
    category_id: string | null;
    kind: "income" | "expense" | "transfer";
    amount_minor: number;
    budget_exchange_rate_scaled: number | null;
    occurred_on: string;
    note: string;
    transfer_account_id: string | null;
    tags: string[];
  }) => request(`/finance/transactions/${encodeURIComponent(id)}`, {
    method: "PATCH",
    body: JSON.stringify(input),
  }),
  deleteTransaction: (id: string) => request<void>(`/finance/transactions/${encodeURIComponent(id)}`, {
    method: "DELETE",
  }),
  setTransactionsReconciled: (transactionIds: string[], reconciled: boolean) =>
    request<void>("/finance/transactions/reconciliation", {
      method: "POST",
      body: JSON.stringify({ transaction_ids: transactionIds, reconciled }),
    }),
  recurringTransactions: () => request<RecurringTransaction[]>("/finance/recurring"),
  setRecurringPaused: (id: string, paused: boolean) =>
    request<void>(`/finance/recurring/${encodeURIComponent(id)}`, {
      method: "PATCH",
      body: JSON.stringify({ paused }),
    }),
  updateRecurringTransaction: (id: string, input: {
    account_id: string;
    category_id: string | null;
    kind: "income" | "expense" | "transfer";
    amount_minor: number;
    budget_exchange_rate_scaled: number | null;
    occurred_on: string;
    note: string;
    transfer_account_id: string | null;
    frequency: RecurringTransaction["frequency"];
  }) => request<RecurringTransaction>(`/finance/recurring/${encodeURIComponent(id)}`, {
    method: "PUT",
    body: JSON.stringify(input),
  }),
  createRecurringTransaction: (input: {
    account_id: string;
    category_id: string | null;
    kind: "income" | "expense" | "transfer";
    amount_minor: number;
    budget_exchange_rate_scaled: number | null;
    occurred_on: string;
    note: string;
    transfer_account_id: string | null;
    frequency: RecurringTransaction["frequency"];
  }) => request<RecurringTransaction>("/finance/recurring", {
    method: "POST",
    body: JSON.stringify(input),
  }),
  processRecurringTransaction: (id: string, action: "record" | "skip") =>
    request<void | unknown>(`/finance/recurring/${encodeURIComponent(id)}/${action}`, { method: "POST" }),
};
