import { useRef, useState, type FocusEvent, type MouseEvent, type ReactNode } from "react";

export interface MonthlyChartPoint {
  key: string;
  label: string;
  incomeMinor: number;
  expenseMinor: number;
  title: string;
}

export function MonthlyBarChart({
  data,
  formatValue,
  incomeLabel,
  expenseLabel,
  ariaLabel,
}: {
  data: MonthlyChartPoint[];
  formatValue: (minor: number) => string;
  incomeLabel: string;
  expenseLabel: string;
  ariaLabel: string;
}) {
  const chartViewport = useRef<HTMLDivElement>(null);
  const [tooltip, setTooltip] = useState<{ title: string; label: string; value: string; color: string; x: number; y: number } | null>(null);
  const width = 800;
  const height = 280;
  const left = 82;
  const right = 12;
  const top = 12;
  const bottom = 42;
  const plotWidth = width - left - right;
  const plotHeight = height - top - bottom;
  const maxValue = Math.max(1, ...data.flatMap((point) => [point.incomeMinor, point.expenseMinor]));
  const axisMax = maxValue * 1.08;
  const slot = plotWidth / Math.max(data.length, 1);
  const barWidth = Math.min(30, slot * 0.28);
  const labelStep = Math.max(1, Math.ceil(data.length / 12));
  const showAtPointer = (event: MouseEvent<SVGElement>, title: string, label: string, value: number, color: string) => {
    const bounds = chartViewport.current?.getBoundingClientRect();
    if (!bounds) return;
    setTooltip({
      title,
      label,
      value: formatValue(value),
      color,
      x: Math.max(8, Math.min(event.clientX - bounds.left + 12, bounds.width - 190)),
      y: Math.max(24, Math.min(event.clientY - bounds.top, bounds.height - 24)),
    });
  };
  const showAtFocus = (event: FocusEvent<SVGElement>, title: string, label: string, value: number, color: string) => {
    const bounds = chartViewport.current?.getBoundingClientRect();
    const target = event.currentTarget.getBoundingClientRect();
    if (!bounds) return;
    setTooltip({
      title,
      label,
      value: formatValue(value),
      color,
      x: Math.max(8, Math.min(target.left + target.width / 2 - bounds.left + 12, bounds.width - 190)),
      y: Math.max(24, Math.min(target.top + target.height / 2 - bounds.top, bounds.height - 24)),
    });
  };

  return (
    <div className="grid min-w-0 gap-3">
      <div ref={chartViewport} className="relative h-[280px] min-w-0 max-w-full">
      <div className="h-full min-w-0 overflow-x-auto">
      <svg
        viewBox={`0 0 ${width} ${height}`}
        className="h-[280px] min-w-[640px] w-full"
        preserveAspectRatio="xMidYMid meet"
        role="group"
        aria-label={ariaLabel}
      >
        {[0, 1, 2, 3, 4].map((index) => {
          const value = axisMax * (4 - index) / 4;
          const y = top + plotHeight * index / 4;
          return (
            <g key={index}>
              <line x1={left} x2={width - right} y1={y} y2={y} stroke="var(--bo-chart-grid, #e4e4e7)" strokeDasharray={index === 4 ? undefined : "3 4"} />
              <text x={left - 8} y={y + 4} textAnchor="end" fill="var(--bo-chart-label, #71717a)" fontSize="11">{formatValue(value)}</text>
            </g>
          );
        })}
        {data.map((point, index) => {
          const center = left + slot * (index + 0.5);
          const incomeHeight = point.incomeMinor / axisMax * plotHeight;
          const expenseHeight = point.expenseMinor / axisMax * plotHeight;
          const showLabel = index % labelStep === 0 || index === data.length - 1;
          return (
            <g key={point.key}>
              <rect
                x={center - barWidth - 2}
                y={top + plotHeight - incomeHeight}
                width={barWidth}
                height={Math.max(incomeHeight, 0)}
                rx="3"
                 fill="var(--bo-chart-income, #059669)"
                tabIndex={0}
                role="img"
                aria-label={`${point.title} · ${incomeLabel}: ${formatValue(point.incomeMinor)}`}
                 onMouseEnter={(event) => showAtPointer(event, point.title, incomeLabel, point.incomeMinor, "var(--bo-chart-income, #059669)")}
                 onMouseMove={(event) => showAtPointer(event, point.title, incomeLabel, point.incomeMinor, "var(--bo-chart-income, #059669)")}
                onMouseLeave={() => setTooltip(null)}
                 onFocus={(event) => showAtFocus(event, point.title, incomeLabel, point.incomeMinor, "var(--bo-chart-income, #059669)")}
                onBlur={() => setTooltip(null)}
              />
              <rect
                x={center + 2}
                y={top + plotHeight - expenseHeight}
                width={barWidth}
                height={Math.max(expenseHeight, 0)}
                rx="3"
                 fill="var(--bo-chart-expense, #e11d48)"
                tabIndex={0}
                role="img"
                aria-label={`${point.title} · ${expenseLabel}: ${formatValue(point.expenseMinor)}`}
                 onMouseEnter={(event) => showAtPointer(event, point.title, expenseLabel, point.expenseMinor, "var(--bo-chart-expense, #e11d48)")}
                 onMouseMove={(event) => showAtPointer(event, point.title, expenseLabel, point.expenseMinor, "var(--bo-chart-expense, #e11d48)")}
                onMouseLeave={() => setTooltip(null)}
                 onFocus={(event) => showAtFocus(event, point.title, expenseLabel, point.expenseMinor, "var(--bo-chart-expense, #e11d48)")}
                onBlur={() => setTooltip(null)}
              />
              {showLabel && (
                  <text x={center} y={height - 14} textAnchor="middle" fill="var(--bo-chart-label, #71717a)" fontSize="11">
                  {point.label}
                </text>
              )}
            </g>
          );
        })}
      </svg>
      </div>
      {tooltip && (
        <div
          role="tooltip"
          className="pointer-events-none absolute z-20 inline-flex -translate-y-1/2 items-center gap-2 whitespace-nowrap rounded-md border border-zinc-200 bg-white px-3 py-2 text-xs shadow-md"
          style={{ left: tooltip.x, top: tooltip.y, maxWidth: "calc(100% - 1rem)" }}
        >
          <i className="size-2.5 shrink-0 rounded-full" style={{ backgroundColor: tooltip.color }} />
          <span className="text-zinc-500">{tooltip.title} · {tooltip.label}</span>
          <strong className="tabular-nums text-zinc-900">{tooltip.value}</strong>
        </div>
      )}
      </div>
      <div className="flex flex-wrap justify-center gap-x-5 gap-y-2 text-xs text-zinc-600" aria-hidden="true">
        <span className="inline-flex items-center gap-2"><i className="size-2.5 rounded-sm" style={{ backgroundColor: "var(--bo-chart-income, #059669)" }} />{incomeLabel}</span>
        <span className="inline-flex items-center gap-2"><i className="size-2.5 rounded-sm" style={{ backgroundColor: "var(--bo-chart-expense, #e11d48)" }} />{expenseLabel}</span>
      </div>
    </div>
  );
}

export function ExpenseDonutChart({
  items,
  totalLabel,
  totalValue,
  formatValue,
  children,
}: {
  items: { id: string; name: string; valueMinor: number; color: string }[];
  totalLabel: string;
  totalValue: string;
  formatValue: (minor: number) => string;
  children: ReactNode;
}) {
  const chartViewport = useRef<HTMLDivElement>(null);
  const [tooltip, setTooltip] = useState<{ name: string; value: string; color: string; x: number; y: number } | null>(null);
  const radius = 52;
  const circumference = 2 * Math.PI * radius;
  const total = items.reduce((sum, item) => sum + item.valueMinor, 0);
  let offset = 0;
  const showAtPointer = (event: MouseEvent<SVGElement>, item: { name: string; valueMinor: number; color: string }) => {
    const bounds = chartViewport.current?.getBoundingClientRect();
    if (!bounds) return;
    setTooltip({
      name: item.name,
      value: formatValue(item.valueMinor),
      color: item.color,
      x: Math.max(8, Math.min(event.clientX - bounds.left + 12, bounds.width - 180)),
      y: Math.max(24, Math.min(event.clientY - bounds.top, bounds.height - 24)),
    });
  };
  const showAtFocus = (event: FocusEvent<SVGElement>, item: { name: string; valueMinor: number; color: string }) => {
    const bounds = chartViewport.current?.getBoundingClientRect();
    const target = event.currentTarget.getBoundingClientRect();
    if (!bounds) return;
    setTooltip({
      name: item.name,
      value: formatValue(item.valueMinor),
      color: item.color,
      x: Math.max(8, Math.min(target.left + target.width / 2 - bounds.left + 12, bounds.width - 180)),
      y: Math.max(24, Math.min(target.top + target.height / 2 - bounds.top, bounds.height - 24)),
    });
  };

  return (
    <div className="grid gap-3">
      <div ref={chartViewport} className="relative mx-auto h-44 w-full max-w-64">
        <svg viewBox="0 0 144 144" className="h-full w-full" role="img" aria-label={`${totalLabel}: ${totalValue}`}>
          <circle cx="72" cy="72" r={radius} fill="none" stroke="var(--bo-chart-grid, #f4f4f5)" strokeWidth="16" />
          {items.map((item) => {
            const length = total > 0 ? item.valueMinor / total * circumference : 0;
            const dashOffset = -offset;
            offset += length;
            return (
              <circle
                key={item.id}
                cx="72"
                cy="72"
                r={radius}
                fill="none"
                stroke={item.color}
                strokeWidth="16"
                strokeDasharray={`${Math.max(0, length - 2)} ${circumference}`}
                strokeDashoffset={dashOffset}
                transform="rotate(-90 72 72)"
                tabIndex={0}
                role="img"
                aria-label={`${item.name}: ${formatValue(item.valueMinor)}`}
                onMouseEnter={(event) => showAtPointer(event, item)}
                onMouseMove={(event) => showAtPointer(event, item)}
                onMouseLeave={() => setTooltip(null)}
                onFocus={(event) => showAtFocus(event, item)}
                onBlur={() => setTooltip(null)}
              />
            );
          })}
        </svg>
        <div className="pointer-events-none absolute inset-0 grid place-content-center text-center">
          <span className="text-xs text-zinc-500">{totalLabel}</span>
          <strong className="text-sm tabular-nums">{totalValue}</strong>
        </div>
        {tooltip && (
          <div
            role="tooltip"
            className="pointer-events-none absolute z-20 inline-flex -translate-y-1/2 items-center gap-2 whitespace-nowrap rounded-md border border-zinc-200 bg-white px-3 py-2 text-xs shadow-md"
            style={{ left: tooltip.x, top: tooltip.y, maxWidth: "calc(100% - 1rem)" }}
          >
            <i className="size-2.5 shrink-0 rounded-full" style={{ backgroundColor: tooltip.color }} />
            <span className="text-zinc-500">{tooltip.name}</span>
            <strong className="tabular-nums text-zinc-900">{tooltip.value}</strong>
          </div>
        )}
      </div>
      {children}
    </div>
  );
}
