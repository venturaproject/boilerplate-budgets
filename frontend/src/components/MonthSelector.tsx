import { ArrowLeft, ArrowRight } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { useI18n } from "../i18n";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "./ui/select";

interface MonthSelectorProps {
  month: Date;
  locale: string;
  onSelectMonth: (month: Date) => void;
  onCurrentMonth: () => void;
}

export function MonthSelector({ month, locale, onSelectMonth, onCurrentMonth }: MonthSelectorProps) {
  const { t } = useI18n();
  const [draftMonth, setDraftMonth] = useState(month);
  const monthOptions = useMemo(() => Array.from({ length: 12 }, (_, index) => ({
    value: String(index),
    label: new Intl.DateTimeFormat(locale, { month: "long" }).format(new Date(2020, index, 1)),
  })), [locale]);
  const years = Array.from({ length: 21 }, (_, index) => month.getFullYear() - 10 + index);

  useEffect(() => setDraftMonth(month), [month]);

  return <div className="month-switch">
    <button type="button" className="icon-button" onClick={() => onSelectMonth(new Date(month.getFullYear(), month.getMonth() - 1, 1))} aria-label={t("previousMonth")}><ArrowLeft size={17} /></button>
    <Select
      value={String(draftMonth.getMonth())}
      onValueChange={(value) => setDraftMonth(new Date(draftMonth.getFullYear(), Number(value), 1))}
    >
      <SelectTrigger className="month-select-trigger" aria-label={t("month")}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {monthOptions.map((option) => <SelectItem key={option.value} value={option.value}>{option.label}</SelectItem>)}
      </SelectContent>
    </Select>
    <Select
      value={String(draftMonth.getFullYear())}
      onValueChange={(value) => setDraftMonth(new Date(Number(value), draftMonth.getMonth(), 1))}
    >
      <SelectTrigger className="month-select-trigger year-select-trigger" aria-label={t("year")}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {years.map((year) => <SelectItem key={year} value={String(year)}>{year}</SelectItem>)}
      </SelectContent>
    </Select>
    <button
      type="button"
      className="today-button"
      disabled={draftMonth.getFullYear() === month.getFullYear() && draftMonth.getMonth() === month.getMonth()}
      onClick={() => onSelectMonth(new Date(draftMonth.getFullYear(), draftMonth.getMonth(), 1))}
    >{t("goToMonth")}</button>
    <button type="button" className="icon-button" onClick={() => onSelectMonth(new Date(month.getFullYear(), month.getMonth() + 1, 1))} aria-label={t("nextMonth")}><ArrowRight size={17} /></button>
    <button type="button" className="today-button" onClick={onCurrentMonth}>{t("currentMonth")}</button>
  </div>;
}
