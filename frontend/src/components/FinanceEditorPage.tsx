import { useState, type FormEvent } from "react";
import { ArrowLeft, Save } from "lucide-react";
import type { BudgetCategory, FinancialAccount, FinancialTransaction, RecurringTransaction } from "../types";
import { useI18n } from "../i18n";
import { formatMinorUnits, parseMinorUnits } from "../lib/money";
import { FinanceDatePicker } from "./FinanceDatePicker";
import { Button } from "./ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "./ui/card";
import { Input } from "./ui/input";
import { Label } from "./ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "./ui/select";

export type FinanceEditor =
  | { kind: "category"; item?: BudgetCategory }
  | { kind: "account"; item?: FinancialAccount }
  | { kind: "transaction"; item?: FinancialTransaction }
  | { kind: "recurring"; item?: RecurringTransaction }
  | { kind: "allocation"; categoryId: string; amountMinor: number }
  | { kind: "confirm-archive"; item: FinancialAccount }
  | { kind: "confirm-archive-category"; item: BudgetCategory }
  | { kind: "confirm-delete"; item: FinancialTransaction };

export type FinanceSaveInput =
  | { kind: "category"; item?: BudgetCategory; name: string; categoryKind: BudgetCategory["kind"]; color: string; parentId: string }
  | { kind: "account"; item?: FinancialAccount; name: string; currencyCode: string; openingBalanceMinor: number }
  | { kind: "transaction"; item?: FinancialTransaction; accountId: string; categoryId: string; transactionKind: FinancialTransaction["kind"]; amountMinor: number; exchangeRateScaled: number | null; date: string; note: string; transferAccountId: string; tags: string[] }
  | { kind: "recurring"; item?: RecurringTransaction; accountId: string; categoryId: string; transactionKind: FinancialTransaction["kind"]; amountMinor: number; exchangeRateScaled: number | null; date: string; note: string; transferAccountId: string; frequency: "daily" | "weekly" | "monthly" | "yearly" }
  | { kind: "allocation"; categoryId: string; amountMinor: number };

export function FinanceEditorPage({ editor, accounts, categories, currency, onBack, onSave, onConfirm }: {
  editor: FinanceEditor;
  accounts: FinancialAccount[];
  categories: BudgetCategory[];
  currency: string;
  onBack: () => void;
  onSave: (input: FinanceSaveInput) => Promise<void>;
  onConfirm: () => Promise<void>;
}) {
  const { t } = useI18n();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const today = new Date().toISOString().slice(0, 10);
  const transaction = editor.kind === "transaction" ? editor.item : undefined;
  const recurring = editor.kind === "recurring";
  const recurringItem = editor.kind === "recurring" ? editor.item : undefined;
  const [name, setName] = useState(editor.kind === "account" ? editor.item?.name ?? "" : editor.kind === "category" ? editor.item?.name ?? "" : "");
  const [kind, setKind] = useState<BudgetCategory["kind"]>(editor.kind === "category" ? editor.item?.kind ?? "expense" : "expense");
  const [parentId, setParentId] = useState("");
  const [color, setColor] = useState(editor.kind === "category" ? editor.item?.color ?? "#8b7cf6" : "#8b7cf6");
  const [opening, setOpening] = useState(formatMinorUnits(editor.kind === "account" ? editor.item?.opening_balance_minor ?? 0 : 0));
  const [accountCurrency, setAccountCurrency] = useState(editor.kind === "account" ? editor.item?.currency ?? currency : currency);
  const [amount, setAmount] = useState(formatMinorUnits(transaction?.amount_minor ?? recurringItem?.amount_minor ?? (editor.kind === "allocation" ? editor.amountMinor : 0)));
  const [transactionKind, setTransactionKind] = useState<FinancialTransaction["kind"]>(transaction?.kind ?? recurringItem?.kind ?? "expense");
  const [accountId, setAccountId] = useState(transaction?.account_id ?? recurringItem?.account_id ?? accounts[0]?.id ?? "");
  const initialRate = transaction?.budget_exchange_rate_scaled ?? recurringItem?.budget_exchange_rate_scaled;
  const [exchangeRate, setExchangeRate] = useState(initialRate == null ? "" : String(initialRate / 100000000));
  const [categoryId, setCategoryId] = useState(transaction?.category_id ?? recurringItem?.category_id ?? "");
  const [transferId, setTransferId] = useState(transaction?.transfer_account_id ?? recurringItem?.transfer_account_id ?? accounts.find((account) => account.id !== accountId)?.id ?? "");
  const [date, setDate] = useState(transaction?.occurred_on ?? recurringItem?.next_due_on ?? today);
  const [note, setNote] = useState(transaction?.note ?? recurringItem?.note ?? "");
  const [tags, setTags] = useState(transaction?.tags?.join(", ") ?? "");
  const [frequency, setFrequency] = useState<"daily" | "weekly" | "monthly" | "yearly">(recurringItem?.frequency ?? "monthly");
  const title = editor.kind === "category" ? editor.item ? t("editCategory") : t("newCategory")
    : editor.kind === "account" ? editor.item ? t("editAccount") : t("addAccount")
      : editor.kind === "transaction" ? editor.item ? t("editMovement") : t("addMovement")
         : recurring ? recurringItem ? t("editRecurring") : t("newRecurring")
        : editor.kind === "allocation" ? t("editAllocation")
          : editor.kind === "confirm-archive" ? t("archiveAccount")
            : editor.kind === "confirm-archive-category" ? t("archiveCategory")
            : t("delete");

  async function submit(event: FormEvent) {
    event.preventDefault();
    setError("");
    setBusy(true);
    try {
      if (editor.kind === "category") await onSave({ kind: "category", item: editor.item, name, categoryKind: kind, color, parentId });
      else if (editor.kind === "account") {
        const openingBalanceMinor = parseMinorUnits(opening);
        if (openingBalanceMinor === null) throw new Error(t("invalidMoneyAmount"));
        await onSave({ kind: "account", item: editor.item, name, currencyCode: accountCurrency.trim().toUpperCase(), openingBalanceMinor });
      } else if (editor.kind === "transaction") {
        const amountMinor = parseMinorUnits(amount);
        if (amountMinor === null || amountMinor <= 0) throw new Error(t("invalidMoneyAmount"));
        const selectedAccountCurrency = accounts.find((item) => item.id === accountId)?.currency ?? currency;
        const rate = selectedAccountCurrency === currency ? null : parseRateScaled(exchangeRate);
        if (selectedAccountCurrency !== currency && rate === null) throw new Error(t("exchangeRateRequired"));
        const tagList = tags.split(",").map((tag) => tag.trim()).filter(Boolean);
        if (tagList.length > 10 || tagList.some((tag) => tag.length > 32)) throw new Error(t("invalidTransactionTags"));
        await onSave({ kind: "transaction", item: editor.item, accountId, categoryId, transactionKind, amountMinor, exchangeRateScaled: rate, date, note, transferAccountId: transferId, tags: tagList });
      } else if (editor.kind === "recurring") {
        const amountMinor = parseMinorUnits(amount);
        if (amountMinor === null || amountMinor <= 0) throw new Error(t("invalidMoneyAmount"));
        const selectedAccountCurrency = accounts.find((item) => item.id === accountId)?.currency ?? currency;
        const rate = selectedAccountCurrency === currency ? null : parseRateScaled(exchangeRate);
        if (transactionKind !== "transfer" && selectedAccountCurrency !== currency && rate === null) throw new Error(t("exchangeRateRequired"));
        await onSave({ kind: "recurring", item: editor.item, accountId, categoryId, transactionKind, amountMinor, exchangeRateScaled: rate, date, note, transferAccountId: transferId, frequency });
      } else if (editor.kind === "allocation") {
        const amountMinor = parseMinorUnits(amount);
        if (amountMinor === null || amountMinor < 0) throw new Error(t("invalidMoneyAmount"));
        await onSave({ kind: "allocation", categoryId: editor.categoryId, amountMinor });
      }
      else await onConfirm();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t("genericError"));
    } finally {
      setBusy(false);
    }
  }

  const confirmation = editor.kind === "confirm-archive" || editor.kind === "confirm-archive-category" || editor.kind === "confirm-delete";
  const subtitle = confirmation
    ? editor.kind === "confirm-archive" ? t("confirmArchiveAccount")
      : editor.kind === "confirm-archive-category" ? t("confirmArchiveCategory")
        : t("confirmDeleteTransaction")
    : t("financeFormDescription");
  const gridClass = editor.kind === "category" || editor.kind === "account" || editor.kind === "allocation"
    ? "mx-auto grid w-full max-w-2xl gap-4"
    : "grid gap-4 md:grid-cols-2";
  const submitLabel = busy ? t("saving") : confirmation ? title : t("save");
  return <main className="mx-auto grid w-full max-w-5xl flex-1 content-start gap-5 pb-10">
    <form onSubmit={(event) => void submit(event)} className="grid gap-5">
      <header className="flex flex-wrap items-center gap-3 border-b border-zinc-200 pb-4">
        <Button type="button" variant="outline" size="icon" onClick={onBack} aria-label={t("back")}>
          <ArrowLeft />
        </Button>
        <div className="min-w-0 flex-1">
          <h1 className="text-xl font-semibold tracking-tight text-zinc-950">{title}</h1>
          <p className="mt-1 text-sm text-zinc-500">{subtitle}</p>
        </div>
        <div className="hidden items-center gap-2 sm:flex">
          <Button type="button" variant="outline" onClick={onBack} disabled={busy}>{t("cancel")}</Button>
          <Button type="submit" variant={confirmation ? "destructive" : "default"} disabled={busy}>
            <Save />{submitLabel}
          </Button>
        </div>
      </header>
      {error && <div role="alert" className="rounded-md border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700">{error}</div>}
      {confirmation ? <Card className="mx-auto w-full max-w-2xl border-red-200">
        <CardHeader>
          <CardTitle>{t("confirmationRequired")}</CardTitle>
          <CardDescription>{subtitle}</CardDescription>
        </CardHeader>
        <CardContent>
          <div className="rounded-md border border-zinc-200 bg-zinc-50 px-4 py-3 text-sm text-zinc-800">
            {editor.kind === "confirm-archive" || editor.kind === "confirm-archive-category" ? editor.item.name : editor.item.note || t("noCategory")}
          </div>
        </CardContent>
      </Card> : <div className={gridClass}>
        {editor.kind === "category" && <Card>
          <CardHeader>
            <CardTitle>{t("generalInformation")}</CardTitle>
            <CardDescription>{t("manageCategoriesDescription")}</CardDescription>
          </CardHeader>
          <CardContent className="grid gap-5 sm:grid-cols-2">
            <div className="grid gap-2">
              <Label htmlFor="category-name">{t("categoryName")}</Label>
              <Input id="category-name" required maxLength={80} value={name} onChange={(event) => setName(event.target.value)} />
            </div>
            <div className="grid gap-2">
              <Label htmlFor="category-kind">{t("categoryType")}</Label>
              <Select value={kind} onValueChange={(value) => setKind(value as BudgetCategory["kind"])} disabled={Boolean(editor.item)}>
                <SelectTrigger id="category-kind"><SelectValue /></SelectTrigger>
                <SelectContent>
                  <SelectItem value="expense">{t("expenseType")}</SelectItem>
                  <SelectItem value="income">{t("incomeType")}</SelectItem>
                  <SelectItem value="savings">{t("savingsType")}</SelectItem>
                </SelectContent>
              </Select>
            </div>
            {!editor.item && <div className="grid gap-2">
              <Label htmlFor="category-parent">{t("parentCategory")}</Label>
              <Select value={parentId || "none"} onValueChange={(value) => setParentId(value === "none" ? "" : value)}>
                <SelectTrigger id="category-parent"><SelectValue /></SelectTrigger>
                <SelectContent>
                  <SelectItem value="none">{t("noParentCategory")}</SelectItem>
                  {categories.filter((item) => item.kind === kind).map((item) => <SelectItem key={item.id} value={item.id}>{item.name}</SelectItem>)}
                </SelectContent>
              </Select>
            </div>}
            <div className="grid gap-2">
              <Label htmlFor="category-color">{t("color")}</Label>
              <Input id="category-color" type="color" className="w-14 px-1" value={color} onChange={(event) => setColor(event.target.value)} />
            </div>
          </CardContent>
        </Card>}
        {editor.kind === "account" && <Card>
          <CardHeader>
            <CardTitle>{t("generalInformation")}</CardTitle>
            <CardDescription>{t("accountBalances")} · {t("supportedCurrenciesDescription")}</CardDescription>
          </CardHeader>
          <CardContent className="grid gap-5 sm:grid-cols-2">
            <div className="grid gap-2">
              <Label htmlFor="account-name">{t("accountName")}</Label>
              <Input id="account-name" required maxLength={80} value={name} onChange={(event) => setName(event.target.value)} />
            </div>
            <div className="grid gap-2">
              <Label htmlFor="account-currency">{t("currency")}</Label>
              <Select value={accountCurrency} onValueChange={setAccountCurrency} disabled={Boolean(editor.item)}>
                <SelectTrigger id="account-currency"><SelectValue /></SelectTrigger>
                <SelectContent>
                  {["EUR", "USD", "GBP", "CHF"].map((code) => <SelectItem key={code} value={code}>{code}</SelectItem>)}
                </SelectContent>
              </Select>
            </div>
            <div className="grid gap-2">
              <Label htmlFor="account-opening-balance">{t("openingBalance")} ({accountCurrency})</Label>
              <Input id="account-opening-balance" required type="number" step="0.01" value={opening} onChange={(event) => setOpening(event.target.value)} />
            </div>
          </CardContent>
        </Card>}
        {editor.kind === "allocation" && <Card>
          <CardHeader>
            <CardTitle>{t("budgetAllocation")}</CardTitle>
            <CardDescription>{t("allocateIncome")}</CardDescription>
          </CardHeader>
          <CardContent className="grid max-w-sm gap-2">
            <Label htmlFor="allocation-amount">{t("planned")}</Label>
            <Input id="allocation-amount" required min="0" type="number" step="0.01" value={amount} onChange={(event) => setAmount(event.target.value)} />
          </CardContent>
        </Card>}
        {(editor.kind === "transaction" || recurring) && <>
          <Card className="h-full">
            <CardHeader>
              <CardTitle>{t("transactionDetails")}</CardTitle>
              <CardDescription>{t("financeFormDescription")}</CardDescription>
            </CardHeader>
            <CardContent className="grid gap-5">
              <div className="grid gap-5 sm:grid-cols-2">
                <div className="grid gap-2">
                  <Label htmlFor="transaction-kind">{t("movementType")}</Label>
                  <Select value={transactionKind} onValueChange={(value) => setTransactionKind(value as FinancialTransaction["kind"])}>
                    <SelectTrigger id="transaction-kind"><SelectValue /></SelectTrigger>
                    <SelectContent>
                      <SelectItem value="expense">{t("expenseType")}</SelectItem>
                      <SelectItem value="income">{t("incomeType")}</SelectItem>
                      <SelectItem value="transfer">{t("transferType")}</SelectItem>
                    </SelectContent>
                  </Select>
                </div>
                <div className="grid gap-2">
                  <Label htmlFor="transaction-amount">{t("amount")} ({accounts.find((item) => item.id === accountId)?.currency ?? currency})</Label>
                  <Input id="transaction-amount" required min="0.01" type="number" step="0.01" value={amount} onChange={(event) => setAmount(event.target.value)} />
                </div>
                {transactionKind !== "transfer" && (accounts.find((item) => item.id === accountId)?.currency ?? currency) !== currency && <div className="grid gap-2">
                  <Label htmlFor="transaction-exchange-rate">{t("budgetExchangeRate").replace("{currency}", currency)}</Label>
                  <Input id="transaction-exchange-rate" required min="0.00000001" type="number" step="0.00000001" value={exchangeRate} onChange={(event) => setExchangeRate(event.target.value)} />
                  <p className="text-xs text-zinc-500">{t("budgetExchangeRateHelp")}</p>
                </div>}
                <div className="grid gap-2">
                 <Label htmlFor="transaction-date">{recurring ? t("nextDue") : t("date")}</Label>
                 <FinanceDatePicker label={recurring ? t("nextDue") : t("date")} value={date} onChange={setDate} />
                </div>
                <div className="grid gap-2 sm:col-span-2">
                  <Label htmlFor="transaction-description">{t("description")}</Label>
                  <Input id="transaction-description" maxLength={500} value={note} onChange={(event) => setNote(event.target.value)} />
                </div>
                {!recurring && <div className="grid gap-2 sm:col-span-2">
                  <Label htmlFor="transaction-tags">{t("transactionTags")}</Label>
                  <Input id="transaction-tags" maxLength={340} value={tags} onChange={(event) => setTags(event.target.value)} placeholder={t("transactionTagsPlaceholder")} />
                  <p className="text-xs text-zinc-500">{t("transactionTagsHelp")}</p>
                </div>}
              </div>
            </CardContent>
          </Card>
          <Card className="h-full">
            <CardHeader>
              <CardTitle>{t("assignment")}</CardTitle>
              <CardDescription>{t("accountBalances")}</CardDescription>
            </CardHeader>
            <CardContent className="grid gap-5">
              <div className="grid gap-2">
                <Label htmlFor="transaction-account">{t("account")}</Label>
                <Select value={accountId} onValueChange={setAccountId} required>
                  <SelectTrigger id="transaction-account"><SelectValue /></SelectTrigger>
                  <SelectContent>{accounts.map((item) => <SelectItem key={item.id} value={item.id}>{item.name}</SelectItem>)}</SelectContent>
                </Select>
              </div>
              {transactionKind !== "transfer" ? <div className="grid gap-2">
                <Label htmlFor="transaction-category">{t("category")}</Label>
                <Select value={categoryId || (!recurring ? "unclassified" : "")} onValueChange={(value) => setCategoryId(value === "unclassified" ? "" : value)} required={recurring}>
                  <SelectTrigger id="transaction-category"><SelectValue placeholder={t("selectCategory")} /></SelectTrigger>
                  <SelectContent>{!recurring && <SelectItem value="unclassified">{t("unclassified")}</SelectItem>}{categories.filter((item) => item.kind === transactionKind).map((item) => <SelectItem key={item.id} value={item.id}>{item.name}</SelectItem>)}</SelectContent>
                </Select>
              </div> : <div className="grid gap-2">
                <Label htmlFor="transaction-transfer-to">{t("transferTo")}</Label>
                <Select value={transferId} onValueChange={setTransferId} required>
                  <SelectTrigger id="transaction-transfer-to"><SelectValue /></SelectTrigger>
                  <SelectContent>{accounts.filter((item) => item.id !== accountId).map((item) => <SelectItem key={item.id} value={item.id}>{item.name}</SelectItem>)}</SelectContent>
                </Select>
              </div>}
              {recurring && <div className="grid gap-2">
                <Label htmlFor="recurrence-frequency">{t("frequency")}</Label>
                <Select value={frequency} onValueChange={(value) => setFrequency(value as typeof frequency)}>
                  <SelectTrigger id="recurrence-frequency"><SelectValue /></SelectTrigger>
                  <SelectContent>
                    <SelectItem value="daily">{t("daily")}</SelectItem>
                    <SelectItem value="weekly">{t("weekly")}</SelectItem>
                    <SelectItem value="monthly">{t("monthly")}</SelectItem>
                    <SelectItem value="yearly">{t("yearly")}</SelectItem>
                  </SelectContent>
                </Select>
              </div>}
            </CardContent>
          </Card>
        </>}
      </div>}
      <div className="flex gap-2 sm:hidden">
        <Button type="button" variant="outline" className="flex-1" onClick={onBack} disabled={busy}>{t("cancel")}</Button>
        <Button type="submit" variant={confirmation ? "destructive" : "default"} className="flex-1" disabled={busy}>
          <Save />{submitLabel}
        </Button>
      </div>
    </form>
  </main>;
}

function parseRateScaled(value: string): number | null {
  const normalized = value.trim();
  if (!/^\d+(\.\d{1,8})?$/.test(normalized)) return null;
  const [whole, fraction = ""] = normalized.split(".");
  const scaled = Number(whole) * 100000000 + Number(fraction.padEnd(8, "0"));
  return Number.isSafeInteger(scaled) && scaled > 0 ? scaled : null;
}
