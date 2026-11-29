import { useRef, useState } from "react";
import { ArrowLeft, FileUp, Trash2 } from "lucide-react";
import { toast } from "sonner";
import type { BudgetCategory, FinancialAccount } from "../types";
import { useI18n, type MessageKey } from "../i18n";
import { parseMinorUnits } from "../lib/money";
import type { ImportTransactionInput, ImportTransactionResult } from "../services/finance-api";
import { Button } from "./ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "./ui/card";
import { Label } from "./ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "./ui/select";

type CsvField = "date" | "type" | "account" | "category" | "amount" | "destination" | "note";
type CsvMapping = Record<CsvField, string>;
type CsvImportProfile = { name: string; columns: Partial<Record<CsvField, string>> };

const NO_COLUMN = "none";
const requiredFields: CsvField[] = ["date", "type", "account", "amount", "note"];
const csvFields: CsvField[] = ["date", "type", "account", "category", "amount", "destination", "note"];
const headerAliases: Record<CsvField, string[]> = {
  date: ["date", "fecha", "transaction date", "transaction_date", "occurred on"],
  type: ["type", "kind", "transaction type", "transaction_type", "tipo"],
  account: ["account", "account name", "account_name", "cuenta", "cuenta origen"],
  category: ["category", "category name", "category_name", "categoría", "categoria"],
  amount: ["amount", "value", "importe", "monto"],
  destination: ["destination", "destination account", "transfer account", "destino", "cuenta destino"],
  note: ["note", "description", "memo", "concept", "nota", "descripción", "descripcion"],
};

function normalizeHeader(value: string): string {
  return value.trim().toLocaleLowerCase().normalize("NFD").replace(/\p{Diacritic}/gu, "");
}

function guessCsvMapping(headers: string[]): CsvMapping {
  const normalizedHeaders = headers.map(normalizeHeader);
  return Object.fromEntries(csvFields.map((field) => {
    const aliases = headerAliases[field].map(normalizeHeader);
    const index = normalizedHeaders.findIndex((header) => aliases.includes(header));
    return [field, index < 0 ? NO_COLUMN : String(index)];
  })) as CsvMapping;
}

export interface ImportRow {
  line: number;
  idempotencyKey: string;
  date: string;
  kind: "income" | "expense" | "transfer";
  account: FinancialAccount;
  category: BudgetCategory | null;
  transferAccount: FinancialAccount | null;
  amountMinor: number;
  exchangeRateScaled: number | null;
  note: string;
  duplicate: boolean;
  selected: boolean;
  error?: string;
}

function parseCsv(text: string): string[][] {
  const delimiter = text.split(/\r?\n/, 1)[0]?.includes(";") ? ";" : ",";
  const rows: string[][] = [];
  let row: string[] = [];
  let cell = "";
  let quoted = false;
  for (let index = 0; index < text.length; index += 1) {
    const char = text[index];
    if (quoted && char === '"' && text[index + 1] === '"') {
      cell += '"';
      index += 1;
    } else if (char === '"') quoted = !quoted;
    else if (!quoted && char === delimiter) {
      row.push(cell.trim()); cell = "";
    } else if (!quoted && (char === "\n" || char === "\r")) {
      if (char === "\r" && text[index + 1] === "\n") index += 1;
      row.push(cell.trim()); cell = "";
      if (row.some(Boolean)) rows.push(row);
      row = [];
    } else cell += char;
  }
  if (quoted) throw new Error("invalidCsv");
  row.push(cell.trim());
  if (row.some(Boolean)) rows.push(row);
  return rows;
}

function signature(row: Pick<ImportRow, "date" | "kind" | "account" | "category" | "transferAccount" | "amountMinor" | "note">) {
  return [row.date, row.kind, row.account.id, row.category?.id ?? "", row.transferAccount?.id ?? "", row.amountMinor, row.note.trim().toLowerCase()].join("|");
}

export function TransactionImportPage({ accountId, accounts, categories, currency, onBack, onFindDuplicates, onImport }: {
  accountId: string;
  accounts: FinancialAccount[];
  categories: BudgetCategory[];
  currency: string;
  onBack: () => void;
  onFindDuplicates: (rows: ImportRow[]) => Promise<number[]>;
  onImport: (rows: ImportTransactionInput[]) => Promise<ImportTransactionResult[]>;
}) {
  const { t } = useI18n();
  const input = useRef<HTMLInputElement>(null);
  const [rows, setRows] = useState<ImportRow[]>([]);
  const [headers, setHeaders] = useState<string[]>([]);
  const [rawRows, setRawRows] = useState<string[][]>([]);
  const [mapping, setMapping] = useState<CsvMapping | null>(null);
  const [profiles, setProfiles] = useState<CsvImportProfile[]>(() => {
    try {
      const stored = localStorage.getItem(`csv-import-profiles:${accountId}`);
      const parsed: unknown = stored ? JSON.parse(stored) : [];
      return Array.isArray(parsed)
        ? parsed.filter((item): item is CsvImportProfile => Boolean(item && typeof item.name === "string" && item.columns && typeof item.columns === "object"))
        : [];
    } catch {
      return [];
    }
  });
  const [profileName, setProfileName] = useState("");
  const [selectedProfile, setSelectedProfile] = useState("");
  const [previewReady, setPreviewReady] = useState(false);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");

  async function readFile(file?: File) {
    setError(""); setMessage(""); setRows([]); setHeaders([]); setRawRows([]); setMapping(null); setSelectedProfile(""); setPreviewReady(false);
    if (!file) return;
    if (file.size > 2 * 1024 * 1024) { setError(t("csvTooLarge")); return; }
    try {
      const table = parseCsv(await file.text());
      const fileHeaders = table.shift() ?? [];
      if (table.length > 5000) throw new Error("csvTooManyRows");
      if (fileHeaders.length < 2) throw new Error("csvColumns");
      setHeaders(fileHeaders);
      setRawRows(table);
      setMapping(guessCsvMapping(fileHeaders));
    } catch (cause) {
      setError(cause instanceof Error && cause.message in {
        invalidCsv: true, csvColumns: true, csvTooManyRows: true,
      } ? t(cause.message as "invalidCsv" | "csvColumns" | "csvTooManyRows") : t("csvReadFailed"));
    }
  }

  function saveImportProfile() {
    const name = profileName.trim();
    if (!name || !mapping) return;
    const columns = Object.fromEntries(csvFields.map((field) => {
      const index = mapping[field] === NO_COLUMN ? -1 : Number(mapping[field]);
      return [field, index >= 0 ? headers[index] ?? "" : ""];
    })) as CsvImportProfile["columns"];
    const next = [...profiles.filter((profile) => profile.name.toLocaleLowerCase() !== name.toLocaleLowerCase()), { name, columns }];
    if (!persistProfiles(next)) return;
    setSelectedProfile(name);
    setProfileName("");
  }

  function applyImportProfile(name: string) {
    setSelectedProfile(name);
    const profile = profiles.find((item) => item.name === name);
    if (!profile) return;
    setMapping(Object.fromEntries(csvFields.map((field) => {
      const header = profile.columns[field];
      const index = header ? headers.findIndex((candidate) => normalizeHeader(candidate) === normalizeHeader(header)) : -1;
      return [field, index < 0 ? NO_COLUMN : String(index)];
    })) as CsvMapping);
  }

  function deleteImportProfile() {
    const next = profiles.filter((profile) => profile.name !== selectedProfile);
    if (!persistProfiles(next)) return;
    setSelectedProfile("");
  }

  function persistProfiles(next: CsvImportProfile[]): boolean {
    try {
      localStorage.setItem(`csv-import-profiles:${accountId}`, JSON.stringify(next));
      setProfiles(next);
      setError("");
      return true;
    } catch {
      setError(t("csvProfileSaveError"));
      return false;
    }
  }

  async function createPreview() {
    if (!mapping) return;
    const missingFields = requiredFields.filter((field) => mapping[field] === NO_COLUMN);
    if (missingFields.length) {
      setError(t("csvMappingMissing"));
      return;
    }
    setBusy(true);
    setError("");
    try {
      const parsed = rawRows.map((cells, index): ImportRow => {
        const get = (field: CsvField) => {
          const column = mapping[field];
          return column === NO_COLUMN ? "" : cells[Number(column)]?.trim() ?? "";
        };
        const date = get("date");
        const kind = get("type").toLowerCase();
        const accountName = get("account");
        const categoryName = get("category");
        const transferAccountName = get("destination");
        const amountText = get("amount");
        const amountMinor = parseMinorUnits(amountText);
        const account = accounts.find((item) => item.name.toLowerCase() === accountName.toLowerCase());
        const category = categoryName
          ? categories.find((item) => item.name.toLowerCase() === categoryName.toLowerCase()) ?? null
          : null;
        const transferAccount = accounts.find((item) => item.name.toLowerCase() === transferAccountName.toLowerCase());
        const rowKind = kind === "income" || kind === "expense" || kind === "transfer" ? kind : null;
        let invalid = "";
        const parsedDate = new Date(`${date}T00:00:00Z`);
        if (!/^\d{4}-\d{2}-\d{2}$/.test(date) || Number.isNaN(parsedDate.getTime()) || parsedDate.toISOString().slice(0, 10) !== date) invalid = t("csvInvalidDate");
        else if (!rowKind) invalid = t("csvInvalidType");
        else if (!account) invalid = t("csvAccountNotFound");
        else if (rowKind === "transfer" && (!transferAccount || transferAccount.id === account?.id)) invalid = t("csvTransferAccountInvalid");
        else if (rowKind !== "transfer" && categoryName && (!category || category.kind !== rowKind)) invalid = t("csvCategoryNotFound");
        else if (amountMinor === null || amountMinor <= 0) invalid = t("csvInvalidAmount");
        return { line: index + 2, idempotencyKey: crypto.randomUUID(), date, kind: rowKind ?? "expense", account: account!, category: rowKind === "transfer" ? null : category, transferAccount: rowKind === "transfer" ? transferAccount ?? null : null, amountMinor: amountMinor ?? 0, exchangeRateScaled: null, note: get("note"), duplicate: false, selected: true, ...(invalid ? { error: invalid, selected: false } : {}) };
      });
      const valid = parsed.filter((row) => !row.error);
      const existingDuplicates = new Set(valid.length ? await onFindDuplicates(valid) : []);
      const duplicateKeys = new Set<string>();
      setRows(parsed.map((row) => {
        if (row.error) return row;
        const key = signature(row);
        const duplicate = existingDuplicates.has(row.line) || duplicateKeys.has(key);
        duplicateKeys.add(key);
        return { ...row, duplicate, selected: !duplicate };
      }));
      setPreviewReady(true);
    } catch (cause) {
      setError(cause instanceof Error && cause.message === "csvTooManyMonths"
        ? t("csvTooManyMonths")
        : t("csvReadFailed"));
    } finally {
      setBusy(false);
    }
  }

  function downloadTemplate() {
    const blob = new Blob(["date,type,account,category,amount,destination,note\r\n"], { type: "text/csv;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = "budgets-import-template.csv";
    link.click();
    URL.revokeObjectURL(url);
  }

  async function importSelected() {
    const selected = rows.filter((row) => row.selected && !row.error && (!needsRate(row) || (row.exchangeRateScaled ?? 0) > 0));
    setBusy(true); setError(""); setMessage("");
    let imported = 0;
    let failed = 0;
    const outcomes = new Map<number, ImportTransactionResult["status"]>();
    for (let start = 0; start < selected.length; start += 250) {
      const chunk = selected.slice(start, start + 250);
      try {
        for (const outcome of await onImport(chunk.map(toImportInput))) {
          outcomes.set(outcome.line, outcome.status);
        }
      } catch {
        chunk.forEach((row) => outcomes.set(row.line, "failed"));
      }
    }
    for (const row of selected) {
      const status = outcomes.get(row.line) ?? "failed";
      if (status === "imported") imported += 1;
      else if (status !== "duplicate") failed += 1;
    }
    setRows((current) => current.map((row) => {
      const status = outcomes.get(row.line);
      if (!status) return row;
      if (status === "imported") return { ...row, selected: false };
      if (status === "duplicate") return { ...row, selected: false, duplicate: true };
      if (status === "failed") return { ...row, selected: true };
      return { ...row, selected: false, error: t("csvImportRowFailed") };
    }));
    setBusy(false);
    setMessage(`${t("csvImportedCount")} ${imported}`);
    if (imported > 0) toast.success(`${t("csvImportedCount")} ${imported}`);
    if (failed > 0) toast.error(t("csvImportFailures").replace("{count}", String(failed)));
  }

  const needsRate = (row: ImportRow) => row.kind !== "transfer" && row.account.currency !== currency;
  const selectedCount = rows.filter((row) => row.selected && !row.error && (!needsRate(row) || (row.exchangeRateScaled ?? 0) > 0)).length;
  return <main className="mx-auto grid w-full max-w-5xl flex-1 content-start gap-5 pb-10">
    <header className="flex items-center gap-3 border-b border-zinc-200 pb-4">
      <Button type="button" variant="outline" size="icon" onClick={onBack} aria-label={t("back")}><ArrowLeft /></Button>
      <div className="min-w-0 flex-1"><h1 className="text-xl font-semibold tracking-tight">{t("importCsv")}</h1><p className="mt-1 text-sm text-zinc-500">{t("csvInstructions")}</p></div>
    </header>
    <Card>
      <CardHeader><CardTitle>{t("csvPreview")}</CardTitle><CardDescription>{t("csvFormatHelp")}</CardDescription></CardHeader>
      <CardContent className="grid gap-4">
        <input ref={input} hidden type="file" accept=".csv,text/csv" onChange={(event) => void readFile(event.target.files?.[0])} />
        <div className="flex flex-wrap gap-2">
          <Button type="button" variant="outline" onClick={() => input.current?.click()}><FileUp />{t("chooseCsv")}</Button>
          <Button type="button" variant="outline" onClick={downloadTemplate}>{t("downloadCsvTemplate")}</Button>
        </div>
        {headers.length > 0 && mapping && !previewReady && <section className="grid gap-4 rounded-lg border border-zinc-200 bg-zinc-50 p-4">
          <div><h3 className="text-sm font-semibold">{t("csvMapColumns")}</h3><p className="mt-1 text-xs text-zinc-500">{t("csvMappingDescription")}</p></div>
          <div className="grid gap-2 rounded-md border border-zinc-200 bg-white p-3 sm:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_auto_auto] sm:items-end">
            <div className="grid gap-1.5">
              <Label htmlFor="csv-import-profile-select">{t("csvImportProfiles")}</Label>
              <Select value={selectedProfile || "none"} onValueChange={(value) => value === "none" ? setSelectedProfile("") : applyImportProfile(value)}>
                <SelectTrigger id="csv-import-profile-select"><SelectValue /></SelectTrigger>
                <SelectContent>
                  <SelectItem value="none">{t("selectCsvProfile")}</SelectItem>
                  {profiles.map((profile) => <SelectItem key={profile.name} value={profile.name}>{profile.name}</SelectItem>)}
                </SelectContent>
              </Select>
            </div>
            <div className="grid gap-1.5">
              <Label htmlFor="csv-import-profile-name">{t("csvImportProfileName")}</Label>
              <input id="csv-import-profile-name" maxLength={60} value={profileName} onChange={(event) => setProfileName(event.target.value)} className="h-9 rounded-md border border-zinc-200 bg-white px-3 text-sm" />
            </div>
            <Button type="button" variant="outline" disabled={!profileName.trim()} onClick={saveImportProfile}>{t("saveCsvProfile")}</Button>
            <Button type="button" variant="ghost" disabled={!selectedProfile} aria-label={t("deleteCsvProfile")} onClick={deleteImportProfile}><Trash2 />{t("deleteCsvProfile")}</Button>
          </div>
          <p className="text-xs text-zinc-500">{t("csvProfilesBrowserOnly")}</p>
          <div className="grid gap-3 sm:grid-cols-2">
            {csvFields.map((field) => <div className="grid gap-1.5" key={field}>
              <Label htmlFor={`csv-map-${field}`}>{t(`csvField${field[0].toUpperCase()}${field.slice(1)}` as MessageKey)}{requiredFields.includes(field) ? " *" : ""}</Label>
              <Select value={mapping[field]} onValueChange={(value) => setMapping((current) => current ? { ...current, [field]: value } : current)}>
                <SelectTrigger id={`csv-map-${field}`}><SelectValue /></SelectTrigger>
                <SelectContent>
                  <SelectItem value={NO_COLUMN}>{t("csvNoColumn")}</SelectItem>
                  {headers.map((header, index) => <SelectItem key={`${index}-${header}`} value={String(index)}>{header || t("csvUnnamedColumn")} · {index + 1}</SelectItem>)}
                </SelectContent>
              </Select>
            </div>)}
          </div>
          <div className="flex justify-end"><Button type="button" disabled={busy} onClick={() => void createPreview()}>{busy ? t("loading") : t("csvBuildPreview")}</Button></div>
        </section>}
        {rows.length > 0 && <div className="max-h-[420px] overflow-auto rounded-md border border-zinc-200">
          <div className="sticky top-0 flex items-center justify-between border-b border-zinc-200 bg-zinc-50 px-3 py-2 text-sm">
            <b>{t("csvPreview")}: {rows.length}</b><span className="text-zinc-500">{t("csvSelected")}: {selectedCount}</span>
          </div>
          {rows.map((row) => <div className="grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-3 gap-y-1 border-b border-zinc-100 px-3 py-2.5 text-sm last:border-0" key={row.line}>
            <input type="checkbox" className="size-4 accent-zinc-900" disabled={Boolean(row.error) || row.duplicate || (needsRate(row) && !row.exchangeRateScaled)} checked={row.selected} aria-label={`${t("csvSelectRow")} ${row.line}`} onChange={(event) => setRows((current) => current.map((item) => item.line === row.line ? { ...item, selected: event.target.checked } : item))} />
            <span className="truncate">{row.date} · {row.account?.name ?? "—"} · {row.kind === "transfer" ? row.transferAccount?.name ?? "—" : row.category?.name ?? t("unclassified")}</span>
            <b className="text-right tabular-nums">{row.amountMinor ? (row.amountMinor / 100).toFixed(2) : "—"}</b>
            <small className={`col-start-2 col-end-4 ${row.error || row.duplicate ? "text-amber-700" : "text-zinc-500"}`}>{row.error || (row.duplicate ? t("csvDuplicate") : row.kind)}</small>
            {needsRate(row) && !row.error && <div className="col-start-2 col-end-4 grid max-w-sm gap-1">
              <Label htmlFor={`csv-rate-${row.line}`}>{t("budgetExchangeRate").replace("{currency}", currency)}</Label>
              <input id={`csv-rate-${row.line}`} type="number" min="0.00000001" step="0.00000001" value={row.exchangeRateScaled == null ? "" : formatRate(row.exchangeRateScaled)} onChange={(event) => {
                const rate = parseRate(event.target.value);
                setRows((current) => current.map((item) => item.line === row.line ? { ...item, exchangeRateScaled: rate } : item));
              }} className="h-9 rounded-md border border-zinc-200 bg-white px-3 text-sm" />
            </div>}
          </div>)}
        </div>}
        {error && <div role="alert" className="rounded-md border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700">{error}</div>}
        {message && <p role="status" className="text-sm font-medium text-emerald-700">{message}</p>}
        <div className="flex justify-end gap-2 border-t border-zinc-200 pt-4">
          <Button type="button" variant="outline" onClick={onBack}>{t("cancel")}</Button>
          <Button type="button" disabled={busy || selectedCount === 0} onClick={() => void importSelected()}>{busy ? t("importingCsv") : t("importSelected")}</Button>
        </div>
      </CardContent>
    </Card>
  </main>;
}

function toImportInput(row: ImportRow): ImportTransactionInput {
  return {
    line: row.line,
    idempotency_key: row.idempotencyKey,
    account_id: row.account.id,
    category_id: row.kind === "transfer" ? null : row.category?.id ?? null,
    kind: row.kind,
    amount_minor: row.amountMinor,
    budget_exchange_rate_scaled: row.exchangeRateScaled,
    occurred_on: row.date,
    note: row.note,
    transfer_account_id: row.kind === "transfer" ? row.transferAccount?.id ?? null : null,
  };
}

function parseRate(value: string): number | null {
  const normalized = value.trim();
  if (!/^\d+(\.\d{1,8})?$/.test(normalized)) return null;
  const [whole, fraction = ""] = normalized.split(".");
  const scaled = Number(whole) * 100000000 + Number(fraction.padEnd(8, "0"));
  return Number.isSafeInteger(scaled) && scaled > 0 ? scaled : null;
}

function formatRate(scaled: number): string {
  const whole = Math.floor(scaled / 100000000);
  const fraction = String(scaled % 100000000).padStart(8, "0").replace(/0+$/, "");
  return fraction ? `${whole}.${fraction}` : String(whole);
}
