import type { ComponentProps } from "react";
import { DayButton, DayPicker, type DayPickerProps } from "react-day-picker";
import { cn } from "../../lib/utils";

export function Calendar({ className, classNames, ...props }: DayPickerProps) {
  return (
    <DayPicker
      showOutsideDays
      className={cn("relative w-fit p-3", className)}
      classNames={{
        root: "w-fit",
        months: "relative flex flex-col gap-4 sm:flex-row",
        month: "relative flex w-full flex-col gap-4",
        month_caption: "flex h-8 w-full items-center justify-center px-8 text-sm font-medium",
        nav: "absolute inset-x-0 top-0 z-10 flex w-full items-center justify-between",
        button_previous: "inline-flex size-8 items-center justify-center rounded-md text-zinc-600 hover:bg-zinc-100",
        button_next: "inline-flex size-8 items-center justify-center rounded-md text-zinc-600 hover:bg-zinc-100",
        weekdays: "flex",
        weekday: "w-9 rounded-md text-center text-xs font-normal text-zinc-500",
        week: "mt-2 flex w-full",
        day: "relative size-9 p-0 text-center text-sm",
        day_button: "relative inline-flex size-9 items-center justify-center rounded-full font-normal tabular-nums transition-colors hover:bg-zinc-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-zinc-400 data-[today=true]:bg-emerald-50 data-[today=true]:font-semibold data-[today=true]:text-emerald-700 data-[today=true]:ring-1 data-[today=true]:ring-emerald-300 data-[scheduled=true]:after:absolute data-[scheduled=true]:after:bottom-0.5 data-[scheduled=true]:after:left-1/2 data-[scheduled=true]:after:size-1 data-[scheduled=true]:after:-translate-x-1/2 data-[scheduled=true]:after:rounded-full data-[scheduled=true]:after:bg-sky-500 data-[scheduled=true]:after:content-[''] data-[selected-single=true]:bg-zinc-900 data-[selected-single=true]:text-white data-[selected-single=true]:ring-2 data-[selected-single=true]:ring-emerald-500 data-[selected-single=true]:ring-offset-2 data-[range-start=true]:rounded-full data-[range-start=true]:bg-zinc-900 data-[range-start=true]:text-white data-[range-middle=true]:rounded-none data-[range-middle=true]:bg-zinc-100 data-[range-middle=true]:text-zinc-900 data-[range-end=true]:rounded-full data-[range-end=true]:bg-zinc-900 data-[range-end=true]:text-white",
        range_start: "rounded-l-md",
        range_middle: "rounded-none",
        range_end: "rounded-r-md",
        today: "font-semibold text-emerald-700",
        outside: "text-zinc-400 opacity-50",
        disabled: "cursor-not-allowed text-zinc-300 opacity-50",
        hidden: "invisible",
        ...classNames,
      }}
      components={{ DayButton: CalendarDayButton }}
      {...props}
    />
  );
}

function CalendarDayButton({ className, day, modifiers, ...props }: ComponentProps<typeof DayButton>) {
  return (
    <DayButton
      day={day}
      modifiers={modifiers}
      data-day={day.date.toLocaleDateString()}
      data-selected-single={
        modifiers.selected && !modifiers.range_start && !modifiers.range_end && !modifiers.range_middle
      }
      data-range-start={modifiers.range_start}
      data-range-middle={modifiers.range_middle}
      data-range-end={modifiers.range_end}
      data-today={modifiers.today}
      data-scheduled={modifiers.scheduled}
      className={cn(className)}
      {...props}
    />
  );
}
