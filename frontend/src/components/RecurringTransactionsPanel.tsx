import { useMemo, useState } from "react";
import { getCoreRowModel, getPaginationRowModel, getSortedRowModel, useReactTable, type ColumnDef, type RowSelectionState, type SortingState } from "@tanstack/react-table";
import { Download, EllipsisVertical, Plus } from "lucide-react";
import type { BudgetCategory, FinancialAccount, RecurringTransaction } from "../types";
import { useI18n } from "../i18n";
import { Button } from "./ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "./ui/card";
import { Label } from "./ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "./ui/select";
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger } from "./ui/dropdown-menu";
import { Checkbox } from "./ui/checkbox";
import { DataTable } from "./DataTable";

interface RecurringTransactionsPanelProps {
  transactions: RecurringTransaction[];
  accounts: FinancialAccount[];
  categories: BudgetCategory[];
  currency: string;
  updatePending: boolean;
  onAdd: () => void;
  onEdit: (item: RecurringTransaction) => void;
  onRecord: (id: string) => Promise<void>;
  onSkip: (id: string) => Promise<void>;
  onToggle: (id: string, paused: boolean) => Promise<void>;
  onExport: (selectedIds?: string[]) => Promise<void>;
}

export function RecurringTransactionsPanel({
  transactions, accounts, categories, currency, updatePending,
  onAdd, onEdit, onRecord, onSkip, onToggle, onExport,
}: RecurringTransactionsPanelProps) {
  const { language, t } = useI18n();
  const locale = language === "es" ? "es-ES" : "en-GB";
  const [rowSelection, setRowSelection] = useState<RowSelectionState>({});
  const [sorting, setSorting] = useState<SortingState>([]);
  const [statusFilter, setStatusFilter] = useState<"all" | "active" | "paused">("all");
  const [frequencyFilter, setFrequencyFilter] = useState("all");
  const [accountFilter, setAccountFilter] = useState("all");
  const [error, setError] = useState("");
  const [recordingItem, setRecordingItem] = useState<RecurringTransaction | null>(null);
  const [recording, setRecording] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [exportError, setExportError] = useState("");
  const filteredTransactions = useMemo(() => transactions.filter((item) =>
    (statusFilter === "all" || (statusFilter === "paused") === item.paused)
    && (frequencyFilter === "all" || frequencyFilter === item.frequency)
    && (accountFilter === "all" || accountFilter === item.account_id),
  ), [accountFilter, frequencyFilter, statusFilter, transactions]);
  const selectedIds = Object.entries(rowSelection).filter(([, selected]) => selected).map(([id]) => id);

  const columns = useMemo<ColumnDef<RecurringTransaction>[]>(() => [
    {
      id: "select",
      enableSorting: false,
      header: ({ table }) => <Checkbox aria-label={t("selectAllRecurringOnPage")} checked={table.getIsAllPageRowsSelected()} onCheckedChange={(checked) => table.toggleAllPageRowsSelected(checked)} />,
      cell: ({ row }) => <Checkbox aria-label={`${t("selectRecurring")} · ${row.original.note || t("recurringTransactions")}`} checked={row.getIsSelected()} onCheckedChange={(checked) => row.toggleSelected(checked)} />,
    },
    {
      id: "description",
      accessorFn: (item) => item.note || item.kind,
      header: t("description"),
      cell: ({ row }) => <div className="grid gap-1"><span className="font-medium">{row.original.note || t(row.original.kind === "income" ? "incomeType" : row.original.kind === "expense" ? "expenseType" : "transferType")}</span><span className="text-xs text-zinc-500">{t(row.original.frequency)} · {row.original.paused ? t("recurringPaused") : `${t("nextDue")}: ${row.original.next_due_on}`}</span></div>,
    },
    {
      id: "account",
      accessorFn: (item) => accounts.find((account) => account.id === item.account_id)?.name ?? "",
      header: t("account"),
      cell: ({ row }) => accounts.find((account) => account.id === row.original.account_id)?.name ?? "",
    },
    {
      id: "classification",
      accessorFn: (item) => item.kind === "transfer"
        ? accounts.find((account) => account.id === item.transfer_account_id)?.name ?? ""
        : categories.find((category) => category.id === item.category_id)?.name ?? "",
      header: t("recurringClassification"),
      cell: ({ row }) => row.original.kind === "transfer"
        ? <span>{t("excelDestination")}: {accounts.find((account) => account.id === row.original.transfer_account_id)?.name ?? t("notAvailable")}</span>
        : categories.find((category) => category.id === row.original.category_id)?.name ?? t("notAvailable"),
    },
    {
      accessorKey: "amount_minor",
      header: t("amount"),
      cell: ({ row }) => {
        const accountCurrency = accounts.find((account) => account.id === row.original.account_id)?.currency ?? currency;
        return <span className="tabular-nums">{new Intl.NumberFormat(locale, { style: "currency", currency: accountCurrency }).format(row.original.amount_minor / 100)}</span>;
      },
    },
    {
      id: "actions",
      enableSorting: false,
      header: () => <span className="sr-only">{t("actions")}</span>,
      cell: ({ row }) => <DropdownMenu>
        <DropdownMenuTrigger asChild><Button type="button" variant="ghost" size="icon" className="size-8" aria-label={`${t("actions")} · ${row.original.note || t("recurringTransactions")}`}><EllipsisVertical /></Button></DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuItem onSelect={() => onEdit(row.original)}>{t("editRecurring")}</DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem disabled={row.original.paused} onSelect={() => { setError(""); setRecordingItem(row.original); }}>{t("recordOccurrence")}</DropdownMenuItem>
          <DropdownMenuItem disabled={row.original.paused} onSelect={() => void process(row.original.id, "skip")}>{t("skipOccurrence")}</DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem disabled={updatePending} onSelect={() => void toggle(row.original.id, !row.original.paused)}>{t(row.original.paused ? "resumeRecurring" : "pauseRecurring")}</DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>,
    },
  ], [accounts, categories, currency, locale, onEdit, t, updatePending]);

  const table = useReactTable({
    data: filteredTransactions,
    columns,
    state: { sorting, rowSelection },
    getRowId: (row) => row.id,
    enableRowSelection: true,
    onRowSelectionChange: setRowSelection,
    onSortingChange: setSorting,
    initialState: { pagination: { pageSize: 10 } },
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getPaginationRowModel: getPaginationRowModel(),
  });

  async function process(id: string, action: "record" | "skip") {
    setError("");
    try {
      if (action === "record") await onRecord(id);
      else await onSkip(id);
    } catch {
      setError(t("recurringActionFailed"));
    }
  }

  async function toggle(id: string, paused: boolean) {
    setError("");
    try {
      await onToggle(id, paused);
    } catch {
      setError(t("recurringUpdateError"));
    }
  }

  async function confirmRecord() {
    if (!recordingItem || recording) return;
    setRecording(true);
    setError("");
    try {
      await onRecord(recordingItem.id);
      setRecordingItem(null);
    } catch {
      setError(t("recurringActionFailed"));
    } finally {
      setRecording(false);
    }
  }

  async function exportSelected(ids?: string[]) {
    setExportError("");
    setExporting(true);
    try {
      await onExport(ids);
    } catch {
      setExportError(t("exportFailed"));
    } finally {
      setExporting(false);
    }
  }

  return <>
    <Card className="mt-5">
      <CardHeader className="flex flex-col items-start justify-between gap-4 border-b border-zinc-200 sm:flex-row sm:items-center">
        <div><CardTitle className="text-base">{t("recurringTransactions")}</CardTitle><CardDescription className="mt-1">{t("recurringDescription")}</CardDescription></div>
        <Button type="button" onClick={onAdd}><Plus />{t("newRecurring")}</Button>
      </CardHeader>
      {error && <div className="mx-6 mt-4 rounded-md border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700" role="alert">{error}</div>}
      <CardContent className="pt-0">
        {exportError && <div className="mb-4 rounded-md border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700" role="alert">{exportError}</div>}
        <div className="mb-4 grid gap-3 border-b border-zinc-200 pb-4 sm:grid-cols-3">
          <div className="grid gap-1.5"><Label htmlFor="recurring-status-filter">{t("status")}</Label><Select value={statusFilter} onValueChange={(value) => { setStatusFilter(value as typeof statusFilter); setRowSelection({}); }}><SelectTrigger id="recurring-status-filter"><SelectValue /></SelectTrigger><SelectContent><SelectItem value="all">{t("allStatuses")}</SelectItem><SelectItem value="active">{t("activeRecurring")}</SelectItem><SelectItem value="paused">{t("recurringPaused")}</SelectItem></SelectContent></Select></div>
          <div className="grid gap-1.5"><Label htmlFor="recurring-frequency-filter">{t("frequency")}</Label><Select value={frequencyFilter} onValueChange={(value) => { setFrequencyFilter(value); setRowSelection({}); }}><SelectTrigger id="recurring-frequency-filter"><SelectValue /></SelectTrigger><SelectContent><SelectItem value="all">{t("allFrequencies")}</SelectItem><SelectItem value="daily">{t("daily")}</SelectItem><SelectItem value="weekly">{t("weekly")}</SelectItem><SelectItem value="monthly">{t("monthly")}</SelectItem><SelectItem value="yearly">{t("yearly")}</SelectItem></SelectContent></Select></div>
          <div className="grid gap-1.5"><Label htmlFor="recurring-account-filter">{t("account")}</Label><Select value={accountFilter} onValueChange={(value) => { setAccountFilter(value); setRowSelection({}); }}><SelectTrigger id="recurring-account-filter"><SelectValue /></SelectTrigger><SelectContent><SelectItem value="all">{t("allAccounts")}</SelectItem>{accounts.map((item) => <SelectItem key={item.id} value={item.id}>{item.name}</SelectItem>)}</SelectContent></Select></div>
        </div>
        {selectedIds.length > 0 && <div role="status" aria-live="polite" className="mb-4 flex flex-wrap items-center gap-3 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-2.5 text-sm">
          <span className="min-w-0 flex-1 font-medium">{selectedIds.length} {t("of")} {filteredTransactions.length} {t("recurringSelected")}</span>
          {selectedIds.length < filteredTransactions.length && <Button type="button" variant="ghost" onClick={() => setRowSelection(Object.fromEntries(filteredTransactions.map((item) => [item.id, true])))}>{t("selectAllRecurring")}</Button>}
          <Button type="button" variant="outline" disabled={exporting} onClick={() => void exportSelected(selectedIds)}><Download />{exporting ? t("exporting") : t("exportSelected")}</Button>
          <Button type="button" variant="ghost" onClick={() => setRowSelection({})}>{t("clearSelection")}</Button>
        </div>}
        {transactions.length ? <DataTable table={table} emptyMessage={t(filteredTransactions.length ? "noRecurringMatches" : "noRecurringTransactions")} /> : <p className="py-6 text-center text-sm text-zinc-500">{t("noRecurringTransactions")}</p>}
      </CardContent>
    </Card>
    {recordingItem && <div className="copy-plan-overlay" onKeyDown={(event) => { if (event.key === "Escape" && !recording) setRecordingItem(null); }} onMouseDown={(event) => { if (event.target === event.currentTarget && !recording) setRecordingItem(null); }}>
      <section className="copy-plan-dialog" role="alertdialog" aria-modal="true" aria-labelledby="recurring-record-title">
        <div className="copy-plan-dialog-heading"><h2 id="recurring-record-title">{t("confirmRecurringRecordTitle")}</h2><p>{t("confirmRecurringRecordDescription")}</p></div>
        <div className="copy-plan-dialog-content">
          <p><strong>{recordingItem.note || t(recordingItem.kind === "income" ? "incomeType" : recordingItem.kind === "expense" ? "expenseType" : "transferType")}</strong></p>
          <p>{t("account")}: <strong>{accounts.find((item) => item.id === recordingItem.account_id)?.name ?? t("notAvailable")}</strong></p>
          <p>{t("nextDue")}: <strong>{recordingItem.next_due_on}</strong></p>
          <p>{t("amount")}: <strong>{new Intl.NumberFormat(locale, { style: "currency", currency: accounts.find((item) => item.id === recordingItem.account_id)?.currency ?? currency }).format(recordingItem.amount_minor / 100)}</strong></p>
          {error && <p className="copy-plan-dialog-error" role="alert">{error}</p>}
        </div>
        <div className="copy-plan-dialog-actions"><Button type="button" variant="outline" disabled={recording} onClick={() => setRecordingItem(null)}>{t("cancel")}</Button><Button type="button" disabled={recording} onClick={() => void confirmRecord()}>{recording ? t("loading") : t("recordOccurrence")}</Button></div>
      </section>
    </div>}
  </>;
}
