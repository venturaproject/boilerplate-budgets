import { useRef, useState, type ChangeEvent, type FormEvent } from "react";
import { Bell, Camera, Languages, Monitor, Palette, ShieldCheck, UserRound } from "lucide-react";
import type { Account } from "../types";
import { useI18n } from "../i18n";
import { authApi, HttpError } from "../services/auth-api";
import { LanguageSwitcher } from "./LanguageSwitcher";
import { toast } from "sonner";
import { Button } from "./ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "./ui/card";
import { Input } from "./ui/input";
import { Label } from "./ui/label";

type SettingsSection = "profile" | "permissions" | "appearance" | "notifications" | "display";
type Theme = "light" | "dark" | "system";

export function AdminSettingsPage({
  account,
  theme,
  onThemeChange,
  avatar,
  onAvatarChange,
  onLogout,
}: {
  account: Account;
  theme: Theme;
  onThemeChange: (theme: Theme) => void;
  avatar: string;
  onAvatarChange: (file: File) => Promise<void>;
  onLogout: () => void;
}) {
  const { t } = useI18n();
  const [section, setSection] = useState<SettingsSection>("profile");
  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [passwordError, setPasswordError] = useState("");
  const [savingPassword, setSavingPassword] = useState(false);
  const avatarInput = useRef<HTMLInputElement>(null);
  const [savingAvatar, setSavingAvatar] = useState(false);

  const sections: { id: SettingsSection; label: string; icon: typeof UserRound }[] = [
    { id: "profile", label: t("profile"), icon: UserRound },
    { id: "permissions", label: t("permissions"), icon: ShieldCheck },
    { id: "appearance", label: t("appearance"), icon: Palette },
    { id: "notifications", label: t("notifications"), icon: Bell },
    { id: "display", label: t("display"), icon: Monitor },
  ];
  const descriptions: Record<SettingsSection, string> = {
    profile: t("profileSettingsDescription"),
    permissions: t("permissionsSettingsDescription"),
    appearance: t("appearanceSettingsDescription"),
    notifications: t("notificationsSettingsDescription"),
    display: t("displaySettingsDescription"),
  };

  async function uploadAvatar(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    if (!["image/png", "image/jpeg", "image/webp"].includes(file.type)) {
      toast.error(t("avatarInvalidType"));
      return;
    }
    if (file.size > 1024 * 1024) {
      toast.error(t("avatarTooLarge"));
      return;
    }
    setSavingAvatar(true);
    try {
      await onAvatarChange(file);
      toast.success(t("avatarUpdated"));
    } catch (error) {
      toast.error(error instanceof HttpError && error.message === "invalid_input"
        ? t("avatarInvalidType")
        : t("avatarUploadFailed"));
    } finally {
      setSavingAvatar(false);
    }
  }

  async function submitPassword(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setPasswordError("");
    setSavingPassword(true);
    try {
      await authApi.changePassword(currentPassword, newPassword);
      setCurrentPassword("");
      setNewPassword("");
      onLogout();
    } catch (error) {
      if (error instanceof HttpError && error.status === 401) {
        setPasswordError(t("currentPasswordIncorrect"));
      } else if (error instanceof HttpError && error.message === "invalid_input") {
        setPasswordError(t("invalid_input"));
      } else {
        setPasswordError(t("passwordChangeFailed"));
      }
    } finally {
      setSavingPassword(false);
    }
  }

  return <>
    <div className="bo-settings-heading"><h1>{t("settings")}</h1><p>{t("settingsDescription")}</p></div>
    <hr className="bo-settings-divider" />
    <div className="bo-settings-layout">
      <nav className="bo-settings-nav" aria-label={t("settings")}>
        {sections.map(({ id, label, icon: Icon }) => <button
          type="button"
          key={id}
          className={section === id ? "is-active" : ""}
          aria-current={section === id ? "page" : undefined}
          onClick={() => setSection(id)}
        ><Icon size={18} />{label}</button>)}
      </nav>
      <section className="bo-settings-panel">
        <header><h2>{t(section)}</h2><p>{descriptions[section]}</p></header>
        <div className="bo-settings-content">
          {section === "profile" && <>
            <div className="bo-settings-profile">
              <div className="bo-settings-avatar">
                <span className="bo-avatar">{avatar ? <img src={avatar} alt={account.display_name} /> : initials(account.display_name)}</span>
                <button type="button" disabled={savingAvatar} onClick={() => avatarInput.current?.click()} aria-label={t("uploadAvatar")} title={t("uploadAvatar")}><Camera size={14} /></button>
                <input ref={avatarInput} type="file" accept="image/png,image/jpeg,image/webp" onChange={(event) => void uploadAvatar(event)} />
              </div>
              <div><strong>{account.display_name}</strong><small>{t("avatarHelp")}</small></div>
            </div>
            <div className="bo-settings-fields">
              <ReadOnlyField label={t("fullName")} value={account.display_name} />
              <ReadOnlyField label={t("email")} value={account.email} />
              <ReadOnlyField label={t("role")} value={t("administrator")} />
            </div>
            <Card className="bo-card bo-settings-password-card mt-6">
              <CardHeader className="bo-card-header bo-settings-password-header">
                <div>
                  <CardTitle>{t("changePassword")}</CardTitle>
                  <CardDescription className={theme === "dark" ? "!text-zinc-400" : ""}>{t("changePasswordHelp")}</CardDescription>
                </div>
              </CardHeader>
              <form onSubmit={(event) => void submitPassword(event)}>
                <CardContent className="bo-settings-password-fields grid gap-5 pt-0 sm:grid-cols-2">
                  <div className="grid content-start gap-2">
                    <Label htmlFor="current-password">{t("currentPassword")}</Label>
                    <Input id="current-password" type="password" autoComplete="current-password" required value={currentPassword} onChange={(event) => setCurrentPassword(event.target.value)} />
                  </div>
                  <div className="grid content-start gap-2">
                    <Label htmlFor="new-password">{t("newPassword")}</Label>
                    <Input id="new-password" type="password" autoComplete="new-password" minLength={12} required value={newPassword} onChange={(event) => setNewPassword(event.target.value)} />
                  </div>
                  {passwordError && <div className="rounded-md border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700 sm:col-span-2" role="alert">{passwordError}</div>}
                  <div className="flex justify-end border-t border-zinc-200 pt-4 sm:col-span-2">
                    <Button type="submit" className="bo-button bo-button-primary" disabled={savingPassword}>{savingPassword ? t("saving") : t("changePassword")}</Button>
                  </div>
                </CardContent>
              </form>
            </Card>
          </>}
          {section === "permissions" && <div className="bo-settings-readonly"><small>{t("role")}</small><strong>{t("administrator")}</strong><p>{t("roleAdminDescription")}</p></div>}
          {section === "appearance" && <fieldset className="bo-theme-settings"><legend>{t("theme")}</legend><p>{t("appearanceSettingsDescription")}</p><div className="bo-theme-options" role="radiogroup" aria-label={t("theme")}>{(["light", "dark", "system"] as const).map((choice) => <label key={choice} className={`bo-theme-choice ${theme === choice ? "is-selected" : ""}`}><input type="radio" name="admin-theme" value={choice} checked={theme === choice} onChange={() => onThemeChange(choice)} /><span className={`bo-theme-preview ${choice}`}><span className="bo-theme-preview-window"><i /><i /></span><span className="bo-theme-preview-row"><i /><i /></span></span><span className="bo-theme-choice-label">{t(choice)}</span></label>)}</div></fieldset>}
          {section === "notifications" && <p className="bo-settings-unavailable">{t("notificationsUnavailable")}</p>}
          {section === "display" && <div className="bo-settings-language"><div><strong><Languages size={16} />{t("language")}</strong><p>{t("displaySettingsDescription")}</p></div><LanguageSwitcher /></div>}
        </div>
      </section>
    </div>
  </>;
}

function ReadOnlyField({ label, value }: { label: string; value: string }) {
  return <div className="bo-settings-readonly"><small>{label}</small><strong>{value}</strong></div>;
}

function initials(name: string) {
  return name.trim().split(/\s+/).slice(0, 2).map((part) => part[0]?.toUpperCase() ?? "").join("");
}
