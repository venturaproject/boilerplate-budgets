import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { enGB } from "date-fns/locale/en-GB";
import { es } from "date-fns/locale/es";
import type { Debt } from "../types";
import { useI18n } from "../i18n";
import { financeApi } from "../services/finance-api";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "./ui/card";
import { Calendar } from "./ui/calendar";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "./ui/select";

const dayOptions = [30, 60, 90] as const;

export function CashFlowForecast() {
  const { language, t } = useI18n();
  const [days, setDays] = useState<(typeof dayOptions)[number]>(30);
  const query = useQuery({
    queryKey: ["finance-cash-flow", days],
    queryFn: ({ signal }) => financeApi.cashFlowForecast(days, signal),
  });
  const debtsQuery = useQuery({
    queryKey: ["financial-debts"],
    queryFn: financeApi.debts,
  });
  const [selectedDay, setSelectedDay] = useState(() => {
    const now = new Date();
    return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;
  });
  const forecast = query.data;
  const locale = language === "es" ? "es-ES" : "en-GB";
  const date = (value: string) => new Intl.DateTimeFormat(locale, { dateStyle: "medium" })
    .format(new Date(`${value}T12:00:00`));
  const money = (minor: number, currency: string) => new Intl.NumberFormat(locale, {
    style: "currency",
    currency,
  }).format(minor / 100);
  const accountById = new Map(forecast?.accounts.map((account) => [account.account_id, account]) ?? []);
  const scheduledItems = forecast ? [
    ...forecast.occurrences.map((item) => ({
      key: `${item.recurring_id}-${item.due_on}`,
      date: item.due_on,
      title: item.note || t(item.kind === "income" ? "incomeType" : item.kind === "expense" ? "expenseType" : "transferType"),
      detail: accountById.get(item.account_id)?.account_name ?? "",
      amount: item.amount_minor,
      currency: accountById.get(item.account_id)?.currency ?? "EUR",
      debt: false,
    })),
    ...(debtsQuery.data ?? [])
      .filter((debt: Debt) => debt.due_date && debt.due_date >= forecast.from && debt.due_date <= forecast.through)
      .map((debt: Debt) => ({
        key: `debt-${debt.id}-${debt.due_date}`,
        date: debt.due_date!,
        title: debt.name,
        detail: t("debtDueMinimum"),
        amount: debt.minimum_payment_minor,
        currency: debt.currency,
        debt: true,
      })),
  ].sort((a, b) => a.date.localeCompare(b.date) || a.title.localeCompare(b.title)) : [];
  const scheduledDates = [...new Set(scheduledItems.map((item) => item.date))]
    .map((value) => new Date(`${value}T12:00:00`));
  const selectedItems = scheduledItems.filter((item) => item.date === selectedDay);

  return (
    <Card>
      <CardHeader className="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
        <div>
          <CardTitle>{t("cashFlowForecast")}</CardTitle>
          <CardDescription className="mt-1">{t("cashFlowForecastDescription")}</CardDescription>
        </div>
        <Select value={String(days)} onValueChange={(value) => setDays(Number(value) as typeof days)}>
          <SelectTrigger className="w-full sm:w-36" aria-label={t("forecastHorizon")}><SelectValue /></SelectTrigger>
          <SelectContent>
            {dayOptions.map((option) => <SelectItem key={option} value={String(option)}>{t("forecastDays").replace("{days}", String(option))}</SelectItem>)}
          </SelectContent>
        </Select>
      </CardHeader>
      <CardContent className="grid gap-4">
        {query.isError
          ? <p role="alert" className="text-sm text-rose-700">{t("cashFlowForecastError")}</p>
          : query.isPending
            ? <p role="status" className="text-sm text-zinc-500">{t("loadingReport")}</p>
            : forecast && (
              <>
                <p className="text-xs text-zinc-500">
                  {t("cashFlowForecastWindow").replace("{from}", date(forecast.from)).replace("{through}", date(forecast.through))}
                </p>
                <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
                  {forecast.accounts.map((account) => (
                    <div key={account.account_id} className="grid gap-1 rounded-lg border border-zinc-200 p-3">
                      <span className="text-sm font-medium">{account.account_name}</span>
                      <span className="text-xs text-zinc-500">{t("forecastCurrentBalance")}: {money(account.current_balance_minor, account.currency)}</span>
                      <span className={`text-lg font-semibold tabular-nums ${account.projected_balance_minor < 0 ? "text-rose-700" : "text-zinc-900"}`}>
                        {money(account.projected_balance_minor, account.currency)}
                      </span>
                      <span className="text-xs text-zinc-500">
                        {t("forecastLowestBalance")}: {money(account.lowest_balance_minor, account.currency)} · {date(account.lowest_balance_on)}
                      </span>
                    </div>
                  ))}
                </div>
                {debtsQuery.isError && <p role="alert" className="text-sm text-rose-700">{t("debtLoadError")}</p>}
                <div className="grid gap-4 lg:grid-cols-[auto_minmax(0,1fr)]">
                  <div className="w-fit rounded-lg border border-zinc-200 bg-white">
                    <Calendar
                      mode="single"
                      locale={language === "es" ? es : enGB}
                      selected={new Date(`${selectedDay}T12:00:00`)}
                      onSelect={(value) => {
                        if (value) setSelectedDay(`${value.getFullYear()}-${String(value.getMonth() + 1).padStart(2, "0")}-${String(value.getDate()).padStart(2, "0")}`);
                      }}
                      modifiers={{ scheduled: scheduledDates }}
                      labels={{
                        labelPrevious: () => t("previousMonth"),
                        labelNext: () => t("nextMonth"),
                      }}
                    />
                  </div>
                  <div className="min-w-0">
                    <h3 className="mb-2 text-sm font-semibold">{t("forecastScheduledItems")}</h3>
                    {selectedItems.length === 0
                      ? <p className="rounded-lg bg-zinc-50 px-3 py-4 text-sm text-zinc-500">{t("calendarNoItemsForDay")}</p>
                      : <div className="divide-y divide-zinc-100 rounded-lg border border-zinc-200">
                        {selectedItems.map((item) => (
                          <div key={item.key} className="flex flex-wrap items-center justify-between gap-2 px-3 py-3 text-sm">
                            <span className="min-w-0">
                              <span className="block truncate font-medium">{item.title}</span>
                              <span className="mt-0.5 block text-xs text-zinc-500">{date(item.date)} · {item.detail}{item.debt ? ` · ${t("indicativeNoPayment")}` : ""}</span>
                            </span>
                            <span className="font-medium tabular-nums">{money(item.amount, item.currency)}</span>
                          </div>
                        ))}
                      </div>}
                    <p className="mt-2 text-xs text-zinc-500">{t("calendarLegend")}</p>
                  </div>
                </div>
                <p className="text-xs text-zinc-500">{t("cashFlowForecastCaveat")}</p>
              </>
            )}
      </CardContent>
    </Card>
  );
}
