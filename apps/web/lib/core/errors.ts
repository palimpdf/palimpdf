import type { ErrorPayload } from "@pdf-editor/wasm/types";
import { type LogContext, logger } from "@/lib/logger";

/** Errors thrown by the core are `{ code, message }` (see `PdfError::code` in Rust). */
export function isCoreError(value: unknown): value is ErrorPayload {
  return (
    typeof value === "object" &&
    value !== null &&
    typeof (value as { code?: unknown }).code === "string" &&
    typeof (value as { message?: unknown }).message === "string"
  );
}

/** Stable code for anything thrown — core errors keep theirs, the rest is UNEXPECTED. */
export function errorCode(value: unknown): string {
  return isCoreError(value) ? value.code : "UNEXPECTED";
}

/**
 * Log something thrown by (or around) the core and return its stable code.
 * Core errors are logged by code only — their message is already known from Rust;
 * anything else is logged with the error itself (stack trace) to help debugging.
 * PRIVACY: `context` must never contain document content — see lib/logger.ts.
 */
export function logCoreError(err: unknown, context: LogContext = {}): string {
  const code = errorCode(err);
  logger.error(code, context, isCoreError(err) ? undefined : err);
  return code;
}
