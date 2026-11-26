import { useI18n } from "../i18n";

export function LanguageSwitcher() {
  const { language, setLanguage, t } = useI18n();
  return <div className="language-switcher" role="group" aria-label={t("language")}>
    <button type="button" className={language === "es" ? "selected" : ""} aria-pressed={language === "es"} onClick={() => setLanguage("es")}>ES</button>
    <button type="button" className={language === "en" ? "selected" : ""} aria-pressed={language === "en"} onClick={() => setLanguage("en")}>EN</button>
  </div>;
}
