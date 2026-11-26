import {
  endOfMonth,
  endOfWeek,
  format,
  startOfMonth,
  startOfWeek,
  subDays,
  subMonths,
  subWeeks,
} from "date-fns";
import { enGB } from "date-fns/locale/en-GB";
import { es } from "date-fns/locale/es";
import { CalendarDays, ChevronDown, X } from "lucide-react";
import { useState } from "react";
import type { DateRange } from "react-day-picker";
import { useI18n } from "../i18n";
import { Button } from "./ui/button";
import { Calendar } from "./ui/calendar";
import { Popover, PopoverContent, PopoverTrigger } from "./ui/popover";

interface DateRangeFilterProps {
  range: DateRange | undefined;
  onChange: (range: DateRange | undefined) => void;
  baseDate?: Date;
  minDate?: Date;
  maxDate?: Date;
  numberOfMonths?: number;
  align?: "start" | "center" | "end";
  className?: string;
  presetKeys?: PresetKey[];
  inline?: boolean;
}

type PresetKey = "today" | "yesterday" | "last7" | "last30" | "thisWeek" | "lastWeek" | "thisMonth" | "lastMonth";

export function DateRangeFilter({
  range,
  onChange,
  baseDate = new Date(),
  minDate,
  maxDate,
  numberOfMonths = 2,
  align = "start",
  className,
  presetKeys,
  inline = false,
}: DateRangeFilterProps) {
  const { language, t } = useI18n();
  const [open, setOpen] = useState(false);
  const locale = language === "es" ? es : enGB;
  const today = new Date(baseDate.getFullYear(), baseDate.getMonth(), baseDate.getDate());
  const presets = [
    { key: "today" as const, label: t("datePresetToday"), from: today, to: today },
    { key: "yesterday" as const, label: t("datePresetYesterday"), from: subDays(today, 1), to: subDays(today, 1) },
    { key: "last7" as const, label: t("datePresetLast7"), from: subDays(today, 6), to: today },
    { key: "last30" as const, label: t("datePresetLast30"), from: subDays(today, 29), to: today },
    { key: "thisWeek" as const, label: t("datePresetThisWeek"), from: startOfWeek(today, { locale }), to: endOfWeek(today, { locale }) },
    { key: "lastWeek" as const, label: t("datePresetLastWeek"), from: startOfWeek(subWeeks(today, 1), { locale }), to: endOfWeek(subWeeks(today, 1), { locale }) },
    { key: "thisMonth" as const, label: t("datePresetThisMonth"), from: startOfMonth(today), to: endOfMonth(today) },
    { key: "lastMonth" as const, label: t("datePresetLastMonth"), from: startOfMonth(subMonths(today, 1)), to: endOfMonth(subMonths(today, 1)) },
  ];

  function withinBounds(date: Date): Date {
    if (minDate && date < minDate) return minDate;
    if (maxDate && date > maxDate) return maxDate;
    return date;
  }

  const rangeLabel = range?.from
    ? range.to
      ? `${format(range.from, "PP", { locale })} – ${format(range.to, "PP", { locale })}`
      : format(range.from, "PP", { locale })
    : t("selectDateRange");

  const pickerContent = (
    <>
      <div className="border-b border-zinc-200 px-4 py-3">
        <p className="text-sm font-medium">{t("dateRange")}</p>
        <p className="mt-1 text-xs text-zinc-500">{rangeLabel}</p>
      </div>
      <div className="grid gap-2 border-b border-zinc-200 p-3 sm:grid-cols-2">
        {presets.filter((preset) => !presetKeys || presetKeys.includes(preset.key)).map((preset) => {
          if ((maxDate && preset.from > maxDate) || (minDate && preset.to < minDate)) return null;
          const from = withinBounds(preset.from);
          const to = withinBounds(preset.to);
          if (from > to) return null;
          return (
            <Button
              key={preset.label}
              type="button"
              variant="outline"
              size="sm"
              className="justify-start font-normal"
              onClick={() => {
                onChange({ from, to });
                setOpen(false);
              }}
            >
              {preset.label}
            </Button>
          );
        })}
      </div>
      <Calendar
        mode="range"
        selected={range}
        onSelect={(nextRange) => {
          if (!nextRange) {
            onChange(undefined);
            return;
          }
          const from = nextRange.from ? withinBounds(nextRange.from) : undefined;
          const to = nextRange.to ? withinBounds(nextRange.to) : undefined;
          onChange({ from, to });
          if (to) setOpen(false);
        }}
        locale={locale}
        numberOfMonths={numberOfMonths}
        disabled={[
          ...(minDate ? [{ before: minDate }] : []),
          ...(maxDate ? [{ after: maxDate }] : []),
        ]}
        initialFocus={!inline}
      />
      {range?.from && (
        <div className="flex justify-end border-t border-zinc-200 p-2">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="text-zinc-500"
            onClick={() => onChange(undefined)}
          >
            <X />{t("clearFilters")}
          </Button>
        </div>
      )}
    </>
  );

  if (inline) {
    return <div className="w-full overflow-hidden rounded-md border border-zinc-200 bg-white">{pickerContent}</div>;
  }

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
          type="button"
          variant="outline"
          className={`h-9 min-w-0 justify-start gap-2 font-normal ${className ?? ""}`}
          aria-label={t("dateRange")}
        >
          <CalendarDays className="text-zinc-500" />
          <span className="truncate">{rangeLabel}</span>
          <ChevronDown className="ml-auto text-zinc-500" />
        </Button>
      </PopoverTrigger>
      <PopoverContent align={align} className="w-auto max-w-[calc(100vw-1.5rem)] p-0">
        {pickerContent}
      </PopoverContent>
    </Popover>
  );
}
