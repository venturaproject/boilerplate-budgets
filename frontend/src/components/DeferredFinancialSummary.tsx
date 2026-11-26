import { lazy, Suspense, useEffect, useRef, useState } from "react";
import type { FinancialSummaryProps } from "./FinancialSummary";

const FinancialSummary = lazy(() =>
  import("./FinancialSummary").then((module) => ({ default: module.FinancialSummary })),
);

export function DeferredFinancialSummary(props: FinancialSummaryProps) {
  const container = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState(false);

  useEffect(() => {
    const element = container.current;
    if (!element) return;
    if (!("IntersectionObserver" in window)) {
      setVisible(true);
      return;
    }

    const observer = new IntersectionObserver(
      ([entry]) => {
        if (entry.isIntersecting) {
          setVisible(true);
          observer.disconnect();
        }
      },
      { rootMargin: "200px" },
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  return (
    <div ref={container} className="mt-5 min-h-72">
      {visible ? (
        <Suspense fallback={<div className="h-72 animate-pulse rounded-xl border border-zinc-200 bg-white" />}>
          <FinancialSummary {...props} />
        </Suspense>
      ) : (
        <div className="h-72 animate-pulse rounded-xl border border-zinc-200 bg-white" aria-hidden="true" />
      )}
    </div>
  );
}
