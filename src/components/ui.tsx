import { useEffect, type ReactNode } from "react";
import { PROVIDERS, type ProviderId } from "../lib/providers";

export const primaryButton =
  "rounded-lg bg-brand-600 px-4 py-2 text-sm font-semibold text-white transition-colors hover:bg-brand-700 disabled:cursor-not-allowed disabled:opacity-50";
export const quietButton =
  "rounded-lg border border-gray-200 bg-white px-3 py-2 text-sm font-medium text-gray-700 transition-colors hover:bg-gray-100 disabled:cursor-not-allowed disabled:opacity-50 dark:border-gray-700 dark:bg-gray-900 dark:text-gray-200 dark:hover:bg-gray-800";
export const field =
  "w-full rounded-lg border border-gray-300 bg-white px-3 py-2 text-sm text-gray-900 placeholder:text-gray-400 dark:border-gray-700 dark:bg-gray-950 dark:text-gray-100";

export function ProviderTile({ provider, className = "h-8 w-8 text-xs" }: { provider: ProviderId; className?: string }) {
  const meta = PROVIDERS[provider];
  return (
    <span aria-hidden="true" className={`inline-flex shrink-0 items-center justify-center rounded-lg font-extrabold text-white ${meta.tile} ${className}`}>
      {meta.mark}
    </span>
  );
}

export function Dialog({ title, children, onClose }: { title: string; children: ReactNode; onClose: () => void }) {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => event.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-gray-950/50 p-4">
      <div role="dialog" aria-modal="true" aria-label={title} className="w-full max-w-md rounded-2xl border border-gray-200 bg-white p-5 shadow-xl dark:border-gray-700 dark:bg-gray-900">
        <h2 className="text-lg font-bold">{title}</h2>
        <div className="mt-3 space-y-4 text-sm text-gray-600 dark:text-gray-300">{children}</div>
      </div>
    </div>
  );
}
