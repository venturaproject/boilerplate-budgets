import { useState, type FormEvent } from "react";
import { Check, Eye, EyeOff, LockKeyhole, ShieldCheck, Wallet } from "lucide-react";
import { useI18n } from "../i18n";
import { LanguageSwitcher } from "./LanguageSwitcher";

interface LoginPageProps {
  email: string;
  password: string;
  error: string;
  busy: boolean;
  onEmailChange: (email: string) => void;
  onPasswordChange: (password: string) => void;
  onSubmit: (event: FormEvent<HTMLFormElement>) => void;
}

export function LoginPage(props: LoginPageProps) {
  const { t } = useI18n();
  const [showPassword, setShowPassword] = useState(false);
  return <main className="auth-shell">
    <section className="auth-brand-panel">
      <a className="auth-brand-lockup" href="#"><span className="brand-icon"><Wallet size={21} /></span><span>BUDGETS<span className="brand-dot">.</span><small>{t("brandSubtitle")}</small></span></a>
      <div className="auth-brand-center">
        <div className="auth-symbol"><Wallet size={48} strokeWidth={1.2} /><span>€</span></div>
        <span>{t("loginMottoFirst")}<br /><em>{t("loginMottoSecond")}</em></span>
        <p>{t("budgetSubtitle")}</p>
        <div className="auth-points"><span><Check size={15} /> {t("loginFeatureBudget")}</span><span><Check size={15} /> {t("loginFeaturePrivate")}</span></div>
      </div>
      <small className="auth-copyright">BUDGETS. © {new Date().getFullYear()}</small>
      <div className="auth-orbit orbit-one" /><div className="auth-orbit orbit-two" />
    </section>
    <section className="auth-form-side">
      <form className="auth-card" onSubmit={props.onSubmit}>
        <div className="auth-language"><span className="eyebrow">{t("loginEyebrow")}</span><LanguageSwitcher /></div>
        <div className="auth-title"><span className="auth-mobile-mark"><Wallet size={17} /></span><h1>{t("loginTitle")}</h1><p>{t("loginDescription")}</p></div>
        <label>{t("email")}<input type="email" autoComplete="username" placeholder={t("emailPlaceholder")} required value={props.email} onChange={(event) => props.onEmailChange(event.target.value)} /></label>
        <label><span>{t("password")}</span><span className="password-input-wrap"><input type={showPassword ? "text" : "password"} autoComplete="current-password" placeholder="••••••••••••" required value={props.password} onChange={(event) => props.onPasswordChange(event.target.value)} /><button className="password-visibility-toggle" type="button" aria-label={showPassword ? t("hidePassword") : t("showPassword")} aria-pressed={showPassword} onClick={() => setShowPassword((visible) => !visible)}>{showPassword ? <EyeOff size={17} /> : <Eye size={17} />}</button></span></label>
        {props.error && <div className="inline-error" role="alert">{props.error}</div>}
        <button className="login-submit" disabled={props.busy}>{props.busy ? <><span className="spinner" /> {t("loggingIn")}</> : <><LockKeyhole size={15} /> {t("loginAction")}</>}</button>
        <span className="auth-secure-note"><ShieldCheck size={14} /> {t("secureNote")}</span>
        <div className="auth-divider"><span /></div>
        <p className="auth-help">{t("loginHelp")}</p>
      </form>
    </section>
  </main>;
}
