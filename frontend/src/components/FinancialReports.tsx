import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { ArrowDownRight, ArrowUpRight, Wallet } from "lucide-react";
import { useState, type ReactNode } from "react";
import type { DateRange } from "react-day-picker";
import type { BudgetCategory, FinancialAccount } from "../types";
import { useI18n } from "../i18n";
import { financeApi } from "../services/finance-api";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "./ui/card";
import { Label } from "./ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "./ui/select";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "./ui/table";
import { DateRangeFilter } from "./DateRangeFilter";
import { MonthlyBarChart } from "./FinanceCharts";
import { CashFlowForecast } from "./CashFlowForecast";

interface FinancialReportsProps {
  accounts: FinancialAccount[];
  categories: BudgetCategory[];
  showSectionHeading?: boolean;
}

function initialFromDate(): Date {
  const now = new Date();
  return new Date(now.getFullYear(), now.getMonth() - 11, 1);
}

function dateValue(date: Date): string {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
}

function monthDistance(from: string, to: string): number {
  const [fromYear, fromMonth] = from.split("-").map(Number);
  const [toYear, toMonth] = to.split("-").map(Number);
  return (toYear - fromYear) * 12 + toMonth - fromMonth;
}

export function FinancialReports({ accounts, categories, showSectionHeading = true }: FinancialReportsProps) {
  const { language, t } = useI18n();
  const [range, setRange] = useState<DateRange | undefined>(() => ({
    from: initialFromDate(),
    to: new Date(),
  }));
  const [accountId, setAccountId] = useState("all");
  const [categoryId, setCategoryId] = useState("all");
  const locale = language === "es" ? "es-ES" : "en-GB";
  const dateFrom = range?.from ? dateValue(range.from) : "";
  const dateTo = range?.to ? dateValue(range.to) : "";
  const completeRange = Boolean(dateFrom && dateTo);
  const validOrder = completeRange && dateFrom <= dateTo;
  const validLimit = validOrder && monthDistance(dateFrom, dateTo) < 36;
  const validPeriod = validOrder && validLimit;
  const query = useQuery({
    queryKey: ["finance-report", dateFrom, dateTo, accountId, categoryId],
    queryFn: ({ signal }) => financeApi.report({
      date_from: dateFrom,
      date_to: dateTo,
      account_id: accountId === "all" ? undefined : accountId,
      category_id: categoryId === "all" ? undefined : categoryId,
    }, signal),
    enabled: validPeriod,
    placeholderData: keepPreviousData,
  });
  const report = query.data;
  // Keep reports usable when cached data predates one of the optional breakdowns.
  const monthly = report?.monthly ?? [];
  const categoryLines = report?.categories ?? [];
  const accountLines = report?.accounts ?? [];
  const money = (minor: number) => report
    ? new Intl.NumberFormat(locale, { style: "currency", currency: report.currency }).format(minor / 100)
    : "—";
  const monthLabel = (month: string, short = false) => new Intl.DateTimeFormat(locale, {
    month: short ? "short" : "long",
    ...(short ? { year: "2-digit" as const } : { year: "numeric" as const }),
  }).format(new Date(`${month}T12:00:00`));
  const netMinor = report ? report.income_minor - report.expense_minor : 0;
  const compactMoney = (minor: number) => report
    ? new Intl.NumberFormat(locale, { notation: "compact", maximumFractionDigits: 1 }).format(minor / 100)
    : "";

  return (
    <section id="financial-reports" className="bo-financial-reports mt-5 grid min-w-0 gap-5">
      <CashFlowForecast />
      {showSectionHeading && (
        <div>
          <p className="text-xs font-semibold uppercase tracking-wide text-emerald-700">{t("reportsEyebrow")}</p>
          <h2 className="mt-1 text-xl font-semibold text-zinc-900">{t("financialReports")}</h2>
          <p className="mt-1 text-sm text-zinc-500">{t("financialReportsDescription")}</p>
        </div>
      )}

      <Card>
        <CardHeader className="border-b border-zinc-200">
          <CardTitle className="text-base">{t("reportDateRange")}</CardTitle>
          <CardDescription>{t("reportDateRangeDescription")}</CardDescription>
        </CardHeader>
        <CardContent className="grid gap-4 pt-5 sm:grid-cols-2 lg:grid-cols-[minmax(16rem,1.5fr)_repeat(2,minmax(12rem,1fr))]">
          <div className="grid min-w-0 gap-2">
            <Label>{t("dateRange")}</Label>
            <DateRangeFilter range={range} onChange={setRange} numberOfMonths={2} />
          </div>
          <div className="grid min-w-0 gap-2">
            <Label htmlFor="report-account">{t("account")}</Label>
            <Select value={accountId} onValueChange={setAccountId}>
              <SelectTrigger id="report-account"><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem value="all">{t("allAccounts")}</SelectItem>
                {accounts.map((account) => <SelectItem key={account.id} value={account.id}>{account.name}</SelectItem>)}
              </SelectContent>
            </Select>
          </div>
          <div className="grid min-w-0 gap-2">
            <Label htmlFor="report-category">{t("category")}</Label>
            <Select value={categoryId} onValueChange={setCategoryId}>
              <SelectTrigger id="report-category"><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem value="all">{t("allCategories")}</SelectItem>
                {categories.map((category) => <SelectItem key={category.id} value={category.id}>{category.name}</SelectItem>)}
              </SelectContent>
            </Select>
          </div>
        </CardContent>
      </Card>

      {!completeRange ? (
        <ReportMessage>{t("reportSelectRange")}</ReportMessage>
      ) : !validOrder ? (
        <ReportMessage variant="error">{t("reportInvalidPeriod")}</ReportMessage>
      ) : !validLimit ? (
        <ReportMessage variant="error">{t("reportRangeLimit")}</ReportMessage>
      ) : query.isError ? (
        <ReportMessage variant="error">{t("reportLoadError")}</ReportMessage>
      ) : query.isPending ? (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3" role="status" aria-label={t("loadingReport")}>
          {[0, 1, 2].map((item) => <div key={item} className="h-32 animate-pulse rounded-xl border border-zinc-200 bg-zinc-50" />)}
        </div>
      ) : report && (
        <div className="grid min-w-0 gap-5">
          {query.isFetching && <p className="text-xs text-zinc-500" role="status">{t("loadingReport")}</p>}
          <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
            <MetricCard
              label={t("reportIncome")}
              value={money(report.income_minor)}
              icon={<ArrowUpRight className="size-4" />}
              tone="income"
            />
            <MetricCard
              label={t("reportExpenses")}
              value={money(report.expense_minor)}
              icon={<ArrowDownRight className="size-4" />}
              tone="expense"
            />
            <MetricCard
              label={t("reportNet")}
              value={money(netMinor)}
              icon={<Wallet className="size-4" />}
              tone={netMinor >= 0 ? "income" : "expense"}
            />
          </div>

          <Card>
            <CardHeader>
              <CardTitle>{t("monthlyTrend")}</CardTitle>
              <CardDescription>{t("monthlyTrendDescription")}</CardDescription>
            </CardHeader>
            <CardContent>
              {monthly.length ? (
                <MonthlyBarChart
                  data={monthly.map((item) => ({
                    key: item.month,
                    label: monthLabel(item.month, true),
                    title: monthLabel(item.month),
                    incomeMinor: item.income_minor,
                    expenseMinor: item.expense_minor,
                  }))}
                  formatValue={compactMoney}
                  incomeLabel={t("reportIncome")}
                  expenseLabel={t("reportExpenses")}
                  ariaLabel={t("monthlyTrend")}
                />
              ) : <ReportMessage>{t("reportNoMonthlyData")}</ReportMessage>}
            </CardContent>
          </Card>

          <div className="grid min-w-0 gap-5 xl:grid-cols-2">
            <Card className="min-w-0">
              <CardHeader>
                <CardTitle>{t("reportByCategory")}</CardTitle>
                <CardDescription>{t("reportByCategoryDescription")}</CardDescription>
              </CardHeader>
              <CardContent>
                <div className="overflow-x-auto">
                  <Table>
                    <TableHeader><TableRow>
                      <TableHead>{t("category")}</TableHead>
                      <TableHead>{t("reportType")}</TableHead>
                      <TableHead className="text-right">{t("amount")}</TableHead>
                    </TableRow></TableHeader>
                    <TableBody>
                      {categoryLines.length ? categoryLines.map((line) => (
                        <TableRow key={`${line.category_id}-${line.kind}`}>
                          <TableCell className="font-medium">{line.category_name}</TableCell>
                          <TableCell>{t(line.kind === "income" ? "incomeType" : "expenseType")}</TableCell>
                          <TableCell className="text-right font-semibold tabular-nums">{money(line.amount_minor)}</TableCell>
                        </TableRow>
                      )) : <TableRow><TableCell colSpan={3} className="h-24 text-center text-sm text-zinc-500">{t("reportNoCategoryData")}</TableCell></TableRow>}
                    </TableBody>
                  </Table>
                </div>
              </CardContent>
            </Card>

            <Card className="min-w-0">
              <CardHeader>
                <CardTitle>{t("reportByAccount")}</CardTitle>
                <CardDescription>{t("reportByAccountDescription")}</CardDescription>
              </CardHeader>
              <CardContent>
                <div className="overflow-x-auto">
                  <Table>
                    <TableHeader><TableRow>
                      <TableHead>{t("account")}</TableHead>
                      <TableHead className="text-right">{t("reportIncome")}</TableHead>
                      <TableHead className="text-right">{t("reportExpenses")}</TableHead>
                    </TableRow></TableHeader>
                    <TableBody>
                      {accountLines.length ? accountLines.map((line) => (
                        <TableRow key={line.account_id}>
                          <TableCell className="font-medium">{line.account_name}</TableCell>
                          <TableCell className="text-right font-medium tabular-nums text-emerald-700">{money(line.income_minor)}</TableCell>
                          <TableCell className="text-right font-medium tabular-nums text-rose-700">{money(line.expense_minor)}</TableCell>
                        </TableRow>
                      )) : <TableRow><TableCell colSpan={3} className="h-24 text-center text-sm text-zinc-500">{t("reportNoAccountData")}</TableCell></TableRow>}
                    </TableBody>
                  </Table>
                </div>
              </CardContent>
            </Card>
          </div>

          <p className="text-xs text-zinc-500">{t("transfersExcludedFromReport")}</p>
        </div>
      )}
    </section>
  );
}

function MetricCard({ label, value, icon, tone }: {
  label: string;
  value: string;
  icon: ReactNode;
  tone: "income" | "expense";
}) {
  const positive = tone === "income";
  return (
    <Card>
      <CardHeader className="flex-row items-start justify-between space-y-0 pb-3">
        <CardDescription>{label}</CardDescription>
        <span className={`grid size-8 place-items-center rounded-md ${positive ? "bg-emerald-50 text-emerald-700" : "bg-rose-50 text-rose-700"}`}>{icon}</span>
      </CardHeader>
      <CardContent className="pt-0">
        <p className="text-2xl font-semibold tracking-tight tabular-nums text-zinc-900">{value}</p>
      </CardContent>
    </Card>
  );
}

function ReportMessage({ children, variant = "muted" }: {
  children: ReactNode;
  variant?: "muted" | "error";
}) {
  return (
    <div
      className={`rounded-lg border px-4 py-6 text-center text-sm ${
        variant === "error"
          ? "border-rose-200 bg-rose-50 text-rose-700"
          : "border-dashed border-zinc-300 bg-zinc-50 text-zinc-500"
      }`}
      role={variant === "error" ? "alert" : "status"}
    >
      {children}
    </div>
  );
}
