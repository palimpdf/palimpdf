"use client";

import { useEffect } from "react";
import { logger } from "@/lib/logger";

/** Catches errors that escape React (async code, event listeners, wasm). */
export function GlobalErrorHandlers() {
  useEffect(() => {
    const onError = (e: ErrorEvent) => logger.error("UNCAUGHT_ERROR", {}, e.error ?? e.message);
    const onRejection = (e: PromiseRejectionEvent) => logger.error("UNHANDLED_REJECTION", {}, e.reason);
    window.addEventListener("error", onError);
    window.addEventListener("unhandledrejection", onRejection);
    return () => {
      window.removeEventListener("error", onError);
      window.removeEventListener("unhandledrejection", onRejection);
    };
  }, []);
  return null;
}
