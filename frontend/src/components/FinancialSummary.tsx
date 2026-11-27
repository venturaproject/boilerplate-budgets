import { useMemo, useState } from "react";
import { useMutation, useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertTriangle, CircleCheck, Pencil, Plus, Trash2, X } from "lucide-react";
import type { BudgetPlanLine, SavingsGoal } from "../types";
import { useI18n } from "../i18n";
import { formatMinorUnits, parseMinorUnits } from "../lib/money";
import { financeApi } from "../services/finance-api";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "./ui/card";
import { Button } from "./ui/button";
import { Input } from "./ui/input";
import { Label } from "./ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "./ui/select";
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
  const savingsGoalsQuery = useQuery({
    queryKey: ["savings-goals"],
    queryFn: financeApi.savingsGoals,
  });
  const [goalForm, setGoalForm] = useState<{ id?: string; name: string; category_id: string; target: string; target_date: string } | null>(null);
  const saveGoal = useMutation({
    mutationFn: async () => {
      if (!goalForm) throw new Error("Savings goal form is closed");
      const targetMinor = parseMinorUnits(goalForm.target);
      if (targetMinor === null || targetMinor <= 0) throw new Error("invalid_money_amount");
      const input = {
        name: goalForm.name.trim(),
        category_id: goalForm.category_id,
        target_minor: targetMinor,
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
  const budgetAlerts = categories
    .map(({ category, carryover_minor, planned_minor, spent_minor }) => {
      const effectivePlan = carryover_minor + planned_minor;
      const progress = effectivePlan > 0 ? spent_minor / effectivePlan : 0;
      return { name: category.name, color: category.color, planned_minor: effectivePlan, spent_minor, progress };
    })
    .filter((item) => item.planned_minor > 0 && item.progress >= 0.8)
    .sort((a, b) => b.progress - a.progress);

  return (
    <section className="bo-financial-summary grid gap-5 xl:grid-cols-[minmax(0,1.6fr)_minmax(18rem,1fr)]" aria-label={t("financialSummary")}>
      <Card className="min-w-0 xl:col-span-2">
        <CardHeader className="pb-3">
          <CardTitle className="text-base">{t("budgetAlerts")}</CardTitle>
          <CardDescription>{t("budgetAlertsDescription")}</CardDescription>
        </CardHeader>
        <CardContent>
          {budgetAlerts.length ? (
            <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
              {budgetAlerts.slice(0, 6).map((item) => {
                const exceeded = item.progress > 1;
                const percent = Math.round(item.progress * 100);
                return (
                  <div key={item.name} className={`rounded-lg border p-3 ${exceeded ? "border-rose-200 bg-rose-50/60" : "border-amber-200 bg-amber-50/60"}`}>
                    <div className="flex items-start justify-between gap-3">
                      <div className="flex min-w-0 items-center gap-2">
                        <i className="size-2.5 shrink-0 rounded-full" style={{ backgroundColor: item.color }} />
                        <span className="truncate text-sm font-medium text-zinc-800">{item.name}</span>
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
            setGoalForm({ name: category.name, category_id: category.id, target: "", target_date: "" });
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
                    return <article key={goal.id} className="min-w-0 rounded-lg border border-zinc-200 p-4">
                      <div className="flex items-start justify-between gap-3">
                        <div className="min-w-0">
                          <h3 className="truncate text-sm font-semibold">{goal.name}</h3>
                          <p className="mt-1 flex items-center gap-2 text-xs text-zinc-500"><i className="size-2.5 rounded-full" style={{ backgroundColor: goal.category_color }} />{goal.category_name}</p>
                        </div>
                        <div className="flex shrink-0 gap-1">
                          <Button type="button" variant="ghost" size="icon" aria-label={`${t("edit")} ${goal.name}`} onClick={() => {
                            setGoalForm({ id: goal.id, name: goal.name, category_id: goal.category_id, target: formatMinorUnits(goal.target_minor), target_date: goal.target_date ?? "" });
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
                      {goal.target_date && <p className="mt-2 text-xs text-zinc-500">{t("savingsGoalDeadline")}: {new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(new Date(`${goal.target_date}T00:00:00`))}</p>}
                    </article>;
                  })}
                </div>}
        </CardContent>
      </Card>}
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
