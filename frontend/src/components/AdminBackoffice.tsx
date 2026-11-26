import { Activity, ArrowLeftRight, ArrowRight, CalendarDays, Check, ChevronUp, Languages, LayoutDashboard, LogOut, Moon, Search, Settings, Sun, UserRound, Users, Wallet } from "lucide-react";
import { useQuery } from "@tanstack/react-query";
import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState, type MouseEvent, type ReactNode } from "react";
import { ACCOUNT_ROLE, type Account, type MonthOverview } from "../types";
import { useI18n } from "../i18n";
import { authApi } from "../services/auth-api";
import { financeApi } from "../services/finance-api";
import { LanguageSwitcher } from "./LanguageSwitcher";
import { SidebarToggle, usePersistentSidebar } from "./SidebarControls";
import { AdminSettingsPage } from "./AdminSettingsPage";
import { NotificationCenterProvider, NotificationTrigger } from "./NotificationCenter";

const DeferredFinancialSummary = lazy(() => import("./DeferredFinancialSummary").then((module) => ({ default: module.DeferredFinancialSummary })));

export type AdminPage = "dashboard" | "users" | "roles" | "permissions" | "settings" | "budgets" | "movements" | "accounts" | "reports";
type GlobalSearchResult =
  | { id: string; kind: "user"; title: string; subtitle: string; user: Account }
  | { id: AdminPage; kind: "page"; title: string; subtitle: string };

interface AdminBackofficeProps {
  account: Account;
  users: Account[];
  page: AdminPage;
  onPageChange: (page: AdminPage) => void;
  onSearchUsers: (query: string) => void;
  onLogout: () => void;
  children: ReactNode;
}

export function AdminBackoffice({ account, users, page, onPageChange, onSearchUsers, onLogout, children }: AdminBackofficeProps) {
  const { t } = useI18n();
  const { collapsed, toggle } = usePersistentSidebar("budgets-admin-sidebar-collapsed");
  const [theme, setTheme] = useState<"light" | "dark" | "system">(() => {
    const stored = window.localStorage.getItem("budgets-admin-theme");
    return stored === "dark" || stored === "system" ? stored : "light";
  });
  const [systemTheme, setSystemTheme] = useState(() =>
    window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light",
  );
  const activeTheme = theme === "system" ? systemTheme : theme;
  const [avatar, setAvatar] = useState("");
  const avatarObjectUrl = useRef("");
  const [searchOpen, setSearchOpen] = useState(false);
  const [search, setSearch] = useState("");
  const searchInput = useRef<HTMLInputElement>(null);
  const searchQuery = normalizeSearch(search);
  const searchResults = useMemo<GlobalSearchResult[]>(() => {
    if (!searchQuery) return [];
    const pages: GlobalSearchResult[] = [
      { id: "dashboard", kind: "page", title: t("dashboard"), subtitle: t("dashboardWelcome") },
      { id: "budgets", kind: "page", title: t("budgets"), subtitle: t("budgetSubtitle") },
      { id: "movements", kind: "page", title: t("movements"), subtitle: t("transactionHistory") },
      { id: "accounts", kind: "page", title: t("accounts"), subtitle: t("accountBalances") },
      { id: "reports", kind: "page", title: t("financialReports"), subtitle: t("financialReportsDescription") },
      { id: "users", kind: "page", title: t("users"), subtitle: t("manageAccounts") },
      { id: "roles", kind: "page", title: t("roles"), subtitle: t("rolesDescription") },
      { id: "permissions", kind: "page", title: t("permissions"), subtitle: t("permissionsDescription") },
      { id: "settings", kind: "page", title: t("settings"), subtitle: t("settingsDescription") },
    ];
    const pageResults = pages.filter((item) =>
      normalizeSearch(`${item.title} ${item.subtitle} ${t("adminPanel")}`).includes(searchQuery),
    );
    const userResults: GlobalSearchResult[] = users
      .filter((user) => normalizeSearch([
        user.display_name,
        user.email,
        user.role === ACCOUNT_ROLE.ADMIN ? t("administrator") : t("user"),
        user.active ? t("active") : t("inactive"),
      ].join(" ")).includes(searchQuery))
      .map((user) => ({
        id: user.id,
        kind: "user",
        title: user.display_name,
        subtitle: user.email,
        user,
      }));
    return [...pageResults, ...userResults];
  }, [searchQuery, t, users]);
  const searchPageResults = searchResults.filter((result) => result.kind === "page");
  const searchUserResults = searchResults.filter((result): result is Extract<GlobalSearchResult, { kind: "user" }> => result.kind === "user");
  const pageTitle = {
    dashboard: t("dashboard"),
    users: t("users"),
    roles: t("roles"),
    permissions: t("permissions"),
    settings: t("settings"),
    budgets: t("budgets"),
    movements: t("movements"),
    accounts: t("accounts"),
    reports: t("financialReports"),
  }[page];
  const initials = account.display_name.trim().split(/\s+/).slice(0, 2).map((part) => part[0]?.toUpperCase() ?? "").join("");

  const setAvatarBlob = useCallback((blob: Blob | null) => {
    if (avatarObjectUrl.current) URL.revokeObjectURL(avatarObjectUrl.current);
    avatarObjectUrl.current = blob ? URL.createObjectURL(blob) : "";
    setAvatar(avatarObjectUrl.current);
  }, []);

  useEffect(() => {
    let cancelled = false;
    void authApi.avatar().then((blob) => {
      if (!cancelled) setAvatarBlob(blob);
    }).catch(() => {
      if (!cancelled) setAvatarBlob(null);
    });
    return () => {
      cancelled = true;
      if (avatarObjectUrl.current) URL.revokeObjectURL(avatarObjectUrl.current);
      avatarObjectUrl.current = "";
    };
  }, [account.id, setAvatarBlob]);

  useEffect(() => {
    window.localStorage.setItem("budgets-admin-theme", theme);
  }, [theme]);

  useEffect(() => {
    document.documentElement.dataset.theme = activeTheme;
    return () => {
      delete document.documentElement.dataset.theme;
    };
  }, [activeTheme]);

  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = (event: MediaQueryListEvent) => setSystemTheme(event.matches ? "dark" : "light");
    media.addEventListener("change", onChange);
    return () => media.removeEventListener("change", onChange);
  }, []);

  useEffect(() => {
    const onShortcut = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setSearchOpen(true);
      }
    };
    window.addEventListener("keydown", onShortcut);
    return () => window.removeEventListener("keydown", onShortcut);
  }, []);

  useEffect(() => {
    if (searchOpen) requestAnimationFrame(() => searchInput.current?.focus());
  }, [searchOpen]);

  function selectTheme(value: "light" | "dark" | "system", event: MouseEvent<HTMLButtonElement>) {
    setTheme(value);
    const menu = event.currentTarget.closest("details");
    if (menu) menu.open = false;
  }

  return <div className="bo-shell admin-shell" data-theme={activeTheme} data-sidebar-collapsed={collapsed}>
    <NotificationCenterProvider>
    <aside className="bo-sidebar">
      <div className="bo-sidebar-top">
        <a className="bo-brand" href="#dashboard" title={t("adminPanel")} onClick={(event) => { event.preventDefault(); onPageChange("dashboard"); }}><span className="bo-brand-icon"><Wallet size={18} /></span><span>BUDGETS<span className="bo-brand-dot">.</span><small>{t("adminPanel")}</small></span></a>
        <SidebarToggle collapsed={collapsed} onToggle={toggle} controls="admin-primary-navigation" className="bo-sidebar-toggle" />
      </div>
      <nav id="admin-primary-navigation" className="bo-nav" aria-label={t("adminNav")}>
        <section className="bo-nav-group"><h2>{t("general").toUpperCase()}</h2><button type="button" data-tooltip={collapsed ? t("dashboard") : undefined} aria-label={t("dashboard")} title={collapsed ? t("dashboard") : undefined} aria-current={page === "dashboard" ? "page" : undefined} className={`bo-nav-item ${page === "dashboard" ? "is-active" : ""}`} onClick={() => onPageChange("dashboard")}><LayoutDashboard size={17} /><span>{t("dashboard")}</span></button></section>
        <section className="bo-nav-group"><h2>{t("finance").toUpperCase()}</h2>
          <button type="button" className={`bo-nav-item ${page === "budgets" ? "is-active" : ""}`} aria-current={page === "budgets" ? "page" : undefined} title={collapsed ? t("budgets") : undefined} aria-label={t("budgets")} data-tooltip={collapsed ? t("budgets") : undefined} onClick={() => onPageChange("budgets")}><CalendarDays size={17} /><span>{t("budgets")}</span></button>
          <button type="button" className={`bo-nav-item ${page === "movements" ? "is-active" : ""}`} aria-current={page === "movements" ? "page" : undefined} title={collapsed ? t("movements") : undefined} aria-label={t("movements")} data-tooltip={collapsed ? t("movements") : undefined} onClick={() => onPageChange("movements")}><ArrowLeftRight size={17} /><span>{t("movements")}</span></button>
           <button type="button" className={`bo-nav-item ${page === "accounts" ? "is-active" : ""}`} aria-current={page === "accounts" ? "page" : undefined} title={collapsed ? t("accounts") : undefined} aria-label={t("accounts")} data-tooltip={collapsed ? t("accounts") : undefined} onClick={() => onPageChange("accounts")}><Wallet size={17} /><span>{t("accounts")}</span></button>
           <button type="button" className={`bo-nav-item ${page === "reports" ? "is-active" : ""}`} aria-current={page === "reports" ? "page" : undefined} title={collapsed ? t("financialReports") : undefined} aria-label={t("financialReports")} data-tooltip={collapsed ? t("financialReports") : undefined} onClick={() => onPageChange("reports")}><Activity size={17} /><span>{t("financialReports")}</span></button>
        </section>
        <section className="bo-nav-group"><h2>{t("security").toUpperCase()}</h2><button type="button" data-tooltip={collapsed ? t("users") : undefined} aria-label={t("users")} title={collapsed ? t("users") : undefined} aria-current={page === "users" || page === "roles" || page === "permissions" ? "page" : undefined} className={`bo-nav-item ${page === "users" || page === "roles" || page === "permissions" ? "is-active" : ""}`} onClick={() => onPageChange("users")}><Users size={17} /><span>{t("users")}</span></button></section>
        <section className="bo-nav-group"><h2>{t("other").toUpperCase()}</h2><button type="button" data-tooltip={collapsed ? t("settings") : undefined} aria-label={t("settings")} title={collapsed ? t("settings") : undefined} aria-current={page === "settings" ? "page" : undefined} className={`bo-nav-item ${page === "settings" ? "is-active" : ""}`} onClick={() => onPageChange("settings")}><Settings size={17} /><span>{t("settings")}</span></button></section>
      </nav>
      <div className="bo-sidebar-footer">
      <details className="bo-user-menu">
        <summary className="bo-sidebar-account" aria-label={t("accountSettings")} title={collapsed ? t("accountSettings") : undefined}><span className="bo-avatar bo-avatar-image">{avatar ? <img src={avatar} alt="" /> : initials}</span><span className="bo-user-meta"><strong>{account.display_name}</strong><small>{account.email}</small></span><ChevronUp size={15} /></summary>
        <div className="bo-user-popover"><span className="bo-user-popover-title">{account.display_name}</span><small>{account.email}</small><button className="bo-logout" type="button" onClick={() => onPageChange("settings")}><Settings size={15} />{t("settings")}</button><NotificationTrigger placement="menu" /><button className="bo-logout" type="button" onClick={onLogout}><LogOut size={15} />{t("logout")}</button></div>
      </details>
      </div>
    </aside>
    <div className="bo-main">
      <header className="bo-header"><div className="bo-breadcrumb"><span>{t("adminNav")}</span><span>/</span><strong>{pageTitle}</strong></div><div className="bo-header-actions">
        <button type="button" className="bo-global-search-trigger" onClick={() => setSearchOpen(true)}><Search size={15} /><span>{t("globalSearch")}</span><kbd>⌘ K</kbd></button>
        <NotificationTrigger />
        <details className="bo-profile-menu bo-theme-menu"><summary className="bo-icon-button" aria-label={t("displayMode")} title={t("displayMode")}>{activeTheme === "light" ? <Sun size={17} /> : <Moon size={17} />}</summary><div className="bo-profile-popover bo-theme-popover"><strong>{t("displayMode")}</strong>{(["light", "dark", "system"] as const).map((value) => <button className="bo-profile-link" type="button" key={value} onClick={(event) => selectTheme(value, event)}>{value === "light" ? t("light") : value === "dark" ? t("dark") : t("system")}{theme === value && <Check size={15} />}</button>)}</div></details>
        <details className="bo-profile-menu"><summary aria-label={t("accountSettings")} title={t("accountSettings")}><span className="bo-avatar bo-avatar-image">{avatar ? <img src={avatar} alt="" /> : initials}</span></summary><div className="bo-profile-popover"><div className="bo-profile-heading"><span className="bo-avatar bo-avatar-image">{avatar ? <img src={avatar} alt="" /> : initials}</span><span><strong>{account.display_name}</strong><small>{account.email}</small></span></div><button type="button" className="bo-profile-link" onClick={(event) => { onPageChange("settings"); event.currentTarget.closest("details")?.removeAttribute("open"); }}><UserRound size={15} />{t("profile")}</button><button type="button" className="bo-profile-link" onClick={(event) => { onPageChange("settings"); event.currentTarget.closest("details")?.removeAttribute("open"); }}><Settings size={15} />{t("settings")}</button><div className="bo-profile-language"><span><Languages size={14} />{t("language")}</span><LanguageSwitcher /></div><button type="button" className="bo-profile-link bo-logout" onClick={onLogout}><LogOut size={15} />{t("logout")}</button></div></details>
      </div></header>
      <main className="bo-page">{page === "settings"
        ? <AdminSettingsPage
          account={account}
          theme={theme}
          onThemeChange={setTheme}
          avatar={avatar}
          onAvatarChange={async (file) => {
            await authApi.uploadAvatar(file);
            setAvatarBlob(await authApi.avatar());
          }}
          onLogout={onLogout}
        />
        : children}</main>
      {searchOpen && <div className="bo-search-overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setSearchOpen(false); }}>
        <section className="bo-search-dialog" role="dialog" aria-modal="true" aria-label={t("globalSearch")}>
          <label className="bo-search-dialog-input"><Search size={18} /><input ref={searchInput} value={search} placeholder={t("globalSearch")} onChange={(event) => setSearch(event.target.value)} onKeyDown={(event) => { if (event.key === "Escape") setSearchOpen(false); }} /><kbd>ESC</kbd></label>
          <div className="bo-search-dialog-results">
            {searchQuery ? <>
               {searchPageResults.length > 0 && <section className="bo-search-result-group"><h3><LayoutDashboard size={14} />{t("adminSections")}</h3>{searchPageResults.map((result) => <button key={`page-${result.id}`} onClick={() => { onPageChange(result.id); setSearchOpen(false); setSearch(""); }}><span className="bo-search-result-icon">{result.id === "settings" ? <Settings size={15} /> : result.id === "users" ? <Users size={15} /> : result.id === "budgets" ? <CalendarDays size={15} /> : result.id === "movements" ? <ArrowLeftRight size={15} /> : result.id === "accounts" ? <Wallet size={15} /> : result.id === "reports" ? <Activity size={15} /> : <LayoutDashboard size={15} />}</span><span><strong>{result.title}</strong><small>{result.subtitle}</small></span><small>{t("open")}</small></button>)}</section>}
              {searchUserResults.length > 0 && <section className="bo-search-result-group"><h3><Users size={14} />{t("users")}</h3>{searchUserResults.map(({ user }) => <button key={`user-${user.id}`} onClick={() => { onSearchUsers(user.email); setSearchOpen(false); setSearch(""); }}><span className="bo-search-result-icon"><UserRound size={15} /></span><span><strong>{user.display_name}</strong><small>{user.email}</small></span><small>{t("users")}</small></button>)}</section>}
              {searchResults.length === 0 && <p>{t("globalSearchNoResults")}</p>}
            </> : <p>{t("globalSearchHint")}</p>}
          </div>
        </section>
      </div>}
    </div>
    </NotificationCenterProvider>
  </div>;
}

export function AdminDashboard({ accountId, overview, month, onNavigate, onSelectCategory }: {
  accountId: string;
  overview: MonthOverview | null;
  month: Date;
  onNavigate: (page: AdminPage) => void;
  onSelectCategory: (categoryId: string) => void;
}) {
  const { language, t } = useI18n();
  const locale = language === "es" ? "es-ES" : "en-GB";
  const reportDateTo = `${month.getFullYear()}-${String(month.getMonth() + 1).padStart(2, "0")}-01`;
  const reportFromDate = new Date(month.getFullYear(), month.getMonth() - 5, 1);
  const reportDateFrom = `${reportFromDate.getFullYear()}-${String(reportFromDate.getMonth() + 1).padStart(2, "0")}-01`;
  const financialHistoryQuery = useQuery({
    queryKey: ["dashboard-financial-history", accountId, reportDateFrom, reportDateTo],
    queryFn: ({ signal }) => financeApi.report({ date_from: reportDateFrom, date_to: reportDateTo }, signal),
    enabled: Boolean(accountId),
    staleTime: 60_000,
  });
  const financialHistory = financialHistoryQuery.data?.monthly ?? [];
  const formatMoney = (minor: number) => new Intl.NumberFormat(locale, {
    style: "currency",
    currency: overview?.currency ?? "EUR",
    maximumFractionDigits: 0,
  }).format(minor / 100);
  const incomeSeries = financialHistory.map((item) => item.income_minor);
  const expenseSeries = financialHistory.map((item) => item.expense_minor);
  const balanceSeries = financialHistory.map((item) => item.income_minor - item.expense_minor);
  return <>
    <div className="bo-page-heading"><div><span>{t("adminPanel")}</span><h1>{t("dashboard")}</h1><p>{t("dashboardWelcome")}</p></div><button className="bo-button bo-button-outline" onClick={() => onNavigate("users")}><Users size={15} />{t("manageUsers")}</button></div>
    {overview && <section>
      <h2 className="mb-3 text-sm font-semibold text-zinc-700">{t("financialSummary")}</h2>
      <div className="bo-stats-grid">
        <DashboardFinancialMetric title={t("incomeType")} value={formatMoney(overview.income_minor)} detail={t("incomeDescription")} icon={ArrowRight} color="#10b981" series={incomeSeries} />
        <DashboardFinancialMetric title={t("expenseType")} value={formatMoney(overview.expense_minor)} detail={t("dashboardExpensesDetail")} icon={Activity} color="#f97316" series={expenseSeries} />
        <DashboardFinancialMetric title={t("monthlyBalance")} value={formatMoney(overview.income_minor - overview.expense_minor)} detail={t("dashboardBalanceDetail")} icon={Wallet} color="#6366f1" series={balanceSeries} />
      </div>
    </section>}
    {overview && <Suspense fallback={<div className="mt-5 h-72 animate-pulse rounded-xl border border-zinc-200 bg-white" />}>
      <DeferredFinancialSummary
        accountId={accountId}
        month={month}
        currency={overview.currency}
        incomeMinor={overview.income_minor}
        expenseMinor={overview.expense_minor}
        categories={overview.categories}
        onSelectCategory={(categoryId) => { onSelectCategory(categoryId); onNavigate("movements"); }}
      />
    </Suspense>}
    <section className="bo-card">
      <header className="bo-card-header"><div><h2>{t("quickAccess")}</h2><p>{t("adminTools")}</p></div></header>
      <div className="bo-shortcuts">
        <button type="button" className="bo-button bo-button-outline" onClick={() => onNavigate("users")}><Users size={15} />{t("accessTools")}<ArrowRight size={14} /></button>
        <p>{t("budgetDemoNotice")}</p>
      </div>
    </section>
  </>;
}

function DashboardFinancialMetric({ title, value, detail, icon: Icon, color, series }: {
  title: string;
  value: string;
  detail: string;
  icon: typeof Users;
  color: string;
  series: number[];
}) {
  return <article className="bo-metric">
    <div className="bo-metric-top"><span><Icon size={15} />{title}</span></div>
    <div className="bo-metric-bottom">
      <div><strong>{value}</strong><small>{detail}</small></div>
      {series.length > 0 && <svg viewBox="0 0 100 36" aria-hidden="true">
        <path d={buildSparklinePath(series)} fill="none" stroke={color} strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
      </svg>}
    </div>
  </article>;
}

function buildSparklinePath(values: number[]): string {
  const min = Math.min(...values);
  const max = Math.max(...values);
  const range = max - min;
  return values.map((value, index) => {
    const x = index / Math.max(values.length - 1, 1) * 100;
    const y = range === 0 ? 18 : 32 - (value - min) / range * 26;
    return `${index === 0 ? "M" : "L"} ${x.toFixed(2)} ${y.toFixed(2)}`;
  }).join(" ");
}

function normalizeSearch(value: string) {
  return value
    .trim()
    .toLocaleLowerCase()
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "");
}
