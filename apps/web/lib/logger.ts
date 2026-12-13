// Pluggable logger. Today: console + in-memory ring buffer.
// Later: swap the sink for the log-manager client package with `setLogSink`.
//
// PRIVACY RULE: never pass document content (text, bytes, file names) in `context`.
// Allowed: error codes, app/core versions, page count, file size, PDF /Producer, browser info.

export type LogLevel = "error" | "warn" | "info";
export type LogContext = Record<string, string | number | boolean | null | undefined>;

export interface LogEntry {
  level: LogLevel;
  code: string;
  context: LogContext;
  error?: { name: string; message: string; stack?: string };
  timestamp: string;
}

export type LogSink = (entry: LogEntry) => void;

const MAX_RECENT = 50;
const recent: LogEntry[] = [];

const consoleSink: LogSink = (entry) => {
  const fn = entry.level === "error" ? console.error : entry.level === "warn" ? console.warn : console.info;
  fn(`[${entry.code}]`, entry.context, entry.error ?? "");
};

let sink: LogSink = consoleSink;

export function setLogSink(next: LogSink): void {
  sink = next;
}

/** Recent entries, e.g. for a "copy diagnostic report" button. */
export function recentLogs(): readonly LogEntry[] {
  return recent;
}

function serializeError(err: unknown): LogEntry["error"] {
  if (err instanceof Error) return { name: err.name, message: err.message, stack: err.stack };
  if (err === undefined) return undefined;
  return { name: "NonError", message: String(err) };
}

function write(level: LogLevel, code: string, context: LogContext = {}, err?: unknown): void {
  const entry: LogEntry = {
    level,
    code,
    context,
    error: serializeError(err),
    timestamp: new Date().toISOString(),
  };
  recent.push(entry);
  if (recent.length > MAX_RECENT) recent.shift();
  try {
    sink(entry);
  } catch {
    // A broken sink must never break the app.
  }
}

export const logger = {
  error: (code: string, context?: LogContext, err?: unknown) => write("error", code, context, err),
  warn: (code: string, context?: LogContext, err?: unknown) => write("warn", code, context, err),
  info: (code: string, context?: LogContext) => write("info", code, context),
};
