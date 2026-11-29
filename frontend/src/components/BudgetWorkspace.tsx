import { Activity, Archive, ArrowDown, ArrowDownLeft, ArrowLeft, ArrowUp, ArrowUpDown, ArrowUpRight, CalendarDays, ChevronDown, ChevronLeft, ChevronRight, ChevronsLeft, ChevronsRight, CircleHelp, Copy, Download, EllipsisVertical, ListFilter, LogOut, Pencil, Plus, Search, Settings, Trash2, Wallet, X } from "lucide-react";
import { flexRender, getCoreRowModel, getPaginationRowModel, getSortedRowModel, useReactTable, type ColumnDef, type RowSelectionState, type SortingState } from "@tanstack/react-table";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { lazy, Suspense, useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import type { DateRange } from "react-day-picker";
import type { Account, BudgetCategory, BudgetPlanLine, FinancialAccount, FinancialTransaction, MonthOverview, RecurringTransaction, TransactionFilters } from "../types";
import { useI18n, type MessageKey } from "../i18n";
import { financeApi } from "../services/finance-api";
import { toast } from "sonner";
import { LanguageSwitcher } from "./LanguageSwitcher";
import { SidebarToggle, usePersistentSidebar } from "./SidebarControls";
import { Button } from "./ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "./ui/card";
import { Input } from "./ui/input";
import { Label } from "./ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "./ui/select";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "./ui/table";
import { Popover, PopoverContent, PopoverTrigger } from "./ui/popover";
import { NotificationCenter } from "./NotificationCenter";
import { DataTable } from "./DataTable";
import { DateRangeFilter } from "./DateRangeFilter";
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger } from "./ui/dropdown-menu";
import { Badge } from "./ui/badge";
import { Checkbox } from "./ui/checkbox";
import { MonthSelector } from "./MonthSelector";
import { RecurringTransactionsPanel } from "./RecurringTransactionsPanel";
import { MonthlyClose } from "./MonthlyClose";

const DeferredFinancialSummary = lazy(() => import("./DeferredFinancialSummary").then((module) => ({ default: module.DeferredFinancialSummary })));
const FinancialReports = lazy(() => import("./FinancialReports").then((module) => ({ default: module.FinancialReports })));

export type FinanceView = "all" | "budgets" | "categories" | "movements" | "accounts" | "reports" | "close";

function dateFromIso(value: string): Date | undefined {
  if (!value) return undefined;
  const [year, month, day] = value.split("-").map(Number);
  return new Date(year, month - 1, day);
}

function isoFromDate(value: Date): string {
  return `${value.getFullYear()}-${String(value.getMonth() + 1).padStart(2, "0")}-${String(value.getDate()).padStart(2, "0")}`;
}

interface BudgetWorkspaceProps {
  account: Account;
  categories: BudgetPlanLine[];
  recurringTransactions: RecurringTransaction[];
  accounts: FinancialAccount[];
  archivedAccounts: FinancialAccount[];
  archivedCategories: BudgetCategory[];
  allCategories: BudgetCategory[];
  transactionFilters: TransactionFilters;
  onTransactionFiltersChange: (update: Partial<TransactionFilters>) => void;
  onTransactionPageChange: (page: number) => void;
  onOpenMovements: () => void;
  onOpenUnclassified: () => void;
  onOpenUnreconciled: () => void;
  onOpenBudgets: () => void;
  incomeMinor: number;
  expenseMinor: number;
  unconvertedTransactionsCount: number;
  currency: string;
  overview?: MonthOverview | null;
  month: Date;
  onMoveMonth: (months: number) => void;
  onAddCategory: () => void;
  onEditCategory: (category: BudgetCategory) => void;
  onArchiveCategory: (category: BudgetCategory) => void;
  onRestoreCategory: (category: BudgetCategory) => Promise<void>;
  onAddAccount: () => void;
  onEditAccount: (account: FinancialAccount) => void;
  onArchiveAccount: (account: FinancialAccount) => void;
  onRestoreAccount: (account: FinancialAccount) => Promise<void>;
  onEditAllocation: (categoryId: string, currentMinor: number) => void;
  onCopyPreviousMonthPlan: (targetMonth: string, sourcePlan: BudgetPlanLine[]) => Promise<void>;
  onAddTransaction: () => void;
  onEditTransaction: (transaction: FinancialTransaction) => void;
  onDeleteTransaction: (transaction: FinancialTransaction) => void;
  onExportTransactions: (selectedIds?: string[]) => Promise<void>;
  onExportRecurringTransactions: (selectedIds?: string[]) => Promise<void>;
  onImportTransactions: () => void;
  transactionSection: "transactions" | "recurring";
  onNavigateTransactionSection: (section: "transactions" | "recurring") => void;
  onAddRecurringTransaction: () => void;
  onEditRecurringTransaction: (item: RecurringTransaction) => void;
  onRecordRecurringTransaction: (id: string) => Promise<void>;
  onSkipRecurringTransaction: (id: string) => Promise<void>;
  onToggleRecurring: (id: string, paused: boolean) => Promise<void>;
  recurringUpdatePending: boolean;
  embedded?: boolean;
  view?: FinanceView;
  onNavigateView?: (view: FinanceView) => void;
  onLogout: () => void;
}

const localizedCategoryNames = ["Vivienda", "Alimentación", "Transporte", "Restaurantes", "Suscripciones", "Salud", "Ocio"];

export function BudgetWorkspace({ account, categories, recurringTransactions, accounts, archivedAccounts, archivedCategories, allCategories, transactionFilters, onTransactionFiltersChange, onTransactionPageChange, onOpenMovements, onOpenUnclassified, onOpenUnreconciled, onOpenBudgets, incomeMinor, expenseMinor, unconvertedTransactionsCount, currency, overview, month, onMoveMonth, onAddCategory, onEditCategory, onArchiveCategory, onRestoreCategory, onAddAccount, onEditAccount, onArchiveAccount, onRestoreAccount, onEditAllocation, onCopyPreviousMonthPlan, onAddTransaction, onEditTransaction, onDeleteTransaction, onExportTransactions, onExportRecurringTransactions, onImportTransactions, transactionSection, onNavigateTransactionSection, onAddRecurringTransaction, onEditRecurringTransaction, onRecordRecurringTransaction, onSkipRecurringTransaction, onToggleRecurring, recurringUpdatePending, onLogout, embedded = false, view = "all", onNavigateView }: BudgetWorkspaceProps) {
  const { language, t } = useI18n();
  const [exporting, setExporting] = useState(false);
  const [exportError, setExportError] = useState("");
  const [movementRowSelection, setMovementRowSelection] = useState<RowSelectionState>({});
  const [restoreError, setRestoreError] = useState("");
  const [copyPlanOpen, setCopyPlanOpen] = useState(false);
  const [copyPlanError, setCopyPlanError] = useState("");
  const [copyPlanSaving, setCopyPlanSaving] = useState(false);
  const [ruleMatchText, setRuleMatchText] = useState("");
  const [ruleKind, setRuleKind] = useState<"income" | "expense">("expense");
  const [ruleCategoryId, setRuleCategoryId] = useState("");
  const [editingRuleId, setEditingRuleId] = useState<string | null>(null);
  const queryClient = useQueryClient();
  const reconcileTransactions = useMutation({
    mutationFn: ({ ids, reconciled }: { ids: string[]; reconciled: boolean }) =>
      financeApi.setTransactionsReconciled(ids, reconciled),
    onSuccess: async (_, variables) => {
      await queryClient.invalidateQueries({ queryKey: ["finance-transactions"] });
      setMovementRowSelection({});
      toast.success(t(variables.reconciled ? "transactionsReconciled" : "transactionsUnreconciled"));
    },
    onError: () => toast.error(t("reconciliationSaveError")),
  });
  const { collapsed, toggle } = usePersistentSidebar("budgets-user-sidebar-collapsed");
  const locale = language === "es" ? "es-ES" : "en-GB";
  const monthLabel = new Intl.DateTimeFormat(locale, { month: "long", year: "numeric" }).format(month);
  const monthStart = `${month.getFullYear()}-${String(month.getMonth() + 1).padStart(2, "0")}-01`;
  const previousMonthDate = new Date(month.getFullYear(), month.getMonth() - 1, 1);
  const previousMonthStart = `${previousMonthDate.getFullYear()}-${String(previousMonthDate.getMonth() + 1).padStart(2, "0")}-01`;
  const previousMonthLabel = new Intl.DateTimeFormat(locale, { month: "long", year: "numeric" }).format(previousMonthDate);
  const monthStartDate = new Date(month.getFullYear(), month.getMonth(), 1);
  const monthEndDate = new Date(month.getFullYear(), month.getMonth() + 1, 0);
  const movementQuery = useQuery({
    queryKey: ["finance-transactions", account.id, monthStart, transactionFilters],
    queryFn: ({ signal }) => financeApi.transactions(monthStart, transactionFilters, signal),
    enabled: view === "all" || (view === "movements" && transactionSection === "transactions"),
    placeholderData: keepPreviousData,
  });
  const classificationRulesQuery = useQuery({
    queryKey: ["finance-classification-rules"],
    queryFn: financeApi.classificationRules,
    enabled: transactionFilters.unclassified,
  });
  const selectedMovementIds = Object.entries(movementRowSelection)
    .filter(([, selected]) => selected)
    .map(([id]) => id);
  const previousMonthQuery = useQuery({
    queryKey: ["finance-month", previousMonthStart],
    queryFn: ({ signal }) => financeApi.month(previousMonthStart, signal),
    enabled: copyPlanOpen,
    staleTime: 30_000,
  });
  const copyablePreviousPlan = previousMonthQuery.data?.categories.filter((line) => !line.category.archived) ?? [];
  const copyablePreviousTotal = copyablePreviousPlan.reduce((sum, line) => sum + line.planned_minor, 0);
  const transactions = movementQuery.data?.items ?? [];
  const transactionTotal = movementQuery.data?.total ?? 0;
  const transactionPage = movementQuery.data?.page ?? transactionFilters.page;
  const transactionTotalPages = movementQuery.data?.total_pages ?? 0;
  const advancedFilterCount = [transactionFilters.account_id, transactionFilters.category_id, transactionFilters.tag, transactionFilters.date_from, transactionFilters.date_to, transactionFilters.unreconciled_only ? "unreconciled" : ""].filter(Boolean).length;
  const planned = categories.reduce((sum, item) => sum + item.planned_minor, 0);
  const carryoverTotal = categories.reduce((sum, item) => sum + item.carryover_minor, 0);
  const spent = categories.reduce((sum, item) => sum + item.spent_minor, 0);
  const availableTotal = categories.reduce((sum, item) => sum + item.carryover_minor + item.planned_minor - item.spent_minor, 0);
  const unassigned = incomeMinor - planned;
  const unassignedPercent = incomeMinor > 0 ? Math.max(0, Math.min(100, unassigned / incomeMinor * 100)) : 0;
  const moneyFormatter = useMemo(() => new Intl.NumberFormat(locale, { style: "currency", currency }), [currency, locale]);
  const formatMoney = useCallback((amountMinor: number) => moneyFormatter.format(amountMinor / 100), [moneyFormatter]);
  const resetMonth = () => onMoveMonth((new Date().getFullYear() - month.getFullYear()) * 12 + new Date().getMonth() - month.getMonth());
  const Main = embedded ? "div" : "main";

  useEffect(() => {
    const lastPage = Math.max(1, movementQuery.data?.total_pages ?? 1);
    if (movementQuery.data && transactionFilters.page > lastPage) onTransactionPageChange(lastPage);
  }, [movementQuery.data, onTransactionPageChange, transactionFilters.page]);

  useEffect(() => {
    setMovementRowSelection({});
  }, [
    monthStart,
    transactionFilters.query,
    transactionFilters.kind,
    transactionFilters.account_id,
    transactionFilters.category_id,
    transactionFilters.tag,
    transactionFilters.unclassified,
    transactionFilters.unreconciled_only,
    transactionFilters.date_from,
    transactionFilters.date_to,
  ]);

  const movementColumns = useMemo<ColumnDef<FinancialTransaction>[]>(() => [
    {
      id: "select",
      enableSorting: false,
      header: ({ table }) => <Checkbox
        aria-label={t("selectAllTransactionsOnPage")}
        checked={table.getIsAllPageRowsSelected()}
        onCheckedChange={(checked) => table.toggleAllPageRowsSelected(checked)}
      />,
      cell: ({ row }) => <Checkbox
        aria-label={`${t("selectTransaction")} · ${row.original.note || row.original.occurred_on}`}
        checked={row.getIsSelected()}
        onCheckedChange={(checked) => row.toggleSelected(checked)}
      />,
    },
    {
      id: "description",
      accessorFn: (item) => item.note || item.category_name || item.kind,
      header: t("description"),
      cell: ({ row }) => (
        <div className="grid gap-1">
          <span className="break-words font-medium text-zinc-900">{row.original.note || row.original.category_name || (row.original.kind === "income" ? t("incomeType") : row.original.kind === "expense" ? t("expenseType") : t("transferType"))}</span>
          {row.original.category_name
            ? <span className="text-xs text-zinc-500">{row.original.category_name}</span>
            : row.original.suggested_category_name
              ? <Badge variant="outline">{t("suggestion")}: {row.original.suggested_category_name}</Badge>
              : <span className="text-xs text-zinc-500">{transactionFilters.unclassified ? t("unclassified") : row.original.kind === "income" ? t("incomeType") : row.original.kind === "expense" ? t("expenseType") : t("transferType")}</span>}
          <span className="text-xs text-zinc-500 md:hidden">{row.original.account_name}{row.original.transfer_account_name ? ` → ${row.original.transfer_account_name}` : ""}</span>
           <span className="grid gap-1 text-xs text-zinc-500 sm:hidden">
            <span>{new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(new Date(`${row.original.occurred_on}T12:00:00`))}</span>
            <span className={`whitespace-nowrap font-semibold tabular-nums ${row.original.kind === "income" ? "text-emerald-700" : row.original.kind === "expense" ? "text-red-700" : "text-zinc-700"}`}>
              {row.original.kind === "expense" ? "−" : row.original.kind === "income" ? "+" : "↔"}{formatMoney(row.original.amount_minor)}
            </span>
           </span>
            {(row.original.tags ?? []).length > 0 && <span className="flex flex-wrap gap-1">{(row.original.tags ?? []).map((tag) => <Badge key={tag} variant="secondary">{tag}</Badge>)}</span>}
            <Badge variant={row.original.reconciled ? "secondary" : "outline"} className="w-fit text-[10px]">{t(row.original.reconciled ? "reconciled" : "unreconciled")}</Badge>
         </div>
      ),
    },
    {
      id: "account",
      accessorFn: (item) => item.account_name,
      header: t("account"),
      cell: ({ row }) => <span className="text-zinc-600">{row.original.account_name}{row.original.transfer_account_name ? ` → ${row.original.transfer_account_name}` : ""}</span>,
    },
    {
      id: "date",
      accessorFn: (item) => item.occurred_on,
      header: t("date"),
      cell: ({ row }) => <span className="whitespace-nowrap text-zinc-500">{new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(new Date(`${row.original.occurred_on}T12:00:00`))}</span>,
    },
    {
      id: "amount",
      accessorKey: "amount_minor",
      header: t("amount"),
      cell: ({ row }) => {
        const item = row.original;
        const amountClass = item.kind === "income" ? "text-emerald-700" : item.kind === "expense" ? "text-red-700" : "text-zinc-700";
        return <span className={`whitespace-nowrap font-semibold tabular-nums ${amountClass}`}>{item.kind === "expense" ? "−" : item.kind === "income" ? "+" : "↔"}{formatMoney(item.amount_minor)}</span>;
      },
    },
    {
      id: "actions",
      enableSorting: false,
      header: () => <span className="sr-only">{t("actions")}</span>,
      cell: ({ row }) => (
        <DropdownMenu>
          <DropdownMenuTrigger asChild><Button type="button" variant="ghost" size="icon" className="size-8" aria-label={`${t("actions")} · ${row.original.note || t("movements")}`}><EllipsisVertical /></Button></DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuItem disabled={reconcileTransactions.isPending} onSelect={() => reconcileTransactions.mutate({ ids: [row.original.id], reconciled: !row.original.reconciled })}>
              {t(row.original.reconciled ? "markUnreconciled" : "markReconciled")}
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            {row.original.suggested_category_id && row.original.suggested_category_name && <DropdownMenuItem onSelect={() => onEditTransaction({
              ...row.original,
              category_id: row.original.suggested_category_id,
              category_name: row.original.suggested_category_name,
              suggested_category_id: null,
              suggested_category_name: null,
            })}><Pencil />{t("reviewSuggestion")}</DropdownMenuItem>}
            <DropdownMenuItem onSelect={() => onEditTransaction(row.original)}><Pencil />{t("edit")}</DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem className="text-rose-700 focus:bg-rose-50 focus:text-rose-700" onSelect={() => onDeleteTransaction(row.original)}><Trash2 />{t("delete")}</DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      ),
    },
  ], [formatMoney, locale, onDeleteTransaction, onEditTransaction, t]);

  const movementSorting: SortingState = transactionFilters.sort_by
    ? [{ id: transactionFilters.sort_by, desc: transactionFilters.sort_order === "desc" }]
    : [];
  const movementTable = useReactTable({
    data: transactions,
    columns: movementColumns,
    state: { sorting: movementSorting, rowSelection: movementRowSelection },
    getRowId: (row) => row.id,
    enableRowSelection: true,
    onRowSelectionChange: setMovementRowSelection,
    manualSorting: true,
    onSortingChange: (updater) => {
      const next = typeof updater === "function" ? updater(movementSorting) : updater;
      const first = next[0];
      onTransactionFiltersChange({
        sort_by: first ? first.id as TransactionFilters["sort_by"] : "",
        sort_order: first?.desc ? "desc" : "asc",
      });
    },
    getCoreRowModel: getCoreRowModel(),
  });
  const accountColumns = useMemo<ColumnDef<FinancialAccount>[]>(() => [
    {
      accessorKey: "name",
      header: t("account"),
      cell: ({ row }) => <div className="flex min-w-0 items-center gap-3">
        <span className="grid size-9 shrink-0 place-items-center rounded-lg border border-zinc-200 bg-zinc-50 text-zinc-500"><Wallet className="size-4" aria-hidden="true" /></span>
        <span className="truncate font-medium text-zinc-900">{row.original.name}</span>
      </div>,
    },
    {
      accessorKey: "currency",
      header: t("currency"),
      cell: ({ row }) => <Badge variant="outline" className="font-mono tabular-nums">{row.original.currency}</Badge>,
    },
    {
      accessorKey: "opening_balance_minor",
      header: () => <span className="block text-right">{t("openingBalance")}</span>,
      cell: ({ row }) => <span className="block text-right tabular-nums text-zinc-600">{new Intl.NumberFormat(locale, { style: "currency", currency: row.original.currency }).format(row.original.opening_balance_minor / 100)}</span>,
    },
    {
      accessorKey: "current_balance_minor",
      header: () => <span className="block text-right">{t("currentBalance")}</span>,
      cell: ({ row }) => <span className="block text-right font-semibold tabular-nums text-zinc-900">{new Intl.NumberFormat(locale, { style: "currency", currency: row.original.currency }).format(row.original.current_balance_minor / 100)}</span>,
    },
    {
      id: "actions",
      enableSorting: false,
      header: () => <span className="sr-only">{t("actions")}</span>,
      cell: ({ row }) => <DropdownMenu>
        <DropdownMenuTrigger asChild><Button type="button" variant="ghost" size="icon" className="size-8" aria-label={`${t("actions")} · ${row.original.name}`}><EllipsisVertical /></Button></DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuItem onSelect={() => onEditAccount(row.original)}><Pencil />{t("edit")}</DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem disabled={accounts.length === 1} className="text-rose-700 focus:bg-rose-50 focus:text-rose-700" onSelect={() => onArchiveAccount(row.original)}><Archive />{t("archiveAccount")}</DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>,
    },
  ], [accounts.length, locale, onArchiveAccount, onEditAccount, t]);
  const accountsTable = useReactTable({
    data: accounts,
    columns: accountColumns,
    initialState: { pagination: { pageSize: 10 } },
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getPaginationRowModel: getPaginationRowModel(),
  });
  const archivedAccountColumns = useMemo<ColumnDef<FinancialAccount>[]>(() => [
    { accessorKey: "name", header: t("account"), cell: ({ row }) => <span className="font-medium text-zinc-700">{row.original.name}</span> },
    { accessorKey: "currency", header: t("currency"), cell: ({ row }) => <Badge variant="muted" className="font-mono tabular-nums">{row.original.currency}</Badge> },
    {
      accessorKey: "opening_balance_minor",
      header: () => <span className="block text-right">{t("openingBalance")}</span>,
      cell: ({ row }) => <span className="block text-right tabular-nums text-zinc-500">{new Intl.NumberFormat(locale, { style: "currency", currency: row.original.currency }).format(row.original.opening_balance_minor / 100)}</span>,
    },
    {
      id: "actions",
      enableSorting: false,
      header: () => <span className="sr-only">{t("actions")}</span>,
      cell: ({ row }) => <DropdownMenu>
        <DropdownMenuTrigger asChild><Button type="button" variant="ghost" size="icon" className="size-8" aria-label={`${t("actions")} · ${row.original.name}`}><EllipsisVertical /></Button></DropdownMenuTrigger>
        <DropdownMenuContent align="end"><DropdownMenuItem onSelect={() => void restoreAccount(row.original)}>{t("restore")}</DropdownMenuItem></DropdownMenuContent>
      </DropdownMenu>,
    },
  ], [locale, t]);
  const archivedAccountsTable = useReactTable({
    data: archivedAccounts,
    columns: archivedAccountColumns,
    initialState: { pagination: { pageSize: 10 } },
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getPaginationRowModel: getPaginationRowModel(),
  });
  async function exportFilteredTransactions(selectedIds?: string[]) {
    setExporting(true);
    setExportError("");
    try {
      await onExportTransactions(selectedIds);
    } catch {
      setExportError(t("exportFailed"));
    } finally {
      setExporting(false);
    }
  }
  async function restoreCategory(item: BudgetCategory) {
    setRestoreError("");
    try {
      await onRestoreCategory(item);
    } catch {
      setRestoreError(t("restoreFailed"));
    }
  }
  async function restoreAccount(item: FinancialAccount) {
    setRestoreError("");
    try {
      await onRestoreAccount(item);
    } catch {
      setRestoreError(t("restoreFailed"));
    }
  }
  async function confirmCopyPreviousPlan() {
    if (!previousMonthQuery.data || copyPlanSaving) return;
    setCopyPlanSaving(true);
    setCopyPlanError("");
    try {
      await onCopyPreviousMonthPlan(monthStart, copyablePreviousPlan);
      setCopyPlanOpen(false);
    } catch {
      setCopyPlanError(t("copyPlanSaveError"));
    } finally {
      setCopyPlanSaving(false);
    }
  }
  async function saveClassificationRule(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    try {
      await financeApi.saveClassificationRule({
        kind: ruleKind,
        match_text: ruleMatchText,
        category_id: ruleCategoryId,
      }, editingRuleId ?? undefined);
      await queryClient.invalidateQueries({ queryKey: ["finance-classification-rules"] });
      await queryClient.invalidateQueries({ queryKey: ["finance-transactions"] });
      setRuleMatchText("");
      setRuleCategoryId("");
      setEditingRuleId(null);
      toast.success(t("classificationRuleSaved"));
    } catch {
      toast.error(t("classificationRuleSaveError"));
    }
  }
  async function removeClassificationRule(id: string) {
    if (!window.confirm(t("confirmDeleteClassificationRule"))) return;
    try {
      await financeApi.deleteClassificationRule(id);
      await queryClient.invalidateQueries({ queryKey: ["finance-classification-rules"] });
      await queryClient.invalidateQueries({ queryKey: ["finance-transactions"] });
      if (editingRuleId === id) {
        setEditingRuleId(null);
        setRuleMatchText("");
        setRuleCategoryId("");
      }
      toast.success(t("classificationRuleDeleted"));
    } catch {
      toast.error(t("classificationRuleSaveError"));
    }
  }
  async function toggleClassificationRule(rule: NonNullable<typeof classificationRulesQuery.data>[number]) {
    try {
      await financeApi.saveClassificationRule({
        kind: rule.kind,
        match_text: rule.match_text,
        category_id: rule.category_id,
        enabled: !rule.enabled,
      }, rule.id);
      await queryClient.invalidateQueries({ queryKey: ["finance-classification-rules"] });
      await queryClient.invalidateQueries({ queryKey: ["finance-transactions"] });
    } catch {
      toast.error(t("classificationRuleSaveError"));
    }
  }

  return <div className={`user-shell${embedded ? " embedded-finance-shell" : ""}`} data-sidebar-collapsed={collapsed}>
    {!embedded && <UserSidebar account={account} collapsed={collapsed} onToggle={toggle} onLogout={onLogout} view={view} onNavigateView={onNavigateView} />}
    <Main className="user-main">
       {!embedded && <header className="user-header"><div className="breadcrumbs">{transactionSection === "recurring" ? t("recurringTransactions") : <>{t("budgetTitle")} <span>/</span> <b>{monthLabel}</b></>}</div><div className="user-header-actions"><NotificationCenter /><LanguageSwitcher /><div className="header-avatar" title={account.display_name}>{initials(account.display_name)}</div></div></header>}
      <div className="budget-content">
          <div className="page-heading"><div><p className="eyebrow">{t("planning")}</p><h1>{view === "close" ? t("monthlyClose") : view === "movements" ? t("movements") : view === "accounts" ? t("accounts") : view === "reports" ? t("financialReports") : view === "categories" ? t("categories") : t("budgetTitle")}</h1><p className="subtitle">{view === "close" ? t("monthlyCloseDescription") : view === "movements" ? t("transactionHistory") : view === "accounts" ? t("accountBalances") : view === "reports" ? t("financialReportsDescription") : view === "categories" ? t("manageCategoriesDescription") : t("budgetSubtitle")}</p></div></div>
          {(view === "budgets" || view === "close" || view === "categories" || view === "all" || (view === "movements" && transactionSection !== "recurring")) && <MonthSelector
            month={month}
            locale={locale}
            onSelectMonth={(selectedMonth) => onMoveMonth((selectedMonth.getFullYear() - month.getFullYear()) * 12 + selectedMonth.getMonth() - month.getMonth())}
           onCurrentMonth={resetMonth}
           />}
          {view === "close" && <MonthlyClose month={monthStart} overview={overview} onOpenUnclassified={onOpenUnclassified} onOpenUnreconciled={onOpenUnreconciled} onOpenBudgets={onOpenBudgets} />}
          {!embedded && unconvertedTransactionsCount > 0 && (view === "budgets" || view === "all") && <div role="status" className="mb-4 rounded-lg border border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-950">{t("historicalTransactionsNeedConversion").replace("{count}", String(unconvertedTransactionsCount))}</div>}
          <section className="summary-grid" hidden={view !== "budgets" && view !== "all"}>
            <article className="summary-card"><div className="card-top"><span>{t("incomePlanned")}</span><span className="metric-icon green"><ArrowDownLeft size={17} /></span></div><strong>{formatMoney(incomeMinor)}</strong><small className="muted">{t("incomeDescription")}</small><div className="mini-track"><i className="track-green" style={{ width: "100%" }} /></div><div className="balance-note">{t("incomeRecordedNote")} <span>↗</span></div></article>
           <article className="summary-card"><div className="card-top"><span>{t("expensesPlanned")}</span><span className="metric-icon orange"><ArrowUpRight size={17} /></span></div><strong>{formatMoney(planned + carryoverTotal)}</strong><small className="muted">{formatMoney(spent)} {t("spent")} · {formatMoney(availableTotal)} {t("available")}</small><div className="mini-track"><i className="track-orange" style={{ width: `${Math.min(100, planned + carryoverTotal > 0 ? spent / (planned + carryoverTotal) * 100 : 0)}%` }} /></div><div className="balance-note" style={availableTotal < 0 ? { color: "#be123c" } : undefined}>{t(availableTotal < 0 ? "overBudget" : "allUnderControl")} <span>↗</span></div></article>
            <article className="summary-card balance-card"><div className="card-top"><span>{t("unassigned")}</span><span className="metric-icon purple"><Wallet size={17} /></span></div><strong>{formatMoney(unassigned)}</strong><small className="muted">{t("incomeMinusBudget")}</small><div className="mini-track"><i style={{ width: `${unassignedPercent}%`, backgroundColor: "#8b7cf6" }} /></div><div className="balance-note" style={unassigned < 0 ? { color: "#be123c" } : undefined}>{t(unassigned < 0 ? "budgetExceedsIncome" : "allUnderControl")} <span>↗</span></div></article>
        </section>
            <section className="budget-card" hidden={view !== "budgets" && view !== "all"}>
           <div className="section-heading"><div><h2>{t("monthPlan")}</h2><p>{t("allocateIncome")}</p></div><div className="budget-card-actions"><Button type="button" variant="outline" size="sm" className="copy-plan-trigger" aria-label={t("copyPreviousPlan")} title={t("copyPreviousPlan")} onClick={() => { setCopyPlanError(""); setCopyPlanOpen(true); }}><Copy />{t("copyPreviousPlan")}</Button><button className="primary-button monthly-plan-transactions" onClick={onAddTransaction}><Plus size={16} /> {t("movements")}</button></div></div>
          <div className="table-head"><span>{t("category")}</span><span>{t("planned")}</span><span>{t("spentColumn")}</span><span>{t("availableColumn")}</span><span /></div>
           <div className="category-list">{categories.map(({ category, carryover_minor, planned_minor, spent_minor }) => {
             const envelope = carryover_minor + planned_minor;
             const remaining = envelope - spent_minor;
             const progress = envelope > 0 ? Math.min(100, spent_minor / envelope * 100) : 0;
             const label = localizedCategoryNames.includes(category.name) ? t(category.name as MessageKey) : category.name;
             return <div className={`category-row${category.archived ? " archived-category-row" : ""}`} key={category.id}><div className="category-name"><span className="category-dot" style={{ background: category.color }} /><b>{label}</b>{category.archived && <Badge variant="muted" className="archived-category-badge"><Archive size={11} aria-hidden="true" />{t("archived")}</Badge>}</div><button className="planned-value" disabled={category.archived} onClick={() => onEditAllocation(category.id, planned_minor)}><span>{formatMoney(planned_minor)}</span>{carryover_minor !== 0 && <small className="block text-[10px] font-normal text-zinc-500">{t("carriedForward")}: {formatMoney(carryover_minor)}</small>}</button><div className="spent-value">{formatMoney(spent_minor)}<div className="progress-track"><i style={{ width: `${progress}%`, background: category.color }} /></div></div><div className={remaining < 0 ? "remaining over" : "remaining"}>{formatMoney(remaining)}</div><span /></div>;
          })}</div>
           <button className="add-row" onClick={onAddCategory}><Plus size={16} /> {t("addCategory")}</button>
            <div className="table-footer"><span>{t("totalExpenses")}</span><b>{formatMoney(planned)}</b><b>{formatMoney(spent)}</b><b className="remaining">{formatMoney(availableTotal)}</b><span /></div>
         </section>
           {!embedded && (view === "budgets" || view === "all") && <Suspense fallback={<div className="mt-5 h-72 animate-pulse rounded-xl border border-zinc-200 bg-white" />}><DeferredFinancialSummary accountId={account.id} month={month} currency={currency} incomeMinor={incomeMinor} expenseMinor={expenseMinor} categories={categories} onSelectCategory={(categoryId) => {
           onTransactionFiltersChange({ category_id: categoryId });
           onOpenMovements();
          }} /></Suspense>}
          {(view === "reports" || view === "all") && <Suspense fallback={<div className="mt-5 h-72 animate-pulse rounded-xl border border-zinc-200 bg-white" />}><FinancialReports accounts={accounts} categories={allCategories.filter((item) => !item.archived)} showSectionHeading={view !== "reports"} /></Suspense>}
          <section className="budget-card category-management" id="category-management" hidden={view !== "categories" && view !== "budgets" && view !== "all"}>
           <div className="section-heading"><div><h2>{t("manageCategories")}</h2><p>{t("manageCategoriesDescription")}</p></div><button className="secondary-button" onClick={onAddCategory}><Plus size={16} />{t("newCategory")}</button></div>
           <div className="managed-category-list">{allCategories.map((item) => <div className="managed-category-row" key={item.id}><span className="managed-category-name"><i className="category-dot" style={{ background: item.color }} /><b>{item.name}</b></span><span className="managed-category-type">{t(item.kind === "expense" ? "expenseType" : item.kind === "income" ? "incomeType" : "savingsType")}</span><DropdownMenu><DropdownMenuTrigger asChild><Button type="button" variant="ghost" size="icon" className="size-8" aria-label={`${t("actions")} · ${item.name}`}><EllipsisVertical /></Button></DropdownMenuTrigger><DropdownMenuContent align="end"><DropdownMenuItem onSelect={() => onEditCategory(item)}><Pencil />{t("edit")}</DropdownMenuItem><DropdownMenuSeparator /><DropdownMenuItem className="text-rose-700 focus:bg-rose-50 focus:text-rose-700" onSelect={() => onArchiveCategory(item)}><Archive />{t("archiveCategory")}</DropdownMenuItem></DropdownMenuContent></DropdownMenu></div>)}</div>
           {archivedCategories.length > 0 && <div className="archived-items-panel"><h3>{t("archivedCategories")}</h3>{archivedCategories.map((item) => <div className="archived-item-row" key={item.id}><span><i className="category-dot" style={{ background: item.color }} />{item.name}<small>{t(item.kind === "expense" ? "expenseType" : item.kind === "income" ? "incomeType" : "savingsType")}</small></span><DropdownMenu><DropdownMenuTrigger asChild><Button type="button" variant="ghost" size="icon" className="size-8" aria-label={`${t("actions")} · ${item.name}`}><EllipsisVertical /></Button></DropdownMenuTrigger><DropdownMenuContent align="end"><DropdownMenuItem onSelect={() => void restoreCategory(item)}>{t("restore")}</DropdownMenuItem></DropdownMenuContent></DropdownMenu></div>)}</div>}
           {restoreError && <p className="finance-form-error" role="alert">{restoreError}</p>}
         </section>
           <div className="hint" hidden={view !== "budgets" && view !== "all"}><span>✦</span> {t("budgetTip")}</div>
           <Card className="mt-5" hidden={view !== "accounts" && view !== "all"}>
             <CardHeader className="flex-col items-start justify-between gap-3 border-b border-zinc-200 px-5 py-4 sm:flex-row sm:items-center sm:space-y-0">
               <div className="space-y-1">
                 <CardTitle className="text-base">{t("accounts")}</CardTitle>
                 <CardDescription>{t("supportedCurrenciesDescription")}</CardDescription>
               </div>
               <Button type="button" className="w-full sm:w-auto" onClick={onAddAccount}><Plus />{t("addAccount")}</Button>
             </CardHeader>
             <CardContent className="grid gap-5 p-5">
               <div className="overflow-hidden rounded-md border border-zinc-200">
                 <DataTable table={accountsTable} tableClassName="min-w-[640px]" emptyMessage={t("noAccounts")} />
               </div>
               {archivedAccounts.length > 0 && <section className="grid gap-3 rounded-lg border border-zinc-200 bg-zinc-50/60 p-4">
                 <h3 className="text-sm font-medium text-zinc-700">{t("archivedAccounts")}</h3>
                 <div className="overflow-hidden rounded-md border border-zinc-200 bg-white">
                   <DataTable table={archivedAccountsTable} tableClassName="min-w-[520px]" emptyMessage={t("noAccounts")} />
                 </div>
               </section>}
               {restoreError && <p className="finance-form-error" role="alert">{restoreError}</p>}
             </CardContent>
           </Card>
           {view === "movements" && <div className="bo-tabs" role="tablist" aria-label={t("movements")}>
             <button type="button" role="tab" aria-selected={transactionSection === "transactions"} className={transactionSection === "transactions" ? "is-active" : ""} onClick={() => onNavigateTransactionSection("transactions")}>{t("movements")}</button>
             <button type="button" role="tab" aria-selected={transactionSection === "recurring"} className={transactionSection === "recurring" ? "is-active" : ""} onClick={() => onNavigateTransactionSection("recurring")}>{t("recurringTransactions")}</button>
           </div>}
            <div hidden={(view !== "movements" && view !== "all") || (view === "movements" && transactionSection !== "recurring")}>
              <RecurringTransactionsPanel
                transactions={recurringTransactions}
                accounts={accounts}
                categories={allCategories}
                currency={currency}
                updatePending={recurringUpdatePending}
                onAdd={onAddRecurringTransaction}
                onEdit={onEditRecurringTransaction}
                onRecord={onRecordRecurringTransaction}
                onSkip={onSkipRecurringTransaction}
                onToggle={onToggleRecurring}
                onExport={onExportRecurringTransactions}
              />
            </div>
           <Card id="transaction-history" className="mt-5" hidden={(view !== "movements" && view !== "all") || (view === "movements" && transactionSection !== "transactions")}>
            <CardHeader className="flex flex-col gap-4 border-b border-zinc-200 pb-5 sm:flex-row sm:items-center sm:justify-between">
              <div>
                  <CardTitle className="text-base">{transactionFilters.unclassified ? t("unclassifiedInbox") : transactionFilters.unreconciled_only ? t("unreconciledTransactions") : t("movements")}</CardTitle>
                 <CardDescription className="mt-1">{monthLabel} · {movementQuery.isPending ? t("loadingMovements") : `${transactionTotal} ${t("results")}`}{transactionFilters.unclassified && <> · {t("classificationSuggestionsExplanation")}</>}</CardDescription>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <Button type="button" variant={transactionFilters.unclassified ? "default" : "outline"} onClick={() => onTransactionFiltersChange({
                  unclassified: !transactionFilters.unclassified,
                  unreconciled_only: false,
                  category_id: "",
                  kind: "",
                })}>{t("unclassifiedInbox")}{transactionFilters.unclassified && transactionTotal > 0 && <Badge variant="secondary">{transactionTotal}</Badge>}</Button>
                <Button type="button" variant={transactionFilters.unreconciled_only ? "default" : "outline"} onClick={() => onTransactionFiltersChange({
                  unreconciled_only: !transactionFilters.unreconciled_only,
                  unclassified: false,
                })}>{t("unreconciledTransactions")}{transactionFilters.unreconciled_only && transactionTotal > 0 && <Badge variant="secondary">{transactionTotal}</Badge>}</Button>
                <Button type="button" variant="outline" onClick={onImportTransactions}>{t("importCsv")}</Button>
                <Button type="button" onClick={onAddTransaction}><Plus />{t("addMovement")}</Button>
              </div>
             </CardHeader>
             <CardContent className="grid gap-5 pt-5">
              {transactionFilters.unclassified && <section className="rounded-xl border border-indigo-200 bg-indigo-50/50 p-4">
                <div className="mb-4">
                  <h3 className="text-sm font-semibold">{t("classificationRules")}</h3>
                  <p className="mt-1 text-xs text-zinc-600">{t("classificationRulesDescription")}</p>
                </div>
                <form className="grid gap-3 sm:grid-cols-2 lg:grid-cols-[1fr_10rem_1fr_auto]" onSubmit={(event) => void saveClassificationRule(event)}>
                  <div className="grid gap-1.5">
                    <Label htmlFor="classification-match">{t("classificationMatchText")}</Label>
                    <Input id="classification-match" required maxLength={100} value={ruleMatchText} onChange={(event) => setRuleMatchText(event.target.value)} placeholder={t("classificationMatchPlaceholder")} />
                  </div>
                  <div className="grid gap-1.5">
                    <Label htmlFor="classification-kind">{t("transactionType")}</Label>
                    <Select value={ruleKind} onValueChange={(value) => { setRuleKind(value as "income" | "expense"); setRuleCategoryId(""); }}>
                      <SelectTrigger id="classification-kind"><SelectValue /></SelectTrigger>
                      <SelectContent><SelectItem value="expense">{t("expenseType")}</SelectItem><SelectItem value="income">{t("incomeType")}</SelectItem></SelectContent>
                    </Select>
                  </div>
                  <div className="grid gap-1.5">
                    <Label htmlFor="classification-category">{t("category")}</Label>
                    <Select value={ruleCategoryId} onValueChange={setRuleCategoryId} required>
                      <SelectTrigger id="classification-category"><SelectValue placeholder={t("selectCategory")} /></SelectTrigger>
                      <SelectContent>{allCategories.filter((category) => !category.archived && (ruleKind === "income" ? category.kind === "income" : category.kind === "expense" || category.kind === "savings")).map((category) => <SelectItem key={category.id} value={category.id}>{category.name}</SelectItem>)}</SelectContent>
                    </Select>
                  </div>
                  <div className="flex items-end gap-2">
                    <Button type="submit" disabled={!ruleCategoryId}>{editingRuleId ? t("saveChanges") : t("addRule")}</Button>
                    {editingRuleId && <Button type="button" variant="outline" onClick={() => { setEditingRuleId(null); setRuleMatchText(""); setRuleCategoryId(""); }}>{t("cancel")}</Button>}
                  </div>
                </form>
                <div className="mt-4 grid gap-2">
                  {classificationRulesQuery.isPending && <p className="text-sm text-zinc-500">{t("loading")}</p>}
                  {classificationRulesQuery.data?.length === 0 && <p className="text-sm text-zinc-500">{t("noClassificationRules")}</p>}
                  {classificationRulesQuery.data?.map((rule) => <div key={rule.id} className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-zinc-200 bg-white px-3 py-2 text-sm">
                    <span><strong>“{rule.match_text}”</strong> · {rule.kind === "income" ? t("incomeType") : t("expenseType")} → {rule.category_name}{!rule.enabled && <Badge variant="muted" className="ml-2">{t("disabled")}</Badge>}</span>
                    <div className="flex gap-2">
                      <Button type="button" size="sm" variant="outline" onClick={() => { setEditingRuleId(rule.id); setRuleMatchText(rule.match_text); setRuleKind(rule.kind); setRuleCategoryId(rule.category_id); }}>{t("edit")}</Button>
                      <Button type="button" size="sm" variant="outline" onClick={() => void toggleClassificationRule(rule)}>{rule.enabled ? t("disable") : t("enable")}</Button>
                      <Button type="button" size="sm" variant="destructive" onClick={() => void removeClassificationRule(rule.id)}>{t("delete")}</Button>
                    </div>
                  </div>)}
                </div>
              </section>}
               <div className="grid min-w-0 gap-3 sm:grid-cols-[minmax(0,1fr)_11rem_auto]">
                <div className="relative min-w-0">
                  <Label className="sr-only" htmlFor="movement-search">{t("filterTransactions")}</Label>
                  <Search className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-zinc-400" />
                  <Input id="movement-search" className="pl-9" value={transactionFilters.query} onChange={(event) => onTransactionFiltersChange({ query: event.target.value })} placeholder={t("filterTransactions")} />
                </div>
                <div className="min-w-0">
                  <Label className="sr-only" htmlFor="movement-kind">{t("allTypes")}</Label>
                  <Select value={transactionFilters.kind || "all"} onValueChange={(value) => onTransactionFiltersChange({ kind: value === "all" ? "" : value as TransactionFilters["kind"] })}>
                    <SelectTrigger id="movement-kind" className="min-w-0" aria-label={t("allTypes")}><SelectValue /></SelectTrigger>
                    <SelectContent>
                      <SelectItem value="all">{t("allTypes")}</SelectItem>
                      <SelectItem value="income">{t("incomeType")}</SelectItem>
                      <SelectItem value="expense">{t("expenseType")}</SelectItem>
                      <SelectItem value="transfer">{t("transferType")}</SelectItem>
                    </SelectContent>
                  </Select>
                </div>
                <Popover>
                  <PopoverTrigger asChild>
                    <Button type="button" variant="outline" className="w-full sm:w-auto">
                      <ListFilter />
                      {t("filter")}
                      {advancedFilterCount > 0 && <span className="ml-0.5 grid size-5 place-items-center rounded-full bg-zinc-100 text-xs">{advancedFilterCount}</span>}
                    </Button>
                  </PopoverTrigger>
                  <PopoverContent align="end" className="w-80 max-w-[calc(100vw-2rem)] p-0">
                    <div className="border-b border-zinc-200 px-4 py-3">
                      <p className="text-sm font-medium">{t("filterBy")}</p>
                    </div>
                    <div className="grid gap-4 p-4">
                      <div className="grid gap-2">
                        <Label htmlFor="movement-reconciliation">{t("reconciliationStatus")}</Label>
                        <Select value={transactionFilters.unreconciled_only ? "unreconciled" : "all"} onValueChange={(value) => onTransactionFiltersChange({ unreconciled_only: value === "unreconciled" })}>
                          <SelectTrigger id="movement-reconciliation"><SelectValue /></SelectTrigger>
                          <SelectContent>
                            <SelectItem value="all">{t("allTransactions")}</SelectItem>
                            <SelectItem value="unreconciled">{t("unreconciledTransactions")}</SelectItem>
                          </SelectContent>
                        </Select>
                      </div>
                      <div className="grid gap-2">
                        <Label htmlFor="movement-account">{t("accounts")}</Label>
                        <Select value={transactionFilters.account_id || "all"} onValueChange={(value) => onTransactionFiltersChange({ account_id: value === "all" ? "" : value })}>
                          <SelectTrigger id="movement-account"><SelectValue /></SelectTrigger>
                          <SelectContent>
                            <SelectItem value="all">{t("allAccounts")}</SelectItem>
                            {accounts.map((item) => <SelectItem key={item.id} value={item.id}>{item.name}</SelectItem>)}
                          </SelectContent>
                        </Select>
                      </div>
                      <div className="grid gap-2">
                        <Label htmlFor="movement-category">{t("categories")}</Label>
                        <Select value={transactionFilters.category_id || "all"} onValueChange={(value) => onTransactionFiltersChange({ category_id: value === "all" ? "" : value })}>
                          <SelectTrigger id="movement-category"><SelectValue /></SelectTrigger>
                          <SelectContent>
                            <SelectItem value="all">{t("allCategories")}</SelectItem>
                            {allCategories.map((item) => <SelectItem key={item.id} value={item.id}>{item.name}</SelectItem>)}
                          </SelectContent>
                        </Select>
                      </div>
                      <div className="grid gap-2">
                        <Label htmlFor="movement-tag">{t("filterByTag")}</Label>
                        <Input id="movement-tag" maxLength={32} value={transactionFilters.tag} onChange={(event) => onTransactionFiltersChange({ tag: event.target.value })} placeholder={t("transactionTagsPlaceholder")} />
                      </div>
                      <div className="min-w-0">
                        <DateRangeFilter
                          range={transactionFilters.date_from || transactionFilters.date_to
                            ? {
                              from: dateFromIso(transactionFilters.date_from),
                              to: dateFromIso(transactionFilters.date_to),
                            }
                            : undefined}
                          onChange={(range: DateRange | undefined) => onTransactionFiltersChange({
                            date_from: range?.from ? isoFromDate(range.from) : "",
                            date_to: range?.to ? isoFromDate(range.to) : "",
                          })}
                          baseDate={monthEndDate}
                          minDate={monthStartDate}
                          maxDate={monthEndDate}
                          numberOfMonths={1}
                          presetKeys={["last7", "last30", "thisMonth"]}
                          inline
                        />
                      </div>
                    </div>
                    {advancedFilterCount > 0 && <div className="border-t border-zinc-200 p-2">
                      <Button type="button" variant="ghost" size="sm" className="w-full text-zinc-500" onClick={() => onTransactionFiltersChange({ account_id: "", category_id: "", tag: "", date_from: "", date_to: "", unreconciled_only: false })}>
                        <X />{t("clearFilters")}
                      </Button>
                    </div>}
                  </PopoverContent>
                </Popover>
              </div>
              {exportError && <div className="rounded-md border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700" role="alert">{exportError}</div>}
              {movementQuery.isError && <div className="rounded-md border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700" role="alert">{t("genericError")}</div>}
              {selectedMovementIds.length > 0 && <div role="status" aria-live="polite" className="flex flex-wrap items-center gap-3 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-2.5 text-sm">
                <span className="min-w-0 flex-1 font-medium">{selectedMovementIds.length} {t("transactionsSelected")}</span>
                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <Button type="button" variant="outline" disabled={exporting}>
                      <EllipsisVertical />{t("bulkActions")}<ChevronDown />
                    </Button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end">
                    <DropdownMenuItem disabled={reconcileTransactions.isPending} onSelect={() => reconcileTransactions.mutate({ ids: selectedMovementIds, reconciled: true })}>
                      {t("markReconciled")}
                    </DropdownMenuItem>
                    <DropdownMenuItem disabled={reconcileTransactions.isPending} onSelect={() => reconcileTransactions.mutate({ ids: selectedMovementIds, reconciled: false })}>
                      {t("markUnreconciled")}
                    </DropdownMenuItem>
                    <DropdownMenuSeparator />
                    <DropdownMenuItem disabled={exporting} onSelect={() => void exportFilteredTransactions(selectedMovementIds)}>
                      <Download />{t("exportSelected")}
                    </DropdownMenuItem>
                  </DropdownMenuContent>
                </DropdownMenu>
                <Button type="button" variant="ghost" onClick={() => setMovementRowSelection({})}>{t("clearSelection")}</Button>
              </div>}
              <Table className="w-full table-fixed sm:table-auto">
                <TableHeader>
                  {movementTable.getHeaderGroups().map((headerGroup) => (
                    <TableRow key={headerGroup.id} className="hover:bg-transparent">
                      {headerGroup.headers.map((header) => (
                        <TableHead
                          key={header.id}
                          className={[
                            header.column.id === "account" ? "hidden md:table-cell" : "",
                            header.column.id === "date" ? "hidden sm:table-cell" : "",
                            header.column.id === "amount" ? "hidden text-right sm:table-cell" : "",
                            header.column.id === "select" ? "w-10" : "",
                            header.column.id === "actions" ? "w-12 text-right sm:w-20" : "",
                          ].join(" ")}
                        >
                          {header.isPlaceholder ? null : header.column.getCanSort() ? (
                            <Button type="button" variant="ghost" size="sm" className="-ml-3 h-8 px-3" onClick={header.column.getToggleSortingHandler()}>
                              {flexRender(header.column.columnDef.header, header.getContext())}
                              {header.column.getIsSorted() === "asc" ? <ArrowUp /> : header.column.getIsSorted() === "desc" ? <ArrowDown /> : <ArrowUpDown />}
                            </Button>
                          ) : flexRender(header.column.columnDef.header, header.getContext())}
                        </TableHead>
                      ))}
                    </TableRow>
                  ))}
                </TableHeader>
                <TableBody>
                  {movementTable.getRowModel().rows.length ? movementTable.getRowModel().rows.map((row) => (
                    <TableRow key={row.id}>
                      {row.getVisibleCells().map((cell) => (
                        <TableCell
                          key={cell.id}
                          className={[
                            cell.column.id === "description" ? "min-w-0 sm:min-w-44" : "",
                            cell.column.id === "account" ? "hidden md:table-cell" : "",
                            cell.column.id === "date" ? "hidden sm:table-cell" : "",
                            cell.column.id === "amount" ? "hidden whitespace-nowrap text-right sm:table-cell" : "",
                            cell.column.id === "select" ? "w-10" : "",
                            cell.column.id === "actions" ? "w-12 whitespace-nowrap text-right sm:w-20" : "",
                          ].join(" ")}
                        >
                          {flexRender(cell.column.columnDef.cell, cell.getContext())}
                        </TableCell>
                      ))}
                    </TableRow>
                  )) : (
                    <TableRow>
                      <TableCell colSpan={movementColumns.length} className="h-28 text-center text-sm text-zinc-500">
                        {movementQuery.isPending ? t("loadingMovements") : transactionTotal ? t("noFilteredTransactions") : t("noMovements")}
                      </TableCell>
                    </TableRow>
                  )}
                </TableBody>
              </Table>
              <div className="flex flex-col gap-3 border-t border-zinc-200 pt-4 text-sm text-zinc-500 sm:flex-row sm:items-center sm:justify-between">
                <span>{transactionTotal} {t("results")}</span>
                <div className="flex items-center justify-between gap-3 sm:justify-end">
                  <span>{transactionTotalPages ? `${transactionPage} / ${transactionTotalPages}` : "0 / 0"}</span>
                  <div className="flex items-center gap-2">
                    <Label className="sr-only" htmlFor="movement-page-size">{t("rowsPerPage")}</Label>
                    <Select value={String(transactionFilters.page_size)} onValueChange={(value) => onTransactionFiltersChange({ page_size: Number(value), page: 1 })}>
                      <SelectTrigger id="movement-page-size" className="h-8 w-[76px]"><SelectValue /></SelectTrigger>
                      <SelectContent>{[10, 25, 50, 100].map((size) => <SelectItem key={size} value={String(size)}>{size}</SelectItem>)}</SelectContent>
                    </Select>
                    <div className="flex gap-1">
                      <Button type="button" variant="outline" size="icon" className="size-8" aria-label={t("firstPage")} disabled={transactionPage <= 1} onClick={() => onTransactionPageChange(1)}><ChevronsLeft /></Button>
                      <Button type="button" variant="outline" size="icon" className="size-8" aria-label={t("previousPage")} disabled={transactionPage <= 1} onClick={() => onTransactionPageChange(transactionPage - 1)}><ChevronLeft /></Button>
                      <Button type="button" variant="outline" size="icon" className="size-8" aria-label={t("nextPage")} disabled={transactionPage >= transactionTotalPages} onClick={() => onTransactionPageChange(transactionPage + 1)}><ChevronRight /></Button>
                      <Button type="button" variant="outline" size="icon" className="size-8" aria-label={t("lastPage")} disabled={transactionPage >= transactionTotalPages} onClick={() => onTransactionPageChange(transactionTotalPages)}><ChevronsRight /></Button>
                    </div>
                  </div>
                </div>
              </div>
            </CardContent>
           </Card>
      </div>
      {copyPlanOpen && <div className="copy-plan-overlay" onKeyDown={(event) => {
        if (event.key === "Escape" && !copyPlanSaving) setCopyPlanOpen(false);
      }}>
        <section className="copy-plan-dialog" role="dialog" aria-modal="true" aria-labelledby="copy-plan-title">
          <div className="copy-plan-dialog-heading">
            <h2 id="copy-plan-title">{t("copyPreviousPlan")}</h2>
            <p>{t("copyPlanDescription")}</p>
          </div>
          <div className="copy-plan-dialog-content">
            <p>{t("copyPlanSource")} <strong>{previousMonthLabel}</strong></p>
            {previousMonthQuery.isPending && <p role="status">{t("loading")}</p>}
            {previousMonthQuery.isError && <p className="copy-plan-dialog-error" role="alert">{t("copyPlanLoadError")}</p>}
            {previousMonthQuery.data && <>
              <div className="copy-plan-total"><span>{t("copyPlanPreviousTotal")}</span><strong>{formatMoney(copyablePreviousTotal)}</strong></div>
              {copyablePreviousTotal <= 0 && <p className="copy-plan-empty">{t("copyPlanEmpty")}</p>}
            </>}
            {copyPlanError && <p className="copy-plan-dialog-error" role="alert">{copyPlanError}</p>}
            <p className="copy-plan-warning">{t("copyPlanReplaceWarning")}</p>
          </div>
          <div className="copy-plan-dialog-actions">
            <Button type="button" variant="outline" disabled={copyPlanSaving} onClick={() => setCopyPlanOpen(false)}>{t("cancel")}</Button>
            <Button
              type="button"
              disabled={copyPlanSaving || previousMonthQuery.isPending || previousMonthQuery.isError || copyablePreviousTotal <= 0}
              onClick={() => void confirmCopyPreviousPlan()}
            ><Copy />{copyPlanSaving ? t("copyPlanSaving") : t("copyPlanConfirm")}</Button>
          </div>
        </section>
      </div>}
    </Main>
  </div>;

  function initials(name: string) {
    return name.trim().split(/\s+/).slice(0, 2).map((part) => part[0]?.toUpperCase() ?? "").join("");
  }
}

function UserSidebar({ account, collapsed, onToggle, onLogout, view, onNavigateView }: {
  account: Account;
  collapsed: boolean;
  onToggle: () => void;
  onLogout: () => void;
  view: FinanceView;
  onNavigateView?: (view: FinanceView) => void;
}) {
  const { t } = useI18n();
  const initials = account.display_name.trim().split(/\s+/).slice(0, 2).map((part) => part[0]?.toUpperCase() ?? "").join("");
  return <aside className="sidebar" data-sidebar-collapsed={collapsed}>
    <div className="sidebar-top">
      <a className="brand" href="/budgets" title="Budgets" onClick={(event) => { event.preventDefault(); onNavigateView?.("budgets"); }}><span className="brand-mark"><Wallet size={19} /></span><span>budgets<span className="brand-dot">.</span></span></a>
      <SidebarToggle collapsed={collapsed} onToggle={onToggle} controls="budgets-primary-navigation" />
    </div>
    <div className="workspace"><div className="workspace-avatar">{t("workspace").slice(0, 1)}</div><span><b>{t("workspace")}</b><small>{t("personalFinance")}</small></span><ChevronDown size={15} /></div>
    <nav id="budgets-primary-navigation" className="user-nav" aria-label={t("primaryNavigation")}>
      <p className="nav-label">{t("general").toUpperCase()}</p>
      <button type="button" className={`nav-item${view === "close" ? " selected" : ""}`} aria-current={view === "close" ? "page" : undefined} aria-label={t("monthlyClose")} title={collapsed ? t("monthlyClose") : undefined} data-tooltip={collapsed ? t("monthlyClose") : undefined} onClick={() => onNavigateView?.("close")}><CalendarDays size={17} /><span>{t("monthlyClose")}</span></button>
      <button type="button" className={`nav-item${view === "budgets" ? " selected" : ""}`} aria-current={view === "budgets" ? "page" : undefined} aria-label={t("budgets")} title={collapsed ? t("budgets") : undefined} data-tooltip={collapsed ? t("budgets") : undefined} onClick={() => onNavigateView?.("budgets")}><CalendarDays size={17} /><span>{t("budgets")}</span></button>
        <button type="button" className={`nav-item${view === "movements" ? " selected" : ""}`} aria-current={view === "movements" ? "page" : undefined} title={collapsed ? t("movements") : undefined} aria-label={t("movements")} data-tooltip={collapsed ? t("movements") : undefined} onClick={() => onNavigateView?.("movements")}><ArrowLeft size={17} /><span>{t("movements")}</span></button>
       <button type="button" className={`nav-item${view === "accounts" ? " selected" : ""}`} aria-current={view === "accounts" ? "page" : undefined} title={collapsed ? t("accounts") : undefined} aria-label={t("accounts")} data-tooltip={collapsed ? t("accounts") : undefined} onClick={() => onNavigateView?.("accounts")}><Wallet size={17} /><span>{t("accounts")}</span></button>
       <button type="button" className={`nav-item${view === "categories" ? " selected" : ""}`} aria-current={view === "categories" ? "page" : undefined} title={collapsed ? t("categories") : undefined} aria-label={t("categories")} data-tooltip={collapsed ? t("categories") : undefined} onClick={() => onNavigateView?.("categories")}><Settings size={17} /><span>{t("categories")}</span></button>
       <button type="button" className={`nav-item${view === "reports" ? " selected" : ""}`} aria-current={view === "reports" ? "page" : undefined} title={collapsed ? t("financialReports") : undefined} aria-label={t("financialReports")} data-tooltip={collapsed ? t("financialReports") : undefined} onClick={() => onNavigateView?.("reports")}><Activity size={17} /><span>{t("financialReports")}</span></button>
    </nav>
    <div className="sidebar-bottom"><button type="button" className="nav-item nav-disabled" disabled title={t("comingSoon")} aria-label={`${t("help")}: ${t("comingSoon")}`} data-tooltip={collapsed ? `${t("help")}: ${t("comingSoon")}` : undefined}><CircleHelp size={17} /><span>{t("help")}</span></button><div className="user-profile"><div className="user-avatar">{initials}</div><span><b>{account.display_name}</b><small>{account.email}</small></span><button className="logout-icon" title={t("logout")} aria-label={t("logout")} onClick={onLogout}><LogOut size={16} /></button></div></div>
  </aside>;
}
