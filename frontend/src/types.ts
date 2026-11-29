export const ACCOUNT_ROLE = {
  ADMIN: "admin",
  USER: "user",
} as const;

export type AccountRole = (typeof ACCOUNT_ROLE)[keyof typeof ACCOUNT_ROLE];

export interface Account {
  id: string;
  email: string;
  display_name: string;
  role: AccountRole;
  active: boolean;
  created_at: string;
  roles: string[];
  permissions: string[];
}

export interface AccessRole {
  id: string;
  name: string;
  description: string;
  system: boolean;
  user_count: number;
  permissions: string[];
}

export interface UserActivityEvent {
  id: string;
  event_type: string;
  actor_display_name: string | null;
  actor_email: string | null;
  details: Record<string, unknown>;
  created_at: string;
}

export interface UserActivityPage {
  items: UserActivityEvent[];
  total: number;
  page: number;
  page_size: number;
}

export interface AccessPermission {
  name: string;
  description: string;
  group_name: string;
}

export interface ApiClient {
  id: string;
  client_id: string;
  name: string;
  scopes: string[];
  active: boolean;
  created_at: string;
  last_used_at: string | null;
}

export interface CreatedApiClient {
  client: ApiClient;
  secret: string;
}

export interface Category {
  name: string;
  planned_minor: number;
  spent_minor: number;
  color: string;
}

export interface Workspace {
  id: string;
  name: string;
  base_currency: string;
}

export type CategoryKind = "income" | "expense" | "savings";

export interface BudgetCategory {
  id: string;
  name: string;
  kind: CategoryKind;
  color: string;
  parent_id: string | null;
  archived: boolean;
}

export interface FinancialAccount {
  id: string;
  name: string;
  currency: string;
  opening_balance_minor: number;
  current_balance_minor: number;
}

export interface BudgetPlanLine {
  category: BudgetCategory;
  carryover_minor: number;
  planned_minor: number;
  spent_minor: number;
}

export interface SavingsGoal {
  id: string;
  name: string;
  category_id: string;
  category_name: string;
  category_color: string;
  target_minor: number;
  monthly_contribution_minor: number;
  progress_minor: number;
  target_date: string | null;
  currency: string;
}

export interface Debt {
  id: string;
  name: string;
  balance_minor: number;
  monthly_rate_basis_points: number;
  minimum_payment_minor: number;
  due_date: string | null;
  currency: string;
}

export interface DebtPlan {
  currency: string;
  scenarios: {
    strategy: "minimum_only" | "highest_rate_first" | "lowest_balance_first";
    debt_free_months: number | null;
    total_interest_minor: number;
    monthly_extra_minor: number;
  }[];
}

export interface FinancialTransaction {
  id: string;
  account_id: string;
  account_name: string;
  category_id: string | null;
  category_name: string | null;
  suggested_category_id: string | null;
  suggested_category_name: string | null;
  kind: "income" | "expense" | "transfer";
  amount_minor: number;
  currency: string;
  budget_amount_minor: number | null;
  budget_exchange_rate_scaled: number | null;
  occurred_on: string;
  note: string;
  transfer_account_id: string | null;
  transfer_account_name: string | null;
  tags: string[];
  reconciled: boolean;
}

export interface TransactionClassificationRule {
  id: string;
  kind: "income" | "expense";
  match_text: string;
  category_id: string;
  category_name: string;
  enabled: boolean;
}

export interface RecurringTransaction {
  id: string;
  account_id: string;
  category_id: string | null;
  kind: FinancialTransaction["kind"];
  amount_minor: number;
  budget_exchange_rate_scaled: number | null;
  note: string;
  transfer_account_id: string | null;
  frequency: "daily" | "weekly" | "monthly" | "yearly";
  next_due_on: string;
  paused: boolean;
}

export interface MonthOverview {
  month: string;
  currency: string;
  income_minor: number;
  expense_minor: number;
  planned_minor: number;
  unconverted_transactions_count: number;
  categories: BudgetPlanLine[];
}

export interface TransactionFilters {
  query: string;
  kind: "" | FinancialTransaction["kind"];
  account_id: string;
  category_id: string;
  tag: string;
  unclassified: boolean;
  unreconciled_only: boolean;
  date_from: string;
  date_to: string;
  page: number;
  page_size: number;
  sort_by: "" | "description" | "account" | "date" | "amount";
  sort_order: "asc" | "desc";
}

export interface TransactionPage {
  items: FinancialTransaction[];
  total: number;
  page: number;
  page_size: number;
  total_pages: number;
}

export interface FinancialReport {
  currency: string;
  date_from: string;
  date_to: string;
  income_minor: number;
  expense_minor: number;
  monthly: { month: string; income_minor: number; expense_minor: number }[];
  categories: {
    category_id: string;
    category_name: string;
    kind: "income" | "expense";
    amount_minor: number;
  }[];
  accounts: {
    account_id: string;
    account_name: string;
    income_minor: number;
    expense_minor: number;
  }[];
}

export interface CashFlowForecast {
  from: string;
  through: string;
  accounts: {
    account_id: string;
    account_name: string;
    currency: string;
    current_balance_minor: number;
    projected_balance_minor: number;
    lowest_balance_minor: number;
    lowest_balance_on: string;
  }[];
  occurrences: {
    recurring_id: string;
    due_on: string;
    note: string;
    kind: "income" | "expense" | "transfer";
    account_id: string;
    transfer_account_id: string | null;
    amount_minor: number;
  }[];
}

export interface FinancialAlertSettings {
  budget_warning_percent: number;
  account_balance_thresholds: { account_id: string; threshold_minor: number }[];
}

export interface FinancialAlertSnapshot {
  budget_warning_percent: number;
  budget_alerts: {
    category_id: string;
    category_name: string;
    color: string;
    planned_minor: number;
    spent_minor: number;
    percent_used: number;
  }[];
  low_balance_alerts: {
    account_id: string;
    account_name: string;
    currency: string;
    balance_minor: number;
    threshold_minor: number;
  }[];
}

export interface UserCreateInput {
  display_name: string;
  email: string;
  password: string;
}
