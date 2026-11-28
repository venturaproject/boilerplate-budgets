import { format } from "date-fns";
import { enGB, es } from "date-fns/locale";
import { useState } from "react";
import { CalendarDays, ChevronDown } from "lucide-react";
import { useI18n } from "../i18n";
import { Calendar } from "./ui/calendar";
import { Button } from "./ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "./ui/popover";

export function FinanceDatePicker({ value, onChange, label, id, min, max }: {
  value: string;
  onChange: (value: string) => void;
  label: string;
  id?: string;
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

  return <Popover open={open} onOpenChange={setOpen}>
    <PopoverTrigger asChild>
      <Button
        id={id}
        type="button"
        variant="outline"
        aria-label={label}
        aria-expanded={open}
        className="h-10 w-full justify-start gap-2 px-3 text-left font-normal"
      >
        <CalendarDays className="text-zinc-500" />
        <span className={`flex-1 truncate ${value ? "text-zinc-900" : "text-zinc-500"}`}>{display}</span>
        <ChevronDown className="text-zinc-400" />
      </Button>
    </PopoverTrigger>
    <PopoverContent align="start" className="w-auto max-w-[calc(100vw-2rem)] overflow-hidden p-0">
      <Calendar
        mode="single"
        locale={locale}
        labels={{
          labelPrevious: () => t("previousMonth"),
          labelNext: () => t("nextMonth"),
        }}
        selected={value ? selected : undefined}
        defaultMonth={selected}
        initialFocus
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
    </PopoverContent>
  </Popover>;
}
