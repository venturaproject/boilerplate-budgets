import { Wallet } from "lucide-react";
import { useI18n } from "../i18n";

function loadingThemeClass(): string {
  const theme = window.localStorage.getItem("budgets-admin-theme");
  const dark = theme === "dark" || (
    theme === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches
  );
  return dark ? "is-dark" : "";
}

export function SessionLoading() {
  const { t } = useI18n();
  return <div className={`session-loading ${loadingThemeClass()}`}><span className="loading-mark"><Wallet size={20} /></span><span>{t("loadingSession")}</span></div>;
}

export function ScreenLoading() {
  const { t } = useI18n();
  return <div className={`session-loading ${loadingThemeClass()}`} role="status" aria-live="polite"><span className="loading-mark"><Wallet size={20} /></span><span>{t("loadingScreen")}</span></div>;
}

export function SessionError({ error, onRetry }: { error: string; onRetry: () => void }) {
  const { t } = useI18n();
  return <div className="session-error"><section><span className="loading-mark"><Wallet size={20} /></span><h1>{t("sessionCheckFailed")}</h1><p>{error}</p><button className="login-submit" onClick={onRetry}>{t("retry")}</button></section></div>;
}
