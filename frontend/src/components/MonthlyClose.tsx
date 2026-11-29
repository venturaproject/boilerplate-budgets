import { useQuery } from "@tanstack/react-query";
import { AlertCircle, ArrowRight, CheckCircle2, CircleHelp } from "lucide-react";
import type { MonthOverview, TransactionFilters } from "../types";
import { useI18n } from "../i18n";
import { financeApi } from "../services/finance-api";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "./ui/card";
import { Button } from "./ui/button";

const emptyFilters: TransactionFilters = {
  query: "", kind: "", account_id: "", category_id: "", tag: "", unclassified: false, unreconciled_only: false,
  date_from: "", date_to: "", page: 1, page_size: 100, sort_by: "date", sort_order: "desc",
};

export function MonthlyClose({ month, overview, onOpenUnclassified, onOpenUnreconciled, onOpenBudgets }: {
  month: string;
  overview: MonthOverview | null | undefined;
  onOpenUnclassified: () => void;
  onOpenUnreconciled: () => void;
  onOpenBudgets: () => void;
}) {
  const { t } = useI18n();
  const transactionsQuery = useQuery({
    queryKey: ["monthly-close-transactions", month],
    queryFn: async ({ signal }) => {
      const first = await financeApi.transactions(month, emptyFilters, signal);
      const transactions = [...first.items];
      for (let page = 2; page <= first.total_pages; page += 1) {
        transactions.push(...(await financeApi.transactions(month, { ...emptyFilters, page }, signal)).items);
      }
      return transactions;
    },
  });
  const transactions = transactionsQuery.data ?? [];
  const uncategorized = transactions.filter((item) => item.kind !== "transfer" && !item.category_id).length;
  const unreconciled = transactions.filter((item) => !item.reconciled).length;
  const overBudget = (overview?.categories ?? []).filter((line) => line.spent_minor > line.planned_minor + line.carryover_minor);
  const pendingCount = uncategorized + unreconciled + overBudget.length;
  const reviewDataReady = !transactionsQuery.isPending && !transactionsQuery.isError && overview != null;
  const reviewComplete = reviewDataReady && pendingCount === 0;

  return <div className="grid gap-5">
    <Card>
      <CardHeader>
        <CardTitle>{t("monthlyClose")}</CardTitle>
        <CardDescription>{t("monthlyCloseDescription")}</CardDescription>
      </CardHeader>
      <CardContent className="grid gap-3 sm:grid-cols-3">
        <article className="rounded-lg border border-zinc-200 p-4">
          <p className="text-sm font-medium">{t("closeUncategorized")}</p>
          <p className="mt-2 text-2xl font-semibold tabular-nums">{transactionsQuery.isPending ? "—" : uncategorized}</p>
          <Button className="mt-3" variant="outline" size="sm" onClick={onOpenUnclassified} disabled={uncategorized === 0}>{t("reviewTransactions")}<ArrowRight /></Button>
        </article>
        <article className="rounded-lg border border-zinc-200 p-4">
          <p className="text-sm font-medium">{t("closeUnreconciled")}</p>
          <p className="mt-2 text-2xl font-semibold tabular-nums">{transactionsQuery.isPending ? "—" : unreconciled}</p>
          <Button className="mt-3" variant="outline" size="sm" onClick={onOpenUnreconciled} disabled={unreconciled === 0}>{t("reviewTransactions")}<ArrowRight /></Button>
        </article>
        <article className="rounded-lg border border-zinc-200 p-4">
          <p className="text-sm font-medium">{t("closeOverBudget")}</p>
          <p className="mt-2 text-2xl font-semibold tabular-nums">{overBudget.length}</p>
          <Button className="mt-3" variant="outline" size="sm" onClick={onOpenBudgets} disabled={overBudget.length === 0}>{t("reviewTransactions")}<ArrowRight /></Button>
        </article>
      </CardContent>
      {(transactionsQuery.isError || !overview) && <CardContent className="pt-0">
        <p role="alert" className="text-sm text-rose-700">{t(transactionsQuery.isError ? "monthlyCloseLoadError" : "monthlyCloseBudgetUnavailable")}</p>
      </CardContent>}
    </Card>
    <Card>
      <CardHeader>
        <CardTitle>{reviewComplete ? t("monthCloseComplete") : t("monthCloseChecklist")}</CardTitle>
        <CardDescription>{t("monthCloseChecklistDescription")}</CardDescription>
      </CardHeader>
      <CardContent className="grid gap-2">
        {[
          { done: reviewDataReady && uncategorized === 0, label: t("closeUncategorized") },
          { done: reviewDataReady && unreconciled === 0, label: t("closeUnreconciled") },
          { done: reviewDataReady && overBudget.length === 0, label: t("closeOverBudget") },
        ].map((item) => <div key={item.label} className="flex items-center gap-2 text-sm">
          {item.done ? <CheckCircle2 className="size-4 text-emerald-600" /> : <AlertCircle className="size-4 text-amber-600" />}
          <span>{item.label}</span>
        </div>)}
        <p className="mt-2 flex items-start gap-2 text-xs text-zinc-500"><CircleHelp className="mt-0.5 size-3.5 shrink-0" />{t("monthCloseDisclaimer")}</p>
      </CardContent>
    </Card>
  </div>;
}
