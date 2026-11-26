import { useEffect, useMemo, useState } from "react";
import "../api-clients.css";
import { getCoreRowModel, getPaginationRowModel, getSortedRowModel, useReactTable, type ColumnDef, type SortingState } from "@tanstack/react-table";
import { Check, CircleCheck, CircleX, Copy, KeyRound, Plus, ShieldOff, Trash2, X } from "lucide-react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { ApiClient } from "../types";
import { useI18n, type MessageKey } from "../i18n";
import { authApi } from "../services/auth-api";
import { DataTable } from "./DataTable";
import { Button } from "./ui/button";
import { Checkbox } from "./ui/checkbox";
import { Input } from "./ui/input";
import { Badge } from "./ui/badge";

export function ApiClientsPanel() {
  const { t } = useI18n();
  const queryClient = useQueryClient();
  const clientsQuery = useQuery({ queryKey: ["api-clients"], queryFn: authApi.apiClients });
  const scopesQuery = useQuery({ queryKey: ["api-client-scopes"], queryFn: authApi.apiClientScopes });
  const [creating, setCreating] = useState(false);
  const [name, setName] = useState("");
  const [search, setSearch] = useState("");
  const [scopes, setScopes] = useState<string[]>([]);
  const [sorting, setSorting] = useState<SortingState>([]);
  const [created, setCreated] = useState<{ clientId: string; secret: string } | null>(null);
  const [revokeTarget, setRevokeTarget] = useState<ApiClient | null>(null);
  const [copied, setCopied] = useState("");
  const availableScopes = scopesQuery.data ?? [];
  const allScopesSelected = availableScopes.length > 0 && scopes.length === availableScopes.length;
  const copy = async (value: string, key: string) => {
    await navigator.clipboard.writeText(value);
    setCopied(key);
  };
  const create = useMutation({
    mutationFn: () => authApi.createApiClient({ name: name.trim(), scopes }),
    onSuccess: async ({ client, secret }) => {
      setCreated({ clientId: client.client_id, secret });
      setCreating(false);
      setName("");
      setScopes([]);
      await queryClient.invalidateQueries({ queryKey: ["api-clients"] });
    },
  });
  const revoke = useMutation({
    mutationFn: authApi.revokeApiClient,
    onSuccess: async () => {
      setRevokeTarget(null);
      await queryClient.invalidateQueries({ queryKey: ["api-clients"] });
    },
  });
  const rows = useMemo(() => (clientsQuery.data ?? []).filter((client) =>
    `${client.name} ${client.client_id} ${client.scopes.map((scope) => t(apiScopeLabelKey(scope))).join(" ")}`.toLowerCase().includes(search.toLowerCase()),
  ), [clientsQuery.data, search, t]);
  const columns = useMemo<ColumnDef<ApiClient>[]>(() => [
    { accessorKey: "name", header: t("apiClientName"), size: 210, minSize: 150 },
    {
      accessorKey: "client_id",
      header: t("clientId"),
      size: 210,
      minSize: 150,
      cell: ({ row }) => <span className="flex min-w-0 items-center gap-1">
        <code className="min-w-0 break-all text-xs">{row.original.client_id}</code>
        <button type="button" className="shrink-0 text-zinc-500 hover:text-zinc-900" aria-label={t("copyClientId")} title={t("copyClientId")} onClick={() => void copy(row.original.client_id, row.original.id)}>
          {copied === row.original.id ? <Check size={14} /> : <Copy size={14} />}
        </button>
      </span>,
    },
    {
      id: "scopes",
      accessorFn: (client) => client.scopes.join(", "),
      header: t("apiClientScopes"),
      size: 300,
      minSize: 200,
      cell: ({ row }) => availableScopes.length > 0
        && row.original.scopes.length === availableScopes.length
        && availableScopes.every((scope) => row.original.scopes.includes(scope))
        ? <Badge variant="secondary"><KeyRound size={11} aria-hidden="true" />{t("allPermissions")}</Badge>
        : <div className="flex flex-wrap gap-1">
          {row.original.scopes.map((scope) => <Badge key={scope} variant="secondary" className="max-w-full whitespace-normal leading-tight [overflow-wrap:anywhere]"><KeyRound size={11} aria-hidden="true" />{t(apiScopeLabelKey(scope))}</Badge>)}
        </div>,
    },
    { accessorKey: "active", header: t("status"), size: 120, minSize: 100, cell: ({ row }) => <Badge variant={row.original.active ? "success" : "muted"}>{row.original.active ? <CircleCheck size={12} aria-hidden="true" /> : <CircleX size={12} aria-hidden="true" />}{row.original.active ? t("active") : t("revoked")}</Badge> },
    {
      id: "last_used_at",
      accessorFn: (client) => client.last_used_at ?? "",
      header: t("lastUsed"),
      size: 190,
      minSize: 150,
      cell: ({ row }) => <span className="whitespace-nowrap text-xs">{row.original.last_used_at ? new Intl.DateTimeFormat(undefined, { dateStyle: "short", timeStyle: "short" }).format(new Date(row.original.last_used_at)) : t("neverUsed")}</span>,
    },
    {
      id: "actions",
      size: 64,
      minSize: 64,
      enableSorting: false,
      header: t("actions"),
      cell: ({ row }) => <Button
        type="button"
        variant="ghost"
        size="icon"
        aria-label={`${t("revokeApiClient")} ${row.original.name}`}
        title={t("revokeApiClient")}
        disabled={revoke.isPending || !row.original.active}
        onClick={() => setRevokeTarget(row.original)}
      >{row.original.active ? <Trash2 /> : <ShieldOff />}</Button>,
    },
  ], [availableScopes, copied, revoke.isPending, t]);
  const table = useReactTable({
    data: rows,
    columns,
    state: { sorting },
    onSortingChange: setSorting,
    initialState: { pagination: { pageSize: 10 } },
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getPaginationRowModel: getPaginationRowModel(),
  });
  useEffect(() => { table.setPageIndex(0); }, [search, table]);

  return <section className="grid gap-4">
    <section className="bo-card">
      <header className="bo-card-header bo-list-header">
        <div><h2>{t("apiUsers")}</h2><p>{t("apiClientsDescription")}</p></div>
        <div className="flex flex-wrap items-center gap-2">
          <label className="bo-search"><input type="search" value={search} onChange={(event) => setSearch(event.target.value)} placeholder={t("searchApiUsers")} /></label>
          <Button type="button" className="bo-button bo-button-primary" onClick={() => setCreating(true)}><Plus size={16} />{t("createApiClient")}</Button>
        </div>
      </header>
      {clientsQuery.isError
        ? <p className="p-4 text-sm text-rose-700" role="alert">{t("apiClientsLoadError")}</p>
        : <div className="bo-table-wrap bo-users-table-wrap"><DataTable table={table} tableClassName="bo-api-users-table" emptyMessage={clientsQuery.isPending ? t("loadingApiClients") : t("noApiClients")} /></div>}
    </section>
    {creating && <div className="fixed inset-0 z-50 grid place-items-center bg-zinc-950/50 p-4" role="presentation" onMouseDown={(event) => {
      if (event.target === event.currentTarget) setCreating(false);
    }}>
      <section className="w-full max-w-lg rounded-xl border border-zinc-200 bg-white p-6 shadow-2xl" role="dialog" aria-modal="true" aria-labelledby="api-client-dialog-title">
        <header className="mb-5 flex items-start justify-between gap-4">
          <div><h2 id="api-client-dialog-title" className="text-lg font-semibold">{t("createApiClient")}</h2><p className="mt-1 text-sm text-zinc-500">{t("apiClientCreateDescription")}</p></div>
          <button type="button" className="rounded-md p-1 text-zinc-500 hover:bg-zinc-100" aria-label={t("close")} onClick={() => setCreating(false)}><X size={18} /></button>
        </header>
        <div className="grid gap-4">
          <Input aria-label={t("apiClientName")} value={name} maxLength={100} onChange={(event) => setName(event.target.value)} placeholder={t("apiClientName")} />
          <div className="max-h-64 overflow-y-auto rounded-md border border-zinc-200 p-3">
            <p className="mb-3 text-sm font-medium">{t("apiClientScopes")}</p>
            <label className="mb-3 flex items-center gap-2 border-b border-zinc-200 pb-3 text-sm font-medium">
              <Checkbox
                checked={allScopesSelected}
                disabled={availableScopes.length === 0}
                onCheckedChange={(checked) => setScopes(checked ? availableScopes : [])}
              />
              {t("apiScopeSelectAll")}
            </label>
            <div className="grid gap-2 sm:grid-cols-2">
              {availableScopes.map((scope) => <label key={scope} className="flex min-w-0 items-center gap-2 text-sm">
                <Checkbox
                  checked={scopes.includes(scope)}
                  onCheckedChange={(checked) => setScopes((current) =>
                    checked ? [...current, scope] : current.filter((item) => item !== scope),
                  )}
                />
                <span>{t(apiScopeLabelKey(scope))}</span>
              </label>)}
            </div>
            {scopesQuery.isError && <p className="mt-3 text-sm text-rose-700" role="alert">{t("apiClientScopesLoadError")}</p>}
          </div>
          {create.isError && <p className="text-sm text-rose-700" role="alert">{t("apiClientCreateError")}</p>}
          <div className="flex justify-end gap-2 border-t border-zinc-200 pt-4">
            <Button type="button" variant="outline" onClick={() => setCreating(false)}>{t("cancel")}</Button>
            <Button type="button" disabled={create.isPending || !name.trim() || scopes.length === 0} onClick={() => create.mutate()}><Plus />{create.isPending ? t("creatingApiClient") : t("createApiClient")}</Button>
          </div>
        </div>
      </section>
    </div>}
    {created && <div className="fixed inset-0 z-50 grid place-items-center bg-zinc-950/50 p-4" role="presentation">
      <section className="w-full max-w-md rounded-xl border border-zinc-200 bg-white p-6 shadow-2xl" role="dialog" aria-modal="true" aria-labelledby="api-client-created-title">
        <header className="mb-5">
          <h2 id="api-client-created-title" className="flex items-center gap-2 text-lg font-semibold"><Check className="text-emerald-600" />{t("apiClientCreated")}</h2>
          <p className="mt-1 text-sm text-zinc-500">{t("apiClientSecretWarning")}</p>
        </header>
        <div className="grid gap-4">
          <div><p className="mb-1 text-xs font-medium text-zinc-500">{t("clientId")}</p><div className="flex min-w-0 items-center gap-2 rounded-md border bg-zinc-50 p-2 font-mono text-xs"><code className="min-w-0 break-all">{created.clientId}</code><button type="button" aria-label={t("copyClientId")} onClick={() => void copy(created.clientId, "created-client-id")}>{copied === "created-client-id" ? <Check size={15} /> : <Copy size={15} />}</button></div></div>
          <div><p className="mb-1 text-xs font-medium text-zinc-500">{t("clientSecret")}</p><div className="flex min-w-0 items-center gap-2 rounded-md border border-amber-300 bg-amber-50 p-2 font-mono text-xs"><code className="min-w-0 break-all">{created.secret}</code><button type="button" aria-label={t("copyClientSecret")} onClick={() => void copy(created.secret, "created-client-secret")}>{copied === "created-client-secret" ? <Check size={15} /> : <Copy size={15} />}</button></div></div>
          <div className="flex justify-end border-t border-zinc-200 pt-4"><Button type="button" onClick={() => { setCreated(null); setCopied(""); }}>{t("apiClientSecretSaved")}</Button></div>
        </div>
      </section>
    </div>}
    {revokeTarget && <div className="fixed inset-0 z-50 grid place-items-center bg-zinc-950/50 p-4" role="presentation">
      <section className="w-full max-w-md rounded-xl border border-zinc-200 bg-white p-6 shadow-2xl" role="alertdialog" aria-modal="true" aria-labelledby="api-client-revoke-title">
        <h2 id="api-client-revoke-title" className="text-lg font-semibold">{t("revokeApiClient")}</h2>
        <p className="mt-2 text-sm text-zinc-600">{t("confirmRevokeApiClient").replace("{name}", revokeTarget.name)}</p>
        {revoke.isError && <p className="mt-3 text-sm text-rose-700" role="alert">{t("apiClientRevokeError")}</p>}
        <div className="mt-6 flex justify-end gap-2">
          <Button type="button" variant="outline" disabled={revoke.isPending} onClick={() => setRevokeTarget(null)}>{t("cancel")}</Button>
          <Button type="button" variant="destructive" disabled={revoke.isPending} onClick={() => revoke.mutate(revokeTarget.id)}>{t("revokeApiClient")}</Button>
        </div>
      </section>
    </div>}
  </section>;
}

function apiScopeLabelKey(scope: string): MessageKey {
  const keys: Record<string, MessageKey> = {
    "workspace:read": "apiScopeWorkspaceRead",
    "categories:read": "apiScopeCategoriesRead",
    "categories:write": "apiScopeCategoriesWrite",
    "categories:archive": "apiScopeCategoriesArchive",
    "accounts:read": "apiScopeAccountsRead",
    "accounts:write": "apiScopeAccountsWrite",
    "accounts:archive": "apiScopeAccountsArchive",
    "transactions:read": "apiScopeTransactionsRead",
    "transactions:write": "apiScopeTransactionsWrite",
    "transactions:delete": "apiScopeTransactionsDelete",
    "allocations:read": "apiScopeAllocationsRead",
    "allocations:write": "apiScopeAllocationsWrite",
    "recurring:read": "apiScopeRecurringRead",
    "recurring:write": "apiScopeRecurringWrite",
    "recurring:process": "apiScopeRecurringProcess",
    "reports:read": "apiScopeReportsRead",
  };
  return keys[scope] ?? "apiClientScopes";
}
