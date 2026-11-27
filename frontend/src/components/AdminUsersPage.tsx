import { Check, CircleCheck, CircleX, EllipsisVertical, Eye, Pencil, Plus, Power, Search, ShieldCheck, Trash2, Users } from "lucide-react";
import { getCoreRowModel, getPaginationRowModel, getSortedRowModel, useReactTable, type ColumnDef, type SortingState } from "@tanstack/react-table";
import { useEffect, useMemo, useState, type FormEvent, type SyntheticEvent } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ACCOUNT_ROLE, type AccessPermission, type AccessRole, type Account, type UserActivityEvent, type UserCreateInput } from "../types";
import { useI18n, type MessageKey } from "../i18n";
import { authApi } from "../services/auth-api";
import { DataTable } from "./DataTable";
import { ApiClientsPanel } from "./ApiClientsPanel";
import { Button } from "./ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "./ui/card";
import { Input } from "./ui/input";
import { Label } from "./ui/label";
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from "./ui/dropdown-menu";
import { Badge } from "./ui/badge";
import { useParams } from "react-router-dom";

interface AdminUsersPageProps {
  mode: "list" | "create" | "view" | "edit";
  accessSection: "users" | "roles" | "permissions";
  onAccessSectionChange: (section: "users" | "roles" | "permissions") => void;
  accountId: string;
  permissions: string[];
  users: Account[];
  allUsers: Account[];
  search: string;
  onSearchChange: (search: string) => void;
  form: UserCreateInput;
  onFormChange: (form: UserCreateInput) => void;
  error: string;
  loading: boolean;
  creating: boolean;
  updatingUser: boolean;
  onCreate: (event: FormEvent<HTMLFormElement>) => void;
  onToggleActive: (user: Account) => void;
  onUpdateUser: (user: Account, input: { display_name: string; email: string }) => Promise<void>;
  savingUser: boolean;
  onNavigateCreate: () => void;
  onNavigateList: () => void;
  onNavigateUser: (userId: string, mode: "view" | "edit") => void;
}

export function AdminUsersPage(props: AdminUsersPageProps) {
  const { userId } = useParams<{ userId: string }>();
  const { language, t } = useI18n();
  const locale = language === "es" ? "es-ES" : "en-US";
  const [status, setStatus] = useState<"all" | "active" | "inactive">("all");
  const [sorting, setSorting] = useState<SortingState>([]);
  const [editName, setEditName] = useState("");
  const [editEmail, setEditEmail] = useState("");
  const [editError, setEditError] = useState("");
  const [accessTab, setAccessTab] = useState(props.accessSection);
  useEffect(() => setAccessTab(props.accessSection), [props.accessSection]);
  function changeAccessTab(section: "users" | "roles" | "permissions") {
    setAccessTab(section);
    props.onAccessSectionChange(section);
  }
  const [usersTab, setUsersTab] = useState<"users" | "api-clients">("users");
  const routedUser = props.allUsers.find((user) => user.id === userId) ?? null;
  const rows = useMemo(() => props.users.filter((user) =>
    status === "all" || user.active === (status === "active"),
  ), [props.users, status]);
  const activeCount = props.allUsers.filter((user) => user.active).length;
  const columns = useMemo<ColumnDef<Account>[]>(() => [
    {
      id: "user",
      accessorFn: (user) => `${user.display_name} ${user.email}`,
      header: t("user"),
      cell: ({ row }) => <div className="flex min-w-0 items-center gap-3">
        <UserAvatar user={row.original} />
        <span className="min-w-0">
          <strong>{row.original.display_name}</strong>
          <small className="block">{row.original.email}</small>
        </span>
      </div>,
    },
    {
      accessorKey: "role",
      header: t("role"),
      cell: ({ row }) => <Badge variant="outline"><ShieldCheck size={12} aria-hidden="true" />{row.original.roles.length ? row.original.roles.join(", ") : (row.original.role === ACCOUNT_ROLE.ADMIN ? t("administrator") : t("user"))}</Badge>,
    },
    {
      accessorKey: "active",
      header: t("status"),
      cell: ({ row }) => <Badge variant={row.original.active ? "success" : "muted"}>{row.original.active ? <CircleCheck size={12} aria-hidden="true" /> : <CircleX size={12} aria-hidden="true" />}{t(row.original.active ? "active" : "inactive")}</Badge>,
    },
    {
      accessorKey: "created_at",
      header: t("joined"),
      cell: ({ row }) => new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(new Date(row.original.created_at)),
    },
    {
      id: "actions",
      enableSorting: false,
      header: () => <span className="sr-only">{t("actions")}</span>,
      cell: ({ row }) => {
        const user = row.original;
        const isSelf = user.id === props.accountId;
        const isLastActiveAdmin = user.active && user.role === ACCOUNT_ROLE.ADMIN &&
          props.allUsers.filter((item) => item.role === ACCOUNT_ROLE.ADMIN && item.active).length === 1;
        const cannotDeactivate = user.active && (isSelf || isLastActiveAdmin);
        const restriction = isSelf ? t("cannotDeactivateSelf") : isLastActiveAdmin ? t("cannotDeactivateLastAdmin") : "";
        return (
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button type="button" variant="ghost" size="icon" className="size-8" aria-label={`${t("actions")} · ${user.display_name}`}>
                <EllipsisVertical />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
               <DropdownMenuItem onSelect={() => props.onNavigateUser(user.id, "view")}>
                 <Eye />{t("view")}
               </DropdownMenuItem>
               {props.permissions.includes("users:write") && <>
                 <DropdownMenuItem onSelect={() => props.onNavigateUser(user.id, "edit")}>
                   <Pencil />{t("edit")}
                </DropdownMenuItem>
                <DropdownMenuItem className={restriction ? "items-start" : undefined} disabled={props.updatingUser || cannotDeactivate} onSelect={() => props.onToggleActive(user)}>
                  <Power />
                  <span className="grid gap-0.5">
                    <span>{t(user.active ? "deactivate" : "activate")}</span>
                    {restriction && <span className="text-xs text-zinc-500">{restriction}</span>}
                  </span>
                </DropdownMenuItem>
              </>}
            </DropdownMenuContent>
          </DropdownMenu>
        );
      },
    },
  ], [locale, props.accountId, props.allUsers, props.onToggleActive, props.updatingUser, t]);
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
  useEffect(() => { table.setPageIndex(0); }, [props.search, status, table]);
  useEffect(() => {
    if (props.mode !== "edit" || !routedUser) return;
    setEditName(routedUser.display_name);
    setEditEmail(routedUser.email);
    setEditError("");
  }, [props.mode, routedUser]);

  async function submitUserUpdate(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!routedUser) return;
    setEditError("");
    try {
      await props.onUpdateUser(routedUser, { display_name: editName, email: editEmail });
      props.onNavigateList();
    } catch {
      setEditError(props.error || t("userUpdateError"));
    }
  }

  if (props.mode === "create") return (
    <section className="mx-auto grid w-full max-w-3xl gap-5">
      <header className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <p className="text-xs font-semibold uppercase tracking-wide text-emerald-700">{t("usersEyebrow")}</p>
          <h1 className="mt-1 text-2xl font-semibold tracking-tight">{t("createUser")}</h1>
          <p className="mt-1 text-sm text-zinc-500">{t("passwordRequirement")}</p>
        </div>
        <Button type="button" variant="outline" onClick={props.onNavigateList} disabled={props.creating}>{t("back")}</Button>
      </header>
      <Card>
        <form onSubmit={props.onCreate}>
          <CardContent className="grid gap-5 pt-6 sm:grid-cols-2">
            <div className="grid content-start gap-2">
              <Label htmlFor="new-user-name">{t("fullName")}</Label>
              <Input id="new-user-name" required maxLength={120} value={props.form.display_name} onChange={(event) => props.onFormChange({ ...props.form, display_name: event.target.value })} />
            </div>
            <div className="grid content-start gap-2">
              <Label htmlFor="new-user-email">{t("email")}</Label>
              <Input id="new-user-email" required type="email" value={props.form.email} onChange={(event) => props.onFormChange({ ...props.form, email: event.target.value })} />
            </div>
            <div className="grid content-start gap-2 sm:col-span-2">
              <Label htmlFor="new-user-password">{t("password")}</Label>
              <Input id="new-user-password" required minLength={12} type="password" autoComplete="new-password" value={props.form.password} onChange={(event) => props.onFormChange({ ...props.form, password: event.target.value })} />
            </div>
            {props.error && <div className="rounded-md border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700 sm:col-span-2" role="alert">{props.error}</div>}
            <div className="flex justify-end gap-2 border-t border-zinc-200 pt-4 sm:col-span-2">
              <Button type="button" variant="outline" onClick={props.onNavigateList} disabled={props.creating}>{t("cancel")}</Button>
              <Button type="submit" disabled={props.creating}><Check />{props.creating ? t("saving") : t("createAccount")}</Button>
            </div>
          </CardContent>
        </form>
      </Card>
    </section>
  );

  if (props.mode === "edit") {
    if (!routedUser) return <p role={props.loading ? undefined : "alert"} className="bo-form-error">{t(props.loading ? "loadingUsers" : "userNotFound")}</p>;
    return (
    <section className="mx-auto grid w-full max-w-3xl gap-5">
      <header className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <p className="text-xs font-semibold uppercase tracking-wide text-emerald-700">{t("usersEyebrow")}</p>
          <h1 className="mt-1 text-2xl font-semibold tracking-tight">{t("editUserTitle")}</h1>
          <p className="mt-1 text-sm text-zinc-500">{t("editUserDescription")}</p>
        </div>
         <Button type="button" variant="outline" onClick={props.onNavigateList} disabled={props.savingUser}>{t("back")}</Button>
      </header>
      <Card>
        <CardHeader>
          <CardTitle>{routedUser.display_name}</CardTitle>
          <CardDescription>{routedUser.email}</CardDescription>
        </CardHeader>
        <form onSubmit={(event) => void submitUserUpdate(event)}>
          <CardContent className="grid gap-5 pt-0 sm:grid-cols-2">
            <div className="grid content-start gap-2">
              <Label htmlFor="edit-user-name">{t("fullName")}</Label>
              <Input id="edit-user-name" required maxLength={120} value={editName} onChange={(event) => setEditName(event.target.value)} />
            </div>
            <div className="grid content-start gap-2">
              <Label htmlFor="edit-user-email">{t("email")}</Label>
              <Input id="edit-user-email" required type="email" value={editEmail} onChange={(event) => setEditEmail(event.target.value)} />
            </div>
            {(editError || props.error) && <p className="text-sm text-rose-700 sm:col-span-2" role="alert">{editError || props.error}</p>}
            <div className="flex justify-end gap-2 border-t border-zinc-200 pt-4 sm:col-span-2">
              <Button type="button" variant="outline" onClick={props.onNavigateList} disabled={props.savingUser}>{t("cancel")}</Button>
              <Button type="submit" disabled={props.savingUser}><Check />{props.savingUser ? t("saving") : t("save")}</Button>
            </div>
          </CardContent>
        </form>
      </Card>
    </section>
    );
  }

  if (props.mode === "view") {
    if (!routedUser) return <p role={props.loading ? undefined : "alert"} className="bo-form-error">{t(props.loading ? "loadingUsers" : "userNotFound")}</p>;
    return <UserDetailPanel
      user={routedUser}
      canManage={props.permissions.includes("users:write")}
      canAssignRoles={props.permissions.includes("users:write") && routedUser.id !== props.accountId}
      onBack={props.onNavigateList}
      onEdit={() => props.onNavigateUser(routedUser.id, "edit")}
    />;
  }

  if (accessTab === "roles") return <>
    <AccessControlTabs value={accessTab} permissions={props.permissions} onChange={changeAccessTab} />
    <RolesPanel canManage={props.permissions.includes("roles:write")} />
  </>;
  if (accessTab === "permissions") return <>
    <AccessControlTabs value={accessTab} permissions={props.permissions} onChange={changeAccessTab} />
    <PermissionsPanel />
  </>;
  return <>
     <div className="bo-page-heading"><div><span>{t("usersEyebrow")}</span><h1>{t("users")}</h1><p>{t("usersDescription")}</p></div>{usersTab === "users" && props.permissions.includes("users:write") && <Button type="button" className="bo-button bo-button-primary" onClick={props.onNavigateCreate}><Plus size={16} />{t("createUser")}</Button>}</div>
     <AccessControlTabs value={accessTab} permissions={props.permissions} onChange={changeAccessTab} />
    <div className="bo-stats-grid bo-stats-compact">
      <AdminMetric title={t("accountsRegistered")} value={props.allUsers.length} detail={t("accountsCount")} icon={Users} />
      <AdminMetric title={t("activeUsers")} value={activeCount} detail={t("accessEnabled")} icon={Users} />
      <AdminMetric title={t("inactive")} value={props.allUsers.length - activeCount} detail={t("usersDescription")} icon={Users} />
    </div>
    <div className="bo-tabs" role="tablist" aria-label={t("usersApiTabs")}>
      {(["users", "api-clients"] as const).map((tab) => <button
        key={tab}
        type="button"
        role="tab"
        aria-selected={usersTab === tab}
        className={usersTab === tab ? "is-active" : ""}
        onClick={() => setUsersTab(tab)}
      >{t(tab === "users" ? "users" : "apiUsers")}</button>)}
    </div>
    {usersTab === "api-clients" && <ApiClientsPanel />}
    {usersTab === "users" && <>
     {props.error && <p className="bo-form-error" role="alert">{props.error}</p>}
    <section className="bo-card">
      <header className="bo-card-header bo-list-header"><div><h2>{t("accounts")}</h2><p>{t("manageAccounts")}</p></div><label className="bo-search"><Search size={15} /><input type="search" value={props.search} onChange={(event) => props.onSearchChange(event.target.value)} placeholder={t("searchUser")} /></label></header>
      <div className="bo-tabs">{(["all", "active", "inactive"] as const).map((value) => <button key={value} type="button" className={status === value ? "is-active" : ""} onClick={() => setStatus(value)}>{value === "all" ? t("users") : value === "active" ? t("active") : t("inactive")} <span>{value === "all" ? props.allUsers.length : props.allUsers.filter((user) => user.active === (value === "active")).length}</span></button>)}</div>
      <div className="bo-table-wrap bo-users-table-wrap"><DataTable table={table} tableClassName="bo-users-table" emptyMessage={props.loading ? t("loadingUsers") : t("noUsersMatch")} /></div>
    </section>
    </>}
  </>;
}

function UserAvatar({ user }: { user: Account }) {
  const [failed, setFailed] = useState(false);
  const initials = user.display_name.trim().split(/\s+/).slice(0, 2)
    .map((part) => part[0]?.toLocaleUpperCase() ?? "").join("");
  const onError = (event: SyntheticEvent<HTMLImageElement>) => {
    event.currentTarget.removeAttribute("src");
    setFailed(true);
  };

  return (
    <span
      className="grid size-9 shrink-0 place-items-center overflow-hidden rounded-full border border-zinc-200 bg-zinc-100 text-xs font-semibold text-zinc-600"
      aria-hidden="true"
    >
      {!failed && (
        <img
          src={`/api/v1/admin/users/${encodeURIComponent(user.id)}/avatar`}
          alt=""
          loading="lazy"
          className="size-full object-cover"
          onError={onError}
        />
      )}
      {failed && initials}
    </span>
  );
}

function AccessControlTabs({
  value,
  permissions,
  onChange,
}: {
  value: "users" | "roles" | "permissions";
  permissions: string[];
  onChange: (value: "users" | "roles" | "permissions") => void;
}) {
  const { t } = useI18n();
  const tabs = [
    ...(permissions.some((permission) => permission.startsWith("users:")) ? [["users", t("users")] as const] : []),
    ...(permissions.some((permission) => permission.startsWith("roles:")) ? [["roles", t("roles")] as const, ["permissions", t("permissions")] as const] : []),
  ];
  return (
    <div className="bo-tabs" role="tablist" aria-label={t("accessControl")}>
      {tabs.map(([tab, label]) => (
        <button
          key={tab}
          type="button"
          role="tab"
          aria-selected={value === tab}
          className={value === tab ? "is-active" : ""}
          onClick={() => onChange(tab)}
        >
          {label}
        </button>
      ))}
    </div>
  );
}

function RolesPanel({ canManage }: { canManage: boolean }) {
  const { t } = useI18n();
  const queryClient = useQueryClient();
  const rolesQuery = useQuery({ queryKey: ["access-roles"], queryFn: authApi.roles });
  const permissionsQuery = useQuery({ queryKey: ["access-permissions"], queryFn: authApi.permissions });
  const [editingRole, setEditingRole] = useState<AccessRole | null>(null);
  const [creating, setCreating] = useState(false);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [selectedPermissions, setSelectedPermissions] = useState<string[]>([]);
  const [error, setError] = useState("");
  const [search, setSearch] = useState("");
  const [sorting, setSorting] = useState<SortingState>([]);
  const saveRole = useMutation({
    mutationFn: () => editingRole
      ? authApi.updateRole(editingRole.id, { description, permissions: selectedPermissions })
      : authApi.createRole({ name, description, permissions: selectedPermissions }),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: ["access-roles"] });
      setEditingRole(null);
      setCreating(false);
      setError("");
    },
    onError: () => setError(t("roleSaveError")),
  });
  const deleteRole = useMutation({
    mutationFn: authApi.deleteRole,
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["access-roles"] }),
    onError: () => setError(t("roleDeleteError")),
  });
  const beginCreate = () => {
    setEditingRole(null);
    setCreating(true);
    setName("");
    setDescription("");
    setSelectedPermissions([]);
    setError("");
  };
  const beginEdit = (role: AccessRole) => {
    setEditingRole(role);
    setCreating(false);
    setName(role.name);
    setDescription(role.description);
    setSelectedPermissions(role.permissions);
    setError("");
  };
  const permissionsByGroup = (permissionsQuery.data ?? []).reduce<Record<string, AccessPermission[]>>((groups, permission) => {
    (groups[permission.group_name] ??= []).push(permission);
    return groups;
  }, {});
  const filteredRoles = useMemo(() => (rolesQuery.data ?? []).filter((role) =>
    `${role.name} ${role.description} ${role.permissions.map((permission) => t(permissionLabelKey(permission))).join(" ")}`.toLowerCase().includes(search.toLowerCase()),
  ), [rolesQuery.data, search, t]);
  const columns = useMemo<ColumnDef<AccessRole>[]>(() => [
    {
      accessorKey: "name",
      header: t("role"),
      cell: ({ row }) => <div className="grid gap-1">
        <strong>{row.original.name}</strong>
        <small className="text-zinc-500">{roleDescription(row.original, t)}</small>
        {row.original.system && <small className="text-emerald-700">{t("systemRole")}</small>}
      </div>,
    },
    {
      id: "permissions",
      accessorFn: (role) => role.permissions.map((permission) => t(permissionLabelKey(permission))).join(", "),
      header: t("permissions"),
      cell: ({ row }) => row.original.permissions.length
        ? <div className="flex flex-wrap gap-1">{row.original.permissions.map((permission) => <Badge key={permission} variant="secondary">{t(permissionLabelKey(permission))}</Badge>)}</div>
        : "—",
    },
    { accessorKey: "user_count", header: t("usersCount") },
    {
      id: "actions",
      enableSorting: false,
      header: () => <span className="sr-only">{t("actions")}</span>,
      cell: ({ row }) => canManage && !row.original.system ? <div className="flex justify-end gap-1">
        <Button type="button" variant="ghost" size="icon" aria-label={`${t("edit")} ${row.original.name}`} onClick={() => beginEdit(row.original)}><Pencil /></Button>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          aria-label={`${t("delete")} ${row.original.name}`}
          title={row.original.user_count > 0 ? t("roleInUse") : t("delete")}
          disabled={row.original.user_count > 0 || deleteRole.isPending}
          onClick={() => {
            if (window.confirm(t("confirmDeleteRole").replace("{name}", row.original.name))) deleteRole.mutate(row.original.id);
          }}
        ><Trash2 /></Button>
      </div> : null,
    },
  ], [canManage, deleteRole, t]);
  const table = useReactTable({
    data: filteredRoles,
    columns,
    state: { sorting },
    onSortingChange: setSorting,
    initialState: { pagination: { pageSize: 10 } },
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getPaginationRowModel: getPaginationRowModel(),
  });
  useEffect(() => { table.setPageIndex(0); }, [search, table]);
  const formOpen = creating || editingRole !== null;

  return (
    <section className="grid gap-4">
      <header className="bo-page-heading bo-list-header">
        <div><span>{t("usersEyebrow")}</span><h1>{t("roles")}</h1><p>{t("rolesDescription")}</p></div>
        {canManage && <Button type="button" className="bo-button bo-button-primary" onClick={beginCreate}><Plus size={16} />{t("createRole")}</Button>}
      </header>
      {formOpen && <Card>
        <CardHeader><CardTitle>{creating ? t("createRole") : t("editRole")}</CardTitle><CardDescription>{t("rolePermissionsDescription")}</CardDescription></CardHeader>
        <CardContent>
          <form className="grid gap-4" onSubmit={(event) => { event.preventDefault(); setError(""); saveRole.mutate(); }}>
            {creating && <div className="grid gap-2">
              <Label htmlFor="access-role-name">{t("roleName")}</Label>
              <Input id="access-role-name" required maxLength={60} pattern="[A-Za-z0-9_-]+" value={name} onChange={(event) => setName(event.target.value)} />
            </div>}
            <div className="grid gap-2">
              <Label htmlFor="access-role-description">{t("description")}</Label>
              <Input id="access-role-description" maxLength={250} value={description} onChange={(event) => setDescription(event.target.value)} />
            </div>
            <fieldset className="grid gap-3">
              <legend className="text-sm font-medium">{t("permissions")}</legend>
              {Object.entries(permissionsByGroup).map(([group, permissions]) => (
                <div key={group} className="grid gap-2 rounded-md border border-zinc-200 p-3">
                  <h3 className="text-sm font-semibold">{t(group === "users" ? "users" : "roles")}</h3>
                  {permissions.map((permission) => (
                    <label key={permission.name} className="flex items-start gap-2 text-sm">
                      <input
                        type="checkbox"
                        checked={selectedPermissions.includes(permission.name)}
                        onChange={(event) => setSelectedPermissions((current) =>
                          event.target.checked
                            ? [...current, permission.name]
                            : current.filter((item) => item !== permission.name),
                        )}
                      />
                      <span><strong className="font-medium">{t(permissionLabelKey(permission.name))}</strong><small className="block text-zinc-500">{permission.name}</small></span>
                    </label>
                  ))}
                </div>
              ))}
            </fieldset>
            {error && <p className="text-sm text-rose-700" role="alert">{error}</p>}
            <div className="flex justify-end gap-2">
              <Button type="button" variant="outline" disabled={saveRole.isPending} onClick={() => { setCreating(false); setEditingRole(null); }}>{t("cancel")}</Button>
              <Button type="submit" disabled={saveRole.isPending || permissionsQuery.isPending}><Check />{saveRole.isPending ? t("saving") : t("save")}</Button>
            </div>
          </form>
        </CardContent>
      </Card>}
      {error && !formOpen && <p className="text-sm text-rose-700" role="alert">{error}</p>}
      <section className="bo-card">
        <header className="bo-card-header bo-list-header bo-access-toolbar">
          <label className="bo-search"><Search size={15} /><input type="search" value={search} onChange={(event) => setSearch(event.target.value)} placeholder={t("searchRoles")} /></label>
        </header>
        {rolesQuery.isError
          ? <p className="p-4 text-sm text-rose-700" role="alert">{t("rolesLoadError")}</p>
          : <div className="bo-table-wrap"><DataTable table={table} emptyMessage={rolesQuery.isPending ? t("loadingRoles") : t("noRoles")} /></div>}
      </section>
    </section>
  );
}

function PermissionsPanel() {
  const { t } = useI18n();
  const permissionsQuery = useQuery({ queryKey: ["access-permissions"], queryFn: authApi.permissions });
  const [search, setSearch] = useState("");
  const [sorting, setSorting] = useState<SortingState>([]);
  const filteredPermissions = useMemo(() => (permissionsQuery.data ?? []).filter((permission) =>
    `${permission.name} ${permission.group_name} ${t(permissionLabelKey(permission.name))}`.toLowerCase().includes(search.toLowerCase()),
  ), [permissionsQuery.data, search, t]);
  const columns = useMemo<ColumnDef<AccessPermission>[]>(() => [
    {
      accessorKey: "name",
      header: t("permissions"),
      cell: ({ row }) => <div className="grid gap-1">
        <strong>{t(permissionLabelKey(row.original.name))}</strong>
        <code className="text-xs text-zinc-500">{row.original.name}</code>
      </div>,
    },
    {
      accessorKey: "group_name",
      header: t("permissionGroup"),
      cell: ({ row }) => t(row.original.group_name === "users" ? "users" : "roles"),
    },
  ], [t]);
  const table = useReactTable({
    data: filteredPermissions,
    columns,
    state: { sorting },
    onSortingChange: setSorting,
    initialState: { pagination: { pageSize: 10 } },
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getPaginationRowModel: getPaginationRowModel(),
  });
  useEffect(() => { table.setPageIndex(0); }, [search, table]);
  return (
    <section className="grid gap-4">
      <header className="bo-page-heading bo-list-header">
        <div><span>{t("usersEyebrow")}</span><h1>{t("permissions")}</h1><p>{t("permissionsDescription")}</p></div>
      </header>
      <section className="bo-card">
        <header className="bo-card-header bo-list-header bo-access-toolbar">
          <label className="bo-search"><Search size={15} /><input type="search" value={search} onChange={(event) => setSearch(event.target.value)} placeholder={t("searchPermissions")} /></label>
        </header>
        {permissionsQuery.isError
          ? <p className="p-4 text-sm text-rose-700" role="alert">{t("permissionsLoadError")}</p>
          : <div className="bo-table-wrap"><DataTable table={table} emptyMessage={permissionsQuery.isPending ? t("loadingPermissions") : t("noPermissions")} /></div>}
      </section>
    </section>
  );
}

function UserDetailPanel({ user, canManage, canAssignRoles, onBack, onEdit }: { user: Account; canManage: boolean; canAssignRoles: boolean; onBack: () => void; onEdit: () => void }) {
  const { language, t } = useI18n();
  const locale = language === "es" ? "es-ES" : "en-US";
  const queryClient = useQueryClient();
  const rolesQuery = useQuery({ queryKey: ["access-roles"], queryFn: authApi.roles });
  const userRolesQuery = useQuery({ queryKey: ["user-roles", user.id], queryFn: () => authApi.userRoles(user.id) });
  const [detailTab, setDetailTab] = useState<"profile" | "activity">("profile");
  const [activityPage, setActivityPage] = useState(1);
  const activityQuery = useQuery({
    queryKey: ["user-activity", user.id, activityPage],
    queryFn: () => authApi.userActivity(user.id, activityPage),
    enabled: detailTab === "activity",
  });
  const activityColumns = useMemo<ColumnDef<UserActivityEvent>[]>(() => [
    { accessorKey: "created_at", header: t("activityDate"), cell: ({ row }) => new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }).format(new Date(row.original.created_at)) },
    { accessorKey: "event_type", header: t("activityEvent"), cell: ({ row }) => <Badge variant={activityEventVariant(row.original.event_type)}>{t(activityEventLabel(row.original.event_type))}</Badge> },
    { id: "actor", header: t("activityActor"), accessorFn: (event) => event.actor_display_name || event.actor_email || t("systemActor") },
    { id: "details", header: t("activityDetails"), cell: ({ row }) => activityDetails(row.original, t) },
  ], [locale, t]);
  const activityTable = useReactTable({
    data: activityQuery.data?.items ?? [],
    columns: activityColumns,
    getCoreRowModel: getCoreRowModel(),
  });
  const [selectedRoleIds, setSelectedRoleIds] = useState<string[]>([]);
  const [error, setError] = useState("");
  useEffect(() => {
    if (userRolesQuery.data) setSelectedRoleIds(userRolesQuery.data.map((role) => role.id));
  }, [userRolesQuery.data]);
  const save = useMutation({
    mutationFn: () => authApi.setUserRoles(user.id, selectedRoleIds),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: ["user-roles", user.id] }),
        queryClient.invalidateQueries({ queryKey: ["admin-users"] }),
        queryClient.invalidateQueries({ queryKey: ["access-roles"] }),
      ]);
      setError("");
    },
    onError: () => setError(t("userRolesSaveError")),
  });
  return (
    <section className="mx-auto grid w-full max-w-4xl gap-5">
      <header className="bo-page-heading">
        <div><span>{t("usersEyebrow")}</span><h1>{user.display_name}</h1><p>{user.email}</p></div>
        <div className="flex gap-2">
          <Button type="button" variant="outline" onClick={onBack}>{t("back")}</Button>
          {canManage && <Button type="button" onClick={onEdit}><Pencil />{t("edit")}</Button>}
        </div>
      </header>
      <div className="bo-tabs" role="tablist" aria-label={t("userDetailTabs")}>
        {(["profile", "activity"] as const).map((tab) => <button key={tab} type="button" role="tab" aria-selected={detailTab === tab} className={detailTab === tab ? "is-active" : ""} onClick={() => setDetailTab(tab)}>{t(tab === "profile" ? "userProfile" : "audit")}</button>)}
      </div>
      {detailTab === "activity" ? <section className="bo-card">
        <header className="bo-card-header"><div><h2>{t("userActivity")}</h2><p>{t("userActivityDescription")}</p></div></header>
        {activityQuery.isError ? <p className="p-4 text-sm text-rose-700" role="alert">{t("activityLoadError")}</p> : <div className="bo-table-wrap"><DataTable table={activityTable} emptyMessage={activityQuery.isPending ? t("loading") : t("noUserActivity")} /></div>}
        {!!activityQuery.data?.total && <div className="flex items-center justify-between px-4 pb-4 text-sm">
          <span>{t("page")} {activityPage} {t("of")} {Math.max(1, Math.ceil(activityQuery.data.total / activityQuery.data.page_size))}</span>
          <div className="flex gap-2"><Button type="button" variant="outline" disabled={activityPage <= 1} onClick={() => setActivityPage((page) => page - 1)}>{t("previousPage")}</Button><Button type="button" variant="outline" disabled={activityPage * activityQuery.data.page_size >= activityQuery.data.total} onClick={() => setActivityPage((page) => page + 1)}>{t("nextPage")}</Button></div>
        </div>}
      </section> : <>
      <Card>
        <CardHeader><CardTitle>{t("userProfile")}</CardTitle></CardHeader>
        <CardContent className="flex flex-wrap items-center gap-4">
          <UserAvatar user={user} />
          <div className="grid gap-1"><strong>{user.display_name}</strong><span className="text-sm text-zinc-500">{user.email}</span></div>
          <Badge variant={user.active ? "success" : "muted"}>{user.active ? <CircleCheck size={12} aria-hidden="true" /> : <CircleX size={12} aria-hidden="true" />}{t(user.active ? "active" : "inactive")}</Badge>
          <span className="text-sm text-zinc-500">{t(user.role === ACCOUNT_ROLE.ADMIN ? "administrator" : "user")}</span>
          <span className="text-sm text-zinc-500">{new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(new Date(user.created_at))}</span>
        </CardContent>
      </Card>
      <Card>
        <CardHeader><CardTitle>{t("assignedRoles")}</CardTitle><CardDescription>{t("assignedRolesDescription")}</CardDescription></CardHeader>
        <CardContent className="grid gap-3">
          {rolesQuery.data?.map((role) => <label key={role.id} className="flex items-start gap-3 rounded-md border border-zinc-200 p-3">
            {canAssignRoles && <input type="checkbox" checked={selectedRoleIds.includes(role.id)} onChange={(event) => setSelectedRoleIds((current) =>
              event.target.checked ? [...current, role.id] : current.filter((id) => id !== role.id),
            )} />}
            <span className="grid gap-1"><strong>{role.name}</strong><small className="text-zinc-500">{roleDescription(role, t)}</small><small className="text-xs text-zinc-500">{role.permissions.map((permission) => t(permissionLabelKey(permission))).join(", ") || "—"}</small></span>
          </label>)}
          {canManage && !canAssignRoles && <p className="text-sm text-zinc-500">{t("cannotChangeOwnRoles")}</p>}
          {error && <p className="text-sm text-rose-700" role="alert">{error}</p>}
          {canAssignRoles && <div className="flex justify-end"><Button type="button" disabled={save.isPending || selectedRoleIds.length === 0} onClick={() => save.mutate()}><Check />{save.isPending ? t("saving") : t("saveRoles")}</Button></div>}
        </CardContent>
      </Card>
      </>}
    </section>
  );
}

function activityEventLabel(event: string): MessageKey {
  const labels: Record<string, MessageKey> = {
    user_created: "activityUserCreated", user_profile_updated: "activityProfileUpdated",
    user_activated: "activityUserActivated", user_deactivated: "activityUserDeactivated",
    session_started: "activitySessionStarted", session_ended: "activitySessionEnded",
    sessions_revoked: "activitySessionsRevoked", password_changed: "activityPasswordChanged",
    roles_changed: "activityRolesChanged", role_permissions_changed: "activityRolePermissionsChanged",
  };
  return labels[event] ?? "activityUnknown";
}

function activityEventVariant(event: string): "success" | "warning" | "destructive" | "outline" | "secondary" {
  switch (event) {
    case "session_started":
    case "user_activated":
    case "user_created":
      return "success";
    case "session_ended":
    case "password_changed":
      return "warning";
    case "user_deactivated":
    case "sessions_revoked":
      return "destructive";
    case "roles_changed":
    case "role_permissions_changed":
      return "outline";
    case "user_profile_updated":
    default:
      return "secondary";
  }
}

function activityDetails(event: UserActivityEvent, t: (key: MessageKey) => string): string {
  if (event.event_type === "sessions_revoked" && typeof event.details.count === "number") {
    return `${t("activityRevokedCount")}: ${event.details.count}`;
  }
  if (event.event_type === "user_profile_updated" && Array.isArray(event.details.changed_fields)) {
    return (event.details.changed_fields as string[]).join(", ");
  }
  return "—";
}

function permissionLabelKey(permission: string): MessageKey {
  const labels: Record<string, MessageKey> = {
    "users:read": "permissionUsersRead",
    "users:write": "permissionUsersWrite",
    "roles:read": "permissionRolesRead",
    "roles:write": "permissionRolesWrite",
  };
  return labels[permission] ?? "permissions";
}

function roleDescription(role: AccessRole, t: (key: MessageKey) => string): string {
  if (!role.description) return t("noRoleDescription");
  if (role.system && role.name === "ADMIN") return t("adminSystemRoleDescription");
  if (role.system && role.name === "USER") return t("userSystemRoleDescription");
  return role.description;
}

function AdminMetric({ title, value, detail, icon: Icon }: { title: string; value: number; detail: string; icon: typeof Users }) {
  return <article className="bo-metric"><div className="bo-metric-top"><span><Icon size={15} />{title}</span><span className="bo-metric-info" aria-hidden="true">i</span></div><div className="bo-metric-bottom"><div><strong>{value.toLocaleString()}</strong><small>{detail}</small></div><svg viewBox="0 0 100 36" aria-hidden="true"><path d="M 0 25 L 18 19 L 36 22 L 54 12 L 72 17 L 100 6" fill="none" stroke="#168166" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" /></svg></div></article>;
}
