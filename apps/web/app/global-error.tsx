"use client";

import { useEffect } from "react";
import { logger } from "@/lib/logger";

// Last-resort error boundary: replaces the ROOT layout when it crashes.
// It renders its own <html>/<body> and does not get globals.css — so it uses inline styles only.
export default function GlobalError({ error, retry }: { error: unknown; retry: () => void }) {
  useEffect(() => {
    logger.error("APP_CRASH", {}, error);
  }, [error]);

  return (
    <html lang="en">
      <body style={{ fontFamily: "system-ui, sans-serif", padding: "2.5rem 1rem", maxWidth: "48rem", margin: "0 auto" }}>
        <title>PDF Editor — error</title>
        <h1>Something went wrong</h1>
        <p>Your file was not uploaded anywhere. You can try again or reload the page.</p>
        <button type="button" onClick={() => retry()}>
          Try again
        </button>
      </body>
    </html>
  );
}
