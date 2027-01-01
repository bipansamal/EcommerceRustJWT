import type { ReactNode } from "react";

export function LoadingState() {
  return (
    <div role="status" aria-live="polite">
      <span className="sr-only">Loading products…</span>
      <ul aria-hidden="true" className="grid gap-5 sm:grid-cols-2 lg:grid-cols-3">
        {Array.from({ length: 6 }).map((_, i) => (
          <li
            key={i}
            className="animate-pulse overflow-hidden rounded-xl border border-[#E2EAF1] bg-white p-4"
          >
            <div className="aspect-[4/3] rounded-lg bg-[#F4F7FA]" />
            <div className="space-y-2.5 pt-4">
              <div className="h-3 w-1/3 rounded bg-[#F4F7FA]" />
              <div className="h-4 w-3/4 rounded bg-[#F4F7FA]" />
              <div className="h-3 w-1/2 rounded bg-[#F4F7FA]" />
              <div className="mt-3 flex items-center justify-between pt-2">
                <div className="h-5 w-20 rounded bg-[#F4F7FA]" />
                <div className="h-8 w-16 rounded-lg bg-[#F4F7FA]" />
              </div>
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}

export function ErrorState({ message, onRetry }: { message: string; onRetry: () => void }) {
  return (
    <div role="alert" className="rounded-xl border border-red-200 bg-red-50/80 p-6 text-red-950">
      <h2 className="text-lg font-bold">Something went wrong</h2>
      <p className="mt-1 text-sm text-red-800">{message}</p>
      <button
        type="button"
        onClick={onRetry}
        className="mt-4 rounded-lg bg-[#1167AA] px-5 py-2 text-sm font-semibold text-white transition hover:bg-[#064C7B] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#1167AA]"
      >
        Try again
      </button>
    </div>
  );
}

export function EmptyState({
  title,
  description,
  action,
}: {
  title: string;
  description: string;
  action?: ReactNode;
}) {
  return (
    <div className="rounded-xl border border-dashed border-[#E2EAF1] bg-[#F4F7FA] p-10 text-center">
      <h2 className="text-lg font-semibold text-[#0B2239]">{title}</h2>
      <p className="mt-1 text-sm text-[#607487]">{description}</p>
      {action ? <div className="mt-5">{action}</div> : null}
    </div>
  );
}
