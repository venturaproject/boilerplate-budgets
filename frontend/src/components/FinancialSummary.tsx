import { useMemo, useState } from "react";
import { useMutation, useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertTriangle, CircleCheck, Pencil, Plus, Trash2, X } from "lucide-react";
import type { BudgetPlanLine, Debt, DebtPlan, FinancialAlertSettings, SavingsGoal } from "../types";
import { useI18n } from "../i18n";
import { formatMinorUnits, parseMinorUnits } from "../lib/money";
import { financeApi } from "../services/finance-api";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "./ui/card";
import { Button } from "./ui/button";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "./ui/table";
import { Input } from "./ui/input";
import { Label } from "./ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "./ui/select";
import { FinanceDatePicker } from "./FinanceDatePicker";
import { ExpenseDonutChart, MonthlyBarChart } from "./FinanceCharts";
import "../financial-summary.css";

export interface FinancialSummaryProps {
  accountId: string;
  month: Date;
  currency: string;
  incomeMinor: number;
  expenseMinor: number;
  categories: BudgetPlanLine[];
  onSelectCategory: (categoryId: string) => void;
}

const FALLBACK_COLORS = ["#6366f1", "#10b981", "#f59e0b", "#ef4444", "#06b6d4", "#8b5cf6"];

function estimateSavingsGoalDate(targetMinor: number, progressMinor: number, monthlyMinor: number): Date | null {
  if (monthlyMinor <= 0 || progressMinor >= targetMinor) return null;
  const remaining = BigInt(targetMinor) - BigInt(progressMinor);
  const contribution = BigInt(monthlyMinor);
  const months = (remaining + contribution - 1n) / contribution;
  if (months > 1200n) return null;
  const now = new Date();
  return new Date(now.getFullYear(), now.getMonth() + Number(months), 1);
}

export function FinancialSummary({
  accountId,
  month,
  currency,
  incomeMinor,
  expenseMinor,
  categories,
  onSelectCategory,
}: FinancialSummaryProps) {
  const { language, t } = useI18n();
  const queryClient = useQueryClient();
  const locale = language === "es" ? "es-ES" : "en-GB";
  const currentMonth = `${month.getFullYear()}-${String(month.getMonth() + 1).padStart(2, "0")}-01`;
  const previousMonths = useMemo(() => Array.from({ length: 5 }, (_, index) => {
    const date = new Date(month.getFullYear(), month.getMonth() - (5 - index), 1);
    return {
      key: `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-01`,
      date,
    };
  }), [currentMonth]);

  const historyQueries = useQueries({
    queries: previousMonths.map(({ key }) => ({
      queryKey: ["finance-month", key],
      queryFn: ({ signal }) => financeApi.month(key, signal),
      enabled: Boolean(accountId),
      staleTime: 60_000,
    })),
  });
  const plannedMonths = useMemo(() => Array.from({ length: 6 }, (_, index) => {
    const date = new Date(month.getFullYear(), month.getMonth() + index, 1);
    return {
      key: `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-01`,
      date,
    };
  }), [currentMonth]);
  const plannedQueries = useQueries({
    queries: plannedMonths.map(({ key }) => ({
      queryKey: ["finance-month", key],
      queryFn: ({ signal }) => financeApi.month(key, signal),
      enabled: Boolean(accountId),
      staleTime: 60_000,
    })),
  });
  const savingsGoalsQuery = useQuery({
    queryKey: ["savings-goals"],
    queryFn: financeApi.savingsGoals,
  });
  const debtsQuery = useQuery({ queryKey: ["financial-debts"], queryFn: financeApi.debts });
  const [debtForm, setDebtForm] = useState<{ id?: string; name: string; balance: string; rate: string; minimum: string; due_date: string } | null>(null);
  const [monthlyExtra, setMonthlyExtra] = useState("0");
  const monthlyExtraMinor = parseMinorUnits(monthlyExtra);
  const debtPlanQuery = useQuery({
    queryKey: ["debt-plan", monthlyExtra],
    queryFn: ({ signal }) => financeApi.debtPlan(monthlyExtraMinor ?? 0, signal),
    enabled: monthlyExtraMinor !== null && monthlyExtraMinor >= 0,
  });
  const saveDebt = useMutation({
    mutationFn: async () => {
      if (!debtForm) throw new Error("Debt form is closed");
      const balance_minor = parseMinorUnits(debtForm.balance);
      const minimum_payment_minor = parseMinorUnits(debtForm.minimum);
      const rate = Number(debtForm.rate);
      if (balance_minor === null || balance_minor < 0 || minimum_payment_minor === null || minimum_payment_minor < 0 || !Number.isFinite(rate) || rate < 0 || rate > 100) throw new Error("invalid_debt_input");
      const input = {
        name: debtForm.name.trim(),
        balance_minor,
        monthly_rate_basis_points: Math.round(rate * 100),
        minimum_payment_minor,
        due_date: debtForm.due_date || null,
      };
      return financeApi.saveDebt(input, debtForm.id);
    },
    onSuccess: async () => {
      setDebtForm(null);
      await queryClient.invalidateQueries({ queryKey: ["financial-debts"] });
      await queryClient.invalidateQueries({ queryKey: ["debt-plan"] });
    },
  });
  const deleteDebt = useMutation({
    mutationFn: financeApi.deleteDebt,
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: ["financial-debts"] });
      await queryClient.invalidateQueries({ queryKey: ["debt-plan"] });
    },
  });
  const financialAccountsQuery = useQuery({
    queryKey: ["finance-accounts"],
    queryFn: financeApi.accounts,
  });
  const alertSettingsQuery = useQuery({
    queryKey: ["financial-alert-settings"],
    queryFn: financeApi.financialAlertSettings,
  });
  const financialAlertsQuery = useQuery({
    queryKey: ["financial-alerts", currentMonth],
    queryFn: ({ signal }) => financeApi.financialAlerts(currentMonth, signal),
  });
  const [alertSettingsForm, setAlertSettingsForm] = useState<{
    budget_warning_percent: string;
    account_balance_thresholds: Record<string, string>;
  } | null>(null);
  const [goalForm, setGoalForm] = useState<{ id?: string; name: string; category_id: string; target: string; monthly_contribution: string; target_date: string } | null>(null);
  const saveGoal = useMutation({
    mutationFn: async () => {
      if (!goalForm) throw new Error("Savings goal form is closed");
      const targetMinor = parseMinorUnits(goalForm.target);
      const monthlyContributionMinor = parseMinorUnits(goalForm.monthly_contribution);
      if (targetMinor === null || targetMinor <= 0 || monthlyContributionMinor === null || monthlyContributionMinor < 0) throw new Error("invalid_money_amount");
      const input = {
        name: goalForm.name.trim(),
        category_id: goalForm.category_id,
        target_minor: targetMinor,
        monthly_contribution_minor: monthlyContributionMinor,
        target_date: goalForm.target_date || null,
      };
      return goalForm.id
        ? financeApi.updateSavingsGoal(goalForm.id, input)
        : financeApi.createSavingsGoal(input);
    },
    onSuccess: async () => {
      setGoalForm(null);
      await queryClient.invalidateQueries({ queryKey: ["savings-goals"] });
    },
  });
  const deleteGoal = useMutation({
    mutationFn: financeApi.deleteSavingsGoal,
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["savings-goals"] }),
  });
  const saveAlertSettings = useMutation({
    mutationFn: async () => {
      if (!alertSettingsForm) throw new Error("Alert settings form is closed");
      const percent = Number(alertSettingsForm.budget_warning_percent);
      if (!Number.isInteger(percent) || percent < 1 || percent > 100) throw new Error("invalid_alert_settings");
      const account_balance_thresholds: FinancialAlertSettings["account_balance_thresholds"] = [];
      for (const [account_id, value] of Object.entries(alertSettingsForm.account_balance_thresholds)) {
        if (!value.trim()) continue;
        const threshold_minor = parseMinorUnits(value);
        if (threshold_minor === null) throw new Error("invalid_alert_settings");
        account_balance_thresholds.push({ account_id, threshold_minor });
      }
      return financeApi.saveFinancialAlertSettings({ budget_warning_percent: percent, account_balance_thresholds });
    },
    onSuccess: async () => {
      setAlertSettingsForm(null);
      await queryClient.invalidateQueries({ queryKey: ["financial-alert-settings"] });
      await queryClient.invalidateQueries({ queryKey: ["financial-alerts"] });
    },
  });

  const money = useMemo(() => new Intl.NumberFormat(locale, {
    style: "currency",
    currency,
    maximumFractionDigits: 0,
  }), [currency, locale]);
  const formatMoney = (minor: number) => money.format(minor / 100);
  const historyQuery = {
    isError: historyQueries.some((query) => query.isError),
    isPending: historyQueries.some((query) => query.isPending),
  };
  const history = [
    ...previousMonths.flatMap(({ date }, index) => {
      const overview = historyQueries[index]?.data;
      return overview ? [{
      key: `${date.getFullYear()}-${date.getMonth()}`,
      label: new Intl.DateTimeFormat(locale, { month: "short" }).format(date),
      title: new Intl.DateTimeFormat(locale, { month: "long", year: "numeric" }).format(date),
      incomeMinor: overview.income_minor,
      expenseMinor: overview.expense_minor,
      }] : [];
    }),
    {
      key: currentMonth,
      label: new Intl.DateTimeFormat(locale, { month: "short" }).format(month),
      title: new Intl.DateTimeFormat(locale, { month: "long", year: "numeric" }).format(month),
      incomeMinor,
      expenseMinor,
    },
  ];
  const expenseCategories = categories
    .filter(({ category, spent_minor }) => category.kind === "expense" && spent_minor > 0)
    .map(({ category, spent_minor }) => ({
      id: category.id,
      name: category.name,
      valueMinor: spent_minor,
      color: category.color,
    }))
    .sort((a, b) => b.valueMinor - a.valueMinor);
  const savingsCategories = categories.filter(({ category }) => category.kind === "savings" && !category.archived);
  const savingsGoals = savingsGoalsQuery.data ?? [];
  const saveGoalError = saveGoal.error instanceof Error && saveGoal.error.message === "invalid_money_amount"
    ? t("invalidMoneyAmount")
    : t("savingsGoalSaveError");
  const availableGoalCategories = savingsCategories.filter(({ category }) =>
    !savingsGoals.some((goal) => goal.category_id === category.id && goal.id !== goalForm?.id),
  );
  const balance = incomeMinor - expenseMinor;
  const budgetAlerts = financialAlertsQuery.data?.budget_alerts ?? [];
  const lowBalanceAlerts = financialAlertsQuery.data?.low_balance_alerts ?? [];
  const alertSettingsError = saveAlertSettings.error instanceof Error
    && saveAlertSettings.error.message === "invalid_alert_settings"
    ? t("invalidAlertSettings")
    : t("alertSettingsError");
  const netWorthByCurrency = useMemo(() => {
    const totals = new Map<string, { assets: number; liabilities: number }>();
    for (const account of financialAccountsQuery.data ?? []) {
      const current = totals.get(account.currency) ?? { assets: 0, liabilities: 0 };
      current.assets += account.current_balance_minor;
      totals.set(account.currency, current);
    }
    for (const debt of debtsQuery.data ?? []) {
      const current = totals.get(debt.currency) ?? { assets: 0, liabilities: 0 };
      current.liabilities += debt.balance_minor;
      totals.set(debt.currency, current);
    }
    return [...totals.entries()]
      .map(([currencyCode, value]) => ({ currencyCode, ...value, net: value.assets - value.liabilities }))
      .sort((a, b) => a.currencyCode.localeCompare(b.currencyCode));
  }, [debtsQuery.data, financialAccountsQuery.data]);
  const formatNetWorthMoney = (minor: number, currencyCode: string) =>
    new Intl.NumberFormat(locale, { style: "currency", currency: currencyCode }).format(minor / 100);

  return (
    <section className="bo-financial-summary grid gap-5 xl:grid-cols-[minmax(0,1.6fr)_minmax(18rem,1fr)]" aria-label={t("financialSummary")}>
      <Card className="min-w-0 xl:col-span-2">
        <CardHeader className="flex-row flex-wrap items-center gap-x-3 gap-y-1 space-y-0 px-4 py-3 sm:px-5">
          <CardTitle className="text-sm">{t("netWorth")}</CardTitle>
          <CardDescription className="text-xs">{t("netWorthDescription")}</CardDescription>
        </CardHeader>
        <CardContent className="grid gap-2 px-4 pb-3 sm:px-5">
          {financialAccountsQuery.isError || debtsQuery.isError
            ? <p role="alert" className="text-sm text-rose-700">{t("netWorthLoadError")}</p>
              : financialAccountsQuery.isPending || debtsQuery.isPending
              ? <p role="status" className="py-1 text-sm text-zinc-500">{t("loading")}</p>
              : netWorthByCurrency.length === 0
                ? <p className="py-1 text-sm text-zinc-500">{t("noNetWorthData")}</p>
                : <div className="grid gap-2">
                  {netWorthByCurrency.map(({ currencyCode, assets, liabilities, net }) => (
                    <article key={currencyCode} className="grid grid-cols-[0.65fr_repeat(3,minmax(0,1fr))] items-center gap-2 rounded-md border border-zinc-200 px-3 py-2">
                      <div className="min-w-0">
                        <p className="text-[11px] font-semibold uppercase tracking-wide text-zinc-500">{currencyCode}</p>
                      </div>
                      <div className="min-w-0">
                        <p className="truncate text-[11px] text-zinc-500">{t("netWorth")}</p>
                        <p className={`truncate text-sm font-semibold tabular-nums ${net < 0 ? "text-rose-700" : "text-zinc-900"}`}>{formatNetWorthMoney(net, currencyCode)}</p>
                      </div>
                      <div className="min-w-0">
                        <p className="truncate text-[11px] text-zinc-500">{t("assets")}</p>
                        <p className="truncate text-sm font-medium tabular-nums text-zinc-800">{formatNetWorthMoney(assets, currencyCode)}</p>
                      </div>
                      <div className="min-w-0">
                        <p className="truncate text-[11px] text-zinc-500">{t("liabilities")}</p>
                        <p className="truncate text-sm font-medium tabular-nums text-zinc-800">{formatNetWorthMoney(liabilities, currencyCode)}</p>
                      </div>
                    </article>
                  ))}
                </div>}
        </CardContent>
      </Card>
      <Card className="min-w-0 xl:col-span-2">
        <CardHeader className="flex-row items-start justify-between gap-3 pb-3">
          <div className="grid gap-1.5">
            <CardTitle className="text-base">{t("budgetAlerts")}</CardTitle>
            <CardDescription>{t("budgetAlertsDescription")}</CardDescription>
          </div>
          <Button type="button" variant="outline" size="sm" disabled={alertSettingsQuery.isPending || alertSettingsQuery.isError || financialAccountsQuery.isPending || financialAccountsQuery.isError} onClick={() => {
              const current = alertSettingsQuery.data ?? { budget_warning_percent: 80, account_balance_thresholds: [] };
            setAlertSettingsForm({
              budget_warning_percent: String(current.budget_warning_percent),
              account_balance_thresholds: Object.fromEntries(current.account_balance_thresholds.map((item) => [item.account_id, formatMinorUnits(item.threshold_minor)])),
            });
            saveAlertSettings.reset();
          }}><Pencil />{t("configureFinancialAlerts")}</Button>
        </CardHeader>
        <CardContent className="grid gap-4">
          {alertSettingsForm && (
            <form className="grid gap-4 rounded-lg border border-zinc-200 p-4" onSubmit={(event) => {
              event.preventDefault();
              saveAlertSettings.mutate();
            }}>
              <div className="grid gap-2 sm:max-w-xs">
                <Label htmlFor="budget-warning-percent">{t("budgetWarningThreshold")}</Label>
                <Input id="budget-warning-percent" type="number" min={1} max={100} step={1} required value={alertSettingsForm.budget_warning_percent} onChange={(event) => setAlertSettingsForm({ ...alertSettingsForm, budget_warning_percent: event.target.value })} />
              </div>
              <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
                {(financialAccountsQuery.data ?? []).map((account) => (
                  <div className="grid gap-2" key={account.id}>
                    <Label htmlFor={`balance-threshold-${account.id}`}>{t("lowBalanceThreshold")} · {account.name} ({account.currency})</Label>
                    <Input id={`balance-threshold-${account.id}`} inputMode="decimal" placeholder={t("disableBalanceAlert")} value={alertSettingsForm.account_balance_thresholds[account.id] ?? ""} onChange={(event) => setAlertSettingsForm({
                      ...alertSettingsForm,
                      account_balance_thresholds: { ...alertSettingsForm.account_balance_thresholds, [account.id]: event.target.value },
                    })} />
                  </div>
                ))}
              </div>
              {saveAlertSettings.isError && <p role="alert" className="text-sm text-rose-700">{alertSettingsError}</p>}
              <div className="flex justify-end gap-2">
                <Button type="button" variant="ghost" onClick={() => setAlertSettingsForm(null)}>{t("cancel")}</Button>
                <Button type="submit" disabled={saveAlertSettings.isPending}>{t("saveAlertSettings")}</Button>
              </div>
            </form>
          )}
          {alertSettingsQuery.isError && <p role="alert" className="text-sm text-rose-700">{t("alertSettingsError")}</p>}
          {financialAlertsQuery.isError && <p role="alert" className="text-sm text-rose-700">{t("alertSettingsError")}</p>}
          {financialAlertsQuery.isPending ? (
            <p role="status" className="text-sm text-zinc-500">{t("loadingReport")}</p>
          ) : financialAlertsQuery.isError ? null : budgetAlerts.length || lowBalanceAlerts.length ? (
            <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
              {budgetAlerts.slice(0, 6).map((item) => {
                const exceeded = item.percent_used > 100;
                const percent = item.percent_used;
                return (
                  <div key={item.category_id} className={`rounded-lg border p-3 ${exceeded ? "border-rose-200 bg-rose-50/60" : "border-amber-200 bg-amber-50/60"}`}>
                    <div className="flex items-start justify-between gap-3">
                      <div className="flex min-w-0 items-center gap-2">
                        <i className="size-2.5 shrink-0 rounded-full" style={{ backgroundColor: item.color }} />
                         <span className="truncate text-sm font-medium text-zinc-800">{item.category_name}</span>
                      </div>
                      <span className={`flex shrink-0 items-center gap-1 text-xs font-semibold ${exceeded ? "text-rose-700" : "text-amber-700"}`}>
                        <AlertTriangle className="size-3.5" />
                        {exceeded ? t("overBudget") : t("nearBudget")}
                      </span>
                    </div>
                    <div className="mt-3 flex items-center justify-between gap-2 text-xs text-zinc-600">
                      <span>{formatMoney(item.spent_minor)} / {formatMoney(item.planned_minor)}</span>
                      <span className="font-semibold tabular-nums">{percent}%</span>
                    </div>
                    <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-white/80">
                      <div className={`h-full rounded-full ${exceeded ? "bg-rose-500" : "bg-amber-500"}`} style={{ width: `${Math.min(100, percent)}%` }} />
                    </div>
                  </div>
                );
              })}
              {lowBalanceAlerts.map((account) => {
                const money = (amount: number) => new Intl.NumberFormat(locale, { style: "currency", currency: account.currency }).format(amount / 100);
                return (
                  <div key={account.account_id} className="grid gap-2 rounded-lg border border-rose-200 bg-rose-50/60 p-3">
                    <span className="flex items-center gap-1 text-xs font-semibold text-rose-700"><AlertTriangle className="size-3.5" />{t("lowBalanceWarning")}</span>
                    <span className="text-sm font-medium text-zinc-800">{account.account_name}</span>
                    <span className="text-xs text-zinc-600">{t("accountBalance")}: {money(account.balance_minor)} · {t("lowBalanceThreshold")}: {money(account.threshold_minor)}</span>
                  </div>
                );
              })}
            </div>
          ) : (
            <div className="flex items-center gap-2 rounded-lg bg-emerald-50 px-3 py-3 text-sm text-emerald-800">
              <CircleCheck className="size-4 shrink-0" />
              {t("budgetsOnTrack")}
            </div>
          )}
          {budgetAlerts.length > 6 && <p className="mt-3 text-xs text-zinc-500">{t("moreBudgetAlerts")}</p>}
        </CardContent>
      </Card>
      {(savingsCategories.length > 0 || savingsGoals.length > 0) && <Card className="min-w-0 xl:col-span-2">
        <CardHeader className="flex-row items-start justify-between gap-4 pb-3">
          <div className="grid gap-1.5">
            <CardTitle className="text-base">{t("savingsGoals")}</CardTitle>
            <CardDescription>{t("savingsGoalsDescription")}</CardDescription>
          </div>
          {!goalForm && availableGoalCategories.length > 0 && <Button type="button" variant="outline" size="sm" onClick={() => {
            const category = availableGoalCategories[0].category;
            setGoalForm({ name: category.name, category_id: category.id, target: "", monthly_contribution: "0", target_date: "" });
            saveGoal.reset();
          }}><Plus />{t("createSavingsGoal")}</Button>}
        </CardHeader>
        <CardContent className="grid gap-4">
          {(saveGoal.isError || deleteGoal.isError) && !goalForm && <p className="text-sm text-rose-700" role="alert">{saveGoalError}</p>}
          {goalForm && <form className="grid gap-3 rounded-lg border border-zinc-200 p-4 sm:grid-cols-2" onSubmit={(event) => {
            event.preventDefault();
            saveGoal.mutate();
          }}>
            <div className="grid gap-2">
              <Label htmlFor="savings-goal-name">{t("savingsGoalName")}</Label>
              <Input id="savings-goal-name" required maxLength={100} value={goalForm.name} onChange={(event) => setGoalForm({ ...goalForm, name: event.target.value })} />
            </div>
            <div className="grid gap-2">
              <Label htmlFor="savings-goal-category">{t("savingsGoalCategory")}</Label>
              <Select value={goalForm.category_id} onValueChange={(category_id) => setGoalForm({ ...goalForm, category_id })}>
                <SelectTrigger id="savings-goal-category" aria-label={t("savingsGoalCategory")}><SelectValue /></SelectTrigger>
                <SelectContent>{availableGoalCategories.map(({ category }) => <SelectItem key={category.id} value={category.id}>{category.name}</SelectItem>)}</SelectContent>
              </Select>
            </div>
            <div className="grid gap-2">
              <Label htmlFor="savings-goal-target">{t("savingsGoalTarget")}</Label>
            <Input id="savings-goal-target" type="number" required min="0.01" step="0.01" inputMode="decimal" value={goalForm.target} onChange={(event) => setGoalForm({ ...goalForm, target: event.target.value })} />
              <p className="text-xs text-zinc-500">{t("savingsGoalCurrency").replace("{currency}", currency)}</p>
            </div>
            <div className="grid gap-2">
              <Label htmlFor="savings-goal-monthly-contribution">{t("monthlySavingsContribution")}</Label>
              <Input id="savings-goal-monthly-contribution" type="number" required min="0" step="0.01" inputMode="decimal" value={goalForm.monthly_contribution} onChange={(event) => setGoalForm({ ...goalForm, monthly_contribution: event.target.value })} />
              <p className="text-xs text-zinc-500">{t("monthlyContributionEstimateOnly")}</p>
            </div>
            <div className="grid gap-2">
              <Label htmlFor="savings-goal-date">{t("savingsGoalDeadline")}</Label>
              <Input id="savings-goal-date" type="date" value={goalForm.target_date} onChange={(event) => setGoalForm({ ...goalForm, target_date: event.target.value })} />
            </div>
            {(saveGoal.isError || deleteGoal.isError) && <p className="text-sm text-rose-700 sm:col-span-2" role="alert">{saveGoalError}</p>}
            <div className="flex justify-end gap-2 sm:col-span-2">
              <Button type="button" variant="outline" onClick={() => { setGoalForm(null); saveGoal.reset(); }}><X />{t("cancel")}</Button>
              <Button type="submit" disabled={saveGoal.isPending}><CircleCheck />{saveGoal.isPending ? t("saving") : t("save")}</Button>
            </div>
          </form>}
          {savingsGoalsQuery.isError
            ? <p className="text-sm text-rose-700" role="alert">{t("savingsGoalLoadError")}</p>
            : savingsGoalsQuery.isPending
              ? <p className="text-sm text-zinc-500">{t("loadingSavingsGoals")}</p>
              : savingsGoals.length === 0
                ? <p className="rounded-lg bg-zinc-50 px-3 py-4 text-sm text-zinc-500">{t("noSavingsGoals")}</p>
                : <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
                  {savingsGoals.map((goal: SavingsGoal) => {
                    const progress = Math.min(100, goal.progress_minor / goal.target_minor * 100);
                    const goalMoney = new Intl.NumberFormat(locale, { style: "currency", currency: goal.currency, maximumFractionDigits: 0 });
                    const estimatedDate = estimateSavingsGoalDate(goal.target_minor, goal.progress_minor, goal.monthly_contribution_minor);
                    return <article key={goal.id} className="min-w-0 rounded-lg border border-zinc-200 p-4">
                      <div className="flex items-start justify-between gap-3">
                        <div className="min-w-0">
                          <h3 className="truncate text-sm font-semibold">{goal.name}</h3>
                          <p className="mt-1 flex items-center gap-2 text-xs text-zinc-500"><i className="size-2.5 rounded-full" style={{ backgroundColor: goal.category_color }} />{goal.category_name}</p>
                        </div>
                        <div className="flex shrink-0 gap-1">
                          <Button type="button" variant="ghost" size="icon" aria-label={`${t("edit")} ${goal.name}`} onClick={() => {
                            setGoalForm({ id: goal.id, name: goal.name, category_id: goal.category_id, target: formatMinorUnits(goal.target_minor), monthly_contribution: formatMinorUnits(goal.monthly_contribution_minor), target_date: goal.target_date ?? "" });
                            saveGoal.reset();
                          }}><Pencil /></Button>
                          <Button type="button" variant="ghost" size="icon" aria-label={`${t("delete")} ${goal.name}`} disabled={deleteGoal.isPending} onClick={() => {
                            if (window.confirm(t("confirmDeleteSavingsGoal").replace("{name}", goal.name))) deleteGoal.mutate(goal.id);
                          }}><Trash2 /></Button>
                        </div>
                      </div>
                      <div className="mt-4 flex items-baseline justify-between gap-2 text-xs">
                        <span className="font-medium tabular-nums">{goalMoney.format(goal.progress_minor / 100)}</span>
                        <span className="text-zinc-500">{goalMoney.format(goal.target_minor / 100)} · {Math.round(progress)}%</span>
                      </div>
                      <div className="mt-2 h-2 overflow-hidden rounded-full bg-zinc-100" role="progressbar" aria-label={goal.name} aria-valuenow={Math.round(progress)} aria-valuemin={0} aria-valuemax={100}>
                        <div className="h-full rounded-full transition-[width] duration-300" style={{ width: `${progress}%`, backgroundColor: goal.category_color }} />
                      </div>
                      <p className="mt-2 text-xs text-zinc-500">
                        {t("monthlySavingsContribution")}: {goalMoney.format(goal.monthly_contribution_minor / 100)}
                        {goal.monthly_contribution_minor > 0 && goal.progress_minor < goal.target_minor && <>
                          <span className="px-1 text-zinc-300">·</span>{t("estimatedCompletion")}: {estimatedDate
                            ? new Intl.DateTimeFormat(locale, { month: "short", year: "numeric" }).format(estimatedDate)
                            : t("estimatedBeyondHorizon")}
                        </>}
                        {goal.target_date && <><span className="px-1 text-zinc-300">·</span>{t("savingsGoalDeadline")}: {new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(new Date(`${goal.target_date}T00:00:00`))}</>}
                      </p>
                    </article>;
                  })}
                </div>}
        </CardContent>
      </Card>}
      <Card className="min-w-0 overflow-hidden xl:col-span-2">
        <CardHeader className="border-b border-zinc-100 bg-zinc-50/50 px-5 py-4 sm:px-6">
          <CardTitle className="text-base">{t("multiMonthPlan")}</CardTitle>
          <CardDescription>{t("multiMonthPlanDescription")}</CardDescription>
        </CardHeader>
        <CardContent className="p-0">
          {plannedQueries.some((query) => query.isError)
            ? <p className="m-5 rounded-md border border-rose-200 bg-rose-50 px-3 py-2 text-sm text-rose-700" role="alert">{t("multiMonthPlanLoadError")}</p>
            : <div className="p-2 sm:p-3">
              <Table className="min-w-[600px]">
                <TableHeader>
                  <TableRow className="border-zinc-100 hover:bg-transparent">
                    <TableHead className="h-10 pl-4">{t("month")}</TableHead>
                    <TableHead className="h-10 text-right">{t("incomeType")}</TableHead>
                    <TableHead className="h-10 text-right">{t("savingsType")}</TableHead>
                    <TableHead className="h-10 pr-4 text-right">{t("expenseType")}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>{plannedMonths.map(({ date }, index) => {
                  const overview = plannedQueries[index]?.data;
                  const totals = (overview?.categories ?? []).reduce((result, line) => {
                    result[line.category.kind] += line.planned_minor;
                    return result;
                  }, { income: 0, expense: 0, savings: 0 });
                  const isSelectedMonth = date.getFullYear() === month.getFullYear() && date.getMonth() === month.getMonth();
                  return <TableRow key={date.toISOString()} className={isSelectedMonth ? "bg-zinc-50/70 hover:bg-zinc-50" : ""}>
                    <TableCell className="pl-4 font-medium text-zinc-800">{new Intl.DateTimeFormat(locale, { month: "long", year: "numeric" }).format(date)}{isSelectedMonth && <span className="ml-2 rounded-full bg-white px-2 py-0.5 text-[10px] font-medium text-zinc-500 ring-1 ring-zinc-200">{t("currentMonth")}</span>}</TableCell>
                    <TableCell className="text-right font-medium tabular-nums text-zinc-700">{overview ? formatMoney(totals.income) : <span className="text-zinc-300">—</span>}</TableCell>
                    <TableCell className="text-right font-medium tabular-nums text-zinc-700">{overview ? formatMoney(totals.savings) : <span className="text-zinc-300">—</span>}</TableCell>
                    <TableCell className="pr-4 text-right font-medium tabular-nums text-zinc-700">{overview ? formatMoney(totals.expense) : <span className="text-zinc-300">—</span>}</TableCell>
                  </TableRow>;
                })}</TableBody>
              </Table>
              {plannedQueries.some((query) => query.isPending) && <p className="px-3 pb-2 pt-1 text-xs text-zinc-400">{t("loading")}</p>}
            </div>}
        </CardContent>
      </Card>
      <Card className="min-w-0 xl:col-span-2">
        <CardHeader className="flex-row items-start justify-between gap-3 border-b border-zinc-100 bg-zinc-50/50 px-5 py-4 sm:px-6">
          <div><CardTitle className="text-base">{t("debtPlanning")}</CardTitle><CardDescription>{t("debtPlanningDescription")}</CardDescription></div>
          {!debtForm && <Button type="button" size="sm" variant="outline" onClick={() => setDebtForm({ name: "", balance: "", rate: "0", minimum: "", due_date: "" })}><Plus />{t("addDebt")}</Button>}
        </CardHeader>
        <CardContent className="grid gap-5 p-5 sm:p-6">
          {debtForm && <form className="grid gap-4 rounded-xl border border-zinc-200 bg-white p-4 shadow-sm sm:grid-cols-2 lg:grid-cols-3" onSubmit={(event) => { event.preventDefault(); saveDebt.mutate(); }}>
            <div className="grid gap-2"><Label htmlFor="debt-name">{t("debtName")}</Label><Input id="debt-name" required maxLength={100} value={debtForm.name} onChange={(event) => setDebtForm({ ...debtForm, name: event.target.value })} /></div>
            <div className="grid gap-2"><Label htmlFor="debt-balance">{t("debtBalance")}</Label><Input id="debt-balance" type="number" required min="0" step="0.01" value={debtForm.balance} onChange={(event) => setDebtForm({ ...debtForm, balance: event.target.value })} /></div>
            <div className="grid gap-2"><Label htmlFor="debt-rate">{t("monthlyInterestPercent")}</Label><Input id="debt-rate" type="number" required min="0" max="100" step="0.01" value={debtForm.rate} onChange={(event) => setDebtForm({ ...debtForm, rate: event.target.value })} /></div>
            <div className="grid gap-2"><Label htmlFor="debt-minimum">{t("debtMinimumPayment")}</Label><Input id="debt-minimum" type="number" required min="0" step="0.01" value={debtForm.minimum} onChange={(event) => setDebtForm({ ...debtForm, minimum: event.target.value })} /></div>
            <div className="grid gap-2"><Label htmlFor="debt-due-date">{t("debtDueDate")}</Label><FinanceDatePicker id="debt-due-date" label={t("debtDueDate")} value={debtForm.due_date} onChange={(due_date) => setDebtForm({ ...debtForm, due_date })} /></div>
            {(saveDebt.isError || saveDebt.error) && <p className="text-sm text-rose-700 sm:col-span-2 lg:col-span-3" role="alert">{t(saveDebt.error instanceof Error && saveDebt.error.message === "invalid_debt_input" ? "invalidDebtInput" : "debtSaveError")}</p>}
            <div className="flex justify-end gap-2 sm:col-span-2 lg:col-span-3"><Button type="button" variant="outline" onClick={() => { setDebtForm(null); saveDebt.reset(); }}><X />{t("cancel")}</Button><Button type="submit" disabled={saveDebt.isPending}><CircleCheck />{t("save")}</Button></div>
          </form>}
          {debtsQuery.isError && <p className="text-sm text-rose-700" role="alert">{t("debtLoadError")}</p>}
          {debtsQuery.data && debtsQuery.data.length > 0 && <div className="overflow-hidden rounded-xl border border-zinc-200">
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-100 bg-zinc-50/70 px-4 py-3">
              <div><p className="text-sm font-semibold text-zinc-900">{t("debtAccounts")}</p><p className="text-xs text-zinc-500">{t("debtCount").replace("{count}", String(debtsQuery.data.length))}</p></div>
              <div className="text-right"><p className="text-[11px] font-medium uppercase tracking-wide text-zinc-500">{t("totalDebt")}</p><p className="text-base font-semibold tabular-nums text-zinc-900">{formatMoney(debtsQuery.data.reduce((total, debt) => total + debt.balance_minor, 0))}</p></div>
            </div>
            <div className="divide-y divide-zinc-100">
              {debtsQuery.data.map((debt: Debt) => <article key={debt.id} className="flex flex-wrap items-center justify-between gap-3 px-4 py-3 transition-colors hover:bg-zinc-50/70">
                <div className="min-w-0"><p className="truncate text-sm font-medium text-zinc-900">{debt.name}</p><p className="mt-1 text-xs text-zinc-500">{t("monthlyInterestPercent")}: {(debt.monthly_rate_basis_points / 100).toFixed(2)}% <span className="px-1 text-zinc-300">·</span> {t("debtMinimumPayment")}: {formatMoney(debt.minimum_payment_minor)}{debt.due_date && <><span className="px-1 text-zinc-300">·</span>{new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(new Date(`${debt.due_date}T12:00:00`))}</>}</p></div>
                <div className="flex items-center gap-3"><p className="text-sm font-semibold tabular-nums text-zinc-900">{formatMoney(debt.balance_minor)}</p><div className="flex gap-1"><Button type="button" variant="ghost" size="icon" aria-label={`${t("edit")} ${debt.name}`} onClick={() => setDebtForm({ id: debt.id, name: debt.name, balance: formatMinorUnits(debt.balance_minor), rate: String(debt.monthly_rate_basis_points / 100), minimum: formatMinorUnits(debt.minimum_payment_minor), due_date: debt.due_date ?? "" })}><Pencil /></Button><Button type="button" variant="ghost" size="icon" aria-label={`${t("delete")} ${debt.name}`} disabled={deleteDebt.isPending} onClick={() => { if (window.confirm(t("confirmDeleteDebt").replace("{name}", debt.name))) deleteDebt.mutate(debt.id); }}><Trash2 /></Button></div></div>
              </article>)}
            </div>
          </div>}
          {debtsQuery.isSuccess && debtsQuery.data.length === 0 && <p className="rounded-lg bg-zinc-50 px-3 py-4 text-sm text-zinc-500">{t("noDebts")}</p>}
          {debtsQuery.data && debtsQuery.data.length > 0 && <div className="grid gap-4 rounded-xl border border-zinc-200 bg-zinc-50/60 p-4">
            <div className="grid gap-2 sm:max-w-xs"><Label htmlFor="debt-extra">{t("monthlyExtraPayment")}</Label><Input id="debt-extra" type="number" min="0" step="0.01" value={monthlyExtra} onChange={(event) => setMonthlyExtra(event.target.value)} />{(monthlyExtraMinor === null || monthlyExtraMinor < 0) && <p className="text-sm text-rose-700" role="alert">{t("invalidMonthlyExtra")}</p>}</div>
            <p className="text-xs leading-relaxed text-zinc-500">{t("debtPlanAssumptions")}</p>
            <div className="grid gap-3 md:grid-cols-3">
              {debtPlanQuery.data?.scenarios.map((scenario: DebtPlan["scenarios"][number]) => <article key={scenario.strategy} className="grid content-start gap-3 rounded-lg border border-zinc-200 bg-white p-4 shadow-sm">
                <p className="text-xs font-semibold uppercase tracking-wide text-zinc-500">{t(scenario.strategy === "minimum_only" ? "strategyMinimum" : scenario.strategy === "highest_rate_first" ? "strategyHighestRate" : "strategyLowestBalance")}</p>
                <p className="text-lg font-semibold leading-tight text-zinc-900">{scenario.debt_free_months === null ? t("notPaidOffInHorizon") : t("monthsToDebtFree").replace("{months}", String(scenario.debt_free_months))}</p>
                <div className="border-t border-zinc-100 pt-2"><p className="text-[11px] text-zinc-500">{t("projectedInterest")}</p><p className="text-sm font-semibold tabular-nums text-zinc-800">{formatMoney(scenario.total_interest_minor)}</p></div>
              </article>)}
            </div>
            {debtPlanQuery.isError && <p className="text-sm text-rose-700" role="alert">{t("debtPlanError")}</p>}
          </div>}
          <p className="text-xs text-zinc-500">{t("debtPlanDisclaimer")}</p>
        </CardContent>
      </Card>
      <Card className="min-w-0">
        <CardHeader className="pb-2">
          <CardTitle className="text-base">{t("monthlyTrend")}</CardTitle>
          <CardDescription>{t("incomeVsExpenses")}</CardDescription>
        </CardHeader>
        <CardContent>
          <div className="mb-4 grid grid-cols-3 gap-3">
            <div className="min-w-0">
              <p className="text-xs text-zinc-500">{t("incomeType")}</p>
              <p className="truncate text-sm font-semibold text-emerald-700">{formatMoney(incomeMinor)}</p>
            </div>
            <div className="min-w-0">
              <p className="text-xs text-zinc-500">{t("expenseType")}</p>
              <p className="truncate text-sm font-semibold text-rose-700">{formatMoney(expenseMinor)}</p>
            </div>
            <div className="min-w-0">
              <p className="text-xs text-zinc-500">{t("monthlyBalance")}</p>
              <p className={`truncate text-sm font-semibold ${balance >= 0 ? "text-zinc-900" : "text-rose-700"}`}>{formatMoney(balance)}</p>
            </div>
          </div>
          <div className="min-h-56 w-full">
            {historyQuery.isError ? (
              <div className="grid h-56 place-items-center text-sm text-zinc-500">{t("chartUnavailable")}</div>
            ) : (
              <MonthlyBarChart
                data={history}
                formatValue={(minor) => money.format(minor / 100)}
                incomeLabel={t("incomeType")}
                expenseLabel={t("expenseType")}
                ariaLabel={t("monthlyTrend")}
              />
            )}
          </div>
          {historyQuery.isPending && <p className="mt-2 text-center text-xs text-zinc-400">{t("loadingMovements")}</p>}
        </CardContent>
      </Card>

      <Card className="min-w-0">
        <CardHeader className="pb-2">
          <CardTitle className="text-base">{t("expensesByCategory")}</CardTitle>
          <CardDescription>{t("categoryExpenseDescription")}</CardDescription>
        </CardHeader>
        <CardContent>
          {expenseCategories.length ? (
            <>
              <ExpenseDonutChart
                items={expenseCategories.map((item, index) => ({
                  id: item.id,
                  name: item.name,
                  valueMinor: item.valueMinor,
                  color: item.color || FALLBACK_COLORS[index % FALLBACK_COLORS.length],
                }))}
                totalLabel={t("expenseType")}
                totalValue={formatMoney(expenseMinor)}
                formatValue={formatMoney}
              >
              <div className="grid gap-2">
                {expenseCategories.slice(0, 5).map((item, index) => (
                  <button
                    key={item.name}
                    type="button"
                    className="flex min-w-0 items-center justify-between gap-3 rounded-md px-2 py-1.5 text-left text-sm transition-colors hover:bg-zinc-50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-zinc-400"
                    onClick={() => onSelectCategory(item.id)}
                    aria-label={`${t("viewTransactions")}: ${item.name}`}
                    title={t("viewTransactions")}
                  >
                    <span className="flex min-w-0 items-center gap-2">
                      <i className="size-2.5 shrink-0 rounded-full" style={{ backgroundColor: item.color || FALLBACK_COLORS[index % FALLBACK_COLORS.length] }} />
                      <span className="truncate text-zinc-600">{item.name}</span>
                    </span>
                    <span className="shrink-0 font-medium tabular-nums">{formatMoney(item.valueMinor)}</span>
                  </button>
                ))}
              </div>
              </ExpenseDonutChart>
            </>
          ) : (
            <div className="grid h-56 place-items-center text-center text-sm text-zinc-500">{t("noCategoryExpenses")}</div>
          )}
        </CardContent>
      </Card>
    </section>
  );
}
