import type { MessageKey } from "../i18n";
import type {
  BudgetCategory,
  FinancialAccount,
  FinancialTransaction,
  RecurringTransaction,
} from "../types";

type Translate = (key: MessageKey) => string;

function transactionTypeLabel(kind: FinancialTransaction["kind"], t: Translate): string {
  return t(kind === "income" ? "incomeType" : kind === "expense" ? "expenseType" : "transferType");
}

function saveWorkbook(buffer: ArrayBuffer, filename: string) {
  const blob = new Blob([buffer], {
    type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
  });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  link.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export async function exportTransactionsXlsx(
  rows: FinancialTransaction[],
  month: string,
  selectedIds: string[] | undefined,
  t: Translate,
) {
  const selected = selectedIds ? new Set(selectedIds) : null;
  const exportRows = selected ? rows.filter((row) => selected.has(row.id)) : rows;
  const XLSX = await import("@e965/xlsx");
  const headers = [
    t("excelDate"), t("excelType"), t("excelAccount"), t("excelCategory"),
    t("excelAmount"), t("excelCurrency"), t("excelDestination"), t("excelNote"), t("transactionTags"),
  ];
  const sheet = XLSX.utils.aoa_to_sheet([
    headers,
    ...exportRows.map((item) => [
      item.occurred_on,
      transactionTypeLabel(item.kind, t),
      item.account_name,
      item.category_name ?? "",
      item.amount_minor / 100,
      item.currency,
      item.transfer_account_name ?? "",
      item.note,
      (item.tags ?? []).join(", "),
    ]),
  ]);
  for (let row = 2; row <= exportRows.length + 1; row += 1) {
    const amountCell = sheet[`E${row}`];
    if (amountCell) amountCell.z = "#,##0.00;[Red]-#,##0.00";
  }
  sheet["!autofilter"] = { ref: `A1:I${exportRows.length + 1}` };
  sheet["!cols"] = [
    { wch: 14 }, { wch: 17 }, { wch: 22 }, { wch: 22 },
    { wch: 16 }, { wch: 12 }, { wch: 22 }, { wch: 36 }, { wch: 28 },
  ];
  const workbook = XLSX.utils.book_new();
  XLSX.utils.book_append_sheet(workbook, sheet, t("excelSheetName"));
  const buffer = XLSX.write(workbook, { bookType: "xlsx", type: "array" });
  saveWorkbook(buffer, `budgets-movements-${month.slice(0, 7)}${selectedIds ? "-selected" : ""}.xlsx`);
}

export async function exportRecurringXlsx(
  recurring: RecurringTransaction[],
  accounts: FinancialAccount[],
  categories: BudgetCategory[],
  selectedIds: string[] | undefined,
  t: Translate,
) {
  const selected = selectedIds ? new Set(selectedIds) : null;
  const exportRows = selected ? recurring.filter((item) => selected.has(item.id)) : recurring;
  const accountById = new Map(accounts.map((account) => [account.id, account]));
  const categoryById = new Map(categories.map((category) => [category.id, category]));
  const XLSX = await import("@e965/xlsx");
  const headers = [
    t("excelType"), t("excelAccount"), t("excelCategory"), t("excelAmount"),
    t("excelCurrency"), t("frequency"), t("nextDue"), t("excelDestination"),
    t("excelNote"), t("status"),
  ];
  const rows = exportRows.map((item) => [
    transactionTypeLabel(item.kind, t),
    accountById.get(item.account_id)?.name ?? "",
    categoryById.get(item.category_id ?? "")?.name ?? "",
    item.amount_minor / 100,
    accountById.get(item.account_id)?.currency ?? "",
    t(item.frequency),
    item.next_due_on,
    accountById.get(item.transfer_account_id ?? "")?.name ?? "",
    item.note,
    t(item.paused ? "recurringPaused" : "activeRecurring"),
  ]);
  const sheet = XLSX.utils.aoa_to_sheet([headers, ...rows]);
  for (let row = 2; row <= rows.length + 1; row += 1) {
    const amountCell = sheet[`D${row}`];
    if (amountCell) amountCell.z = "#,##0.00;[Red]-#,##0.00";
  }
  sheet["!autofilter"] = { ref: `A1:J${rows.length + 1}` };
  sheet["!cols"] = [
    { wch: 17 }, { wch: 22 }, { wch: 22 }, { wch: 16 }, { wch: 12 },
    { wch: 14 }, { wch: 14 }, { wch: 22 }, { wch: 36 }, { wch: 14 },
  ];
  const workbook = XLSX.utils.book_new();
  XLSX.utils.book_append_sheet(workbook, sheet, t("recurringTransactions"));
  const buffer = XLSX.write(workbook, { bookType: "xlsx", type: "array" });
  saveWorkbook(buffer, `budgets-recurring${selectedIds ? "-selected" : ""}.xlsx`);
}
