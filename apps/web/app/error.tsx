"use client";

import { useEffect } from "react";
import { logger } from "@/lib/logger";

// React error boundary for the app route (Next.js `error.js` convention).
// `error` is whatever was thrown — not necessarily an Error — so narrow before reading it.
export default function ErrorPage({ error, retry }: { error: unknown; retry: () => void }) {
  useEffect(() => {
    const digest = error instanceof Error && "digest" in error ? String(error.digest) : undefined;
    logger.error("UI_CRASH", { digest }, error);
  }, [error]);

  return (
    <main className="mx-auto max-w-3xl px-4 py-10">
      <h1 className="text-2xl font-semibold">Something went wrong</h1>
      <p className="mt-2 text-muted">Your file was not uploaded anywhere. You can try again or reload the page.</p>
      <button
        type="button"
        onClick={() => retry()}
        className="mt-4 rounded-md bg-accent px-4 py-2 text-sm font-medium text-white hover:opacity-90"
      >
        Try again
      </button>
    </main>
  );
}
