import React from "react";
import { createRoot } from "react-dom/client";
import { Check, X } from "lucide-react";
import { QueryCache, QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Toaster } from "sonner";
import { BrowserRouter } from "react-router-dom";
import App from "./App";
import { I18nProvider } from "./i18n";
import "./style.css";
import "./components.css";
import "./sidebar.css";
import "./signature-admin.css";
import "./finance-dark.css";

const queryClient = new QueryClient({
  queryCache: new QueryCache({
    onError: (error, query) => {
      console.error("[query]", String(query.queryKey[0] ?? "unknown"), error);
    },
  }),
  defaultOptions: {
    queries: {
      staleTime: 30_000,
      refetchOnWindowFocus: false,
      retry: (failureCount, error) => {
        const status = error && typeof error === "object" && "status" in error
          ? Number(error.status)
          : undefined;
        return failureCount < 1 && (status === undefined || status >= 500);
      },
      retryDelay: (attempt) => Math.min(1_000 * 2 ** attempt, 4_000),
    },
  },
});

if (import.meta.env.DEV && "PerformanceObserver" in window) {
  try {
    new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) {
        console.warn(`[performance] main-thread task ${Math.round(entry.duration)}ms`);
      }
    }).observe({ type: "longtask", buffered: true });
  } catch {
    // Long-task entries are not supported in every development browser.
  }
}

createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <QueryClientProvider client={queryClient}>
      <I18nProvider>
        <BrowserRouter>
          <App />
        </BrowserRouter>
        <Toaster
          position="top-right"
          closeButton
          theme="light"
          icons={{
            success: <Check size={16} color="#059669" />,
            error: <X size={16} color="#dc2626" />,
          }}
          toastOptions={{
            className: "budgets-toast",
            style: {
              border: "1px solid #e2e8f0",
              background: "#fff",
              color: "#0f172a",
              boxShadow: "0 10px 30px #0f172a1a",
            },
          }}
        />
      </I18nProvider>
    </QueryClientProvider>
  </React.StrictMode>,
);
