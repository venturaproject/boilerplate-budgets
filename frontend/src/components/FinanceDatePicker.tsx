import { format } from "date-fns";
import { enGB, es } from "date-fns/locale";
import { useState } from "react";
import { CalendarDays } from "lucide-react";
import { useI18n } from "../i18n";
import { Calendar } from "./ui/calendar";

export function FinanceDatePicker({ value, onChange, label, min, max }: {
  value: string;
  onChange: (value: string) => void;
  label: string;
  min?: string;
  max?: string;
}) {
  const { language, t } = useI18n();
  const [open, setOpen] = useState(false);
  const selected = value ? new Date(`${value}T12:00:00`) : new Date();
  const locale = language === "es" ? es : enGB;
  const display = value
    ? new Intl.DateTimeFormat(language === "es" ? "es-ES" : "en-GB", { dateStyle: "medium" }).format(selected)
    : label;
  const minDate = min ? new Date(`${min}T12:00:00`) : undefined;
  const maxDate = max ? new Date(`${max}T12:00:00`) : undefined;

  return <div className="shadcn-date-picker">
    <button type="button" className="shadcn-date-trigger" aria-label={label} aria-expanded={open} onClick={() => {
      setOpen((current) => !current);
    }}><CalendarDays size={16} /><span>{display}</span></button>
    {open && <div className="shadcn-calendar" role="dialog" aria-label={label}>
      <Calendar
        mode="single"
        locale={locale}
        labels={{
          labelPrevious: () => t("previousMonth"),
          labelNext: () => t("nextMonth"),
        }}
        selected={value ? selected : undefined}
        defaultMonth={selected}
        disabled={[
          ...(minDate ? [{ before: minDate }] : []),
          ...(maxDate ? [{ after: maxDate }] : []),
        ]}
        onSelect={(date) => {
          if (!date) return;
          onChange(format(date, "yyyy-MM-dd"));
          setOpen(false);
        }}
      />
    </div>}
  </div>;
}
