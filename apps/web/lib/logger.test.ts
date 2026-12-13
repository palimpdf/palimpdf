import { afterEach, describe, expect, it, vi } from "vitest";
import { type LogEntry, logger, recentLogs, setLogSink } from "./logger";

describe("logger", () => {
  afterEach(() => setLogSink(() => {}));

  it("sends entries to the sink with code, context and a serialized error", () => {
    const sink = vi.fn<(e: LogEntry) => void>();
    setLogSink(sink);
    const err = new TypeError("bad");
    logger.error("PARSE_FAILED", { sizeBytes: 10 }, err);

    const entry = sink.mock.calls[0]![0];
    expect(entry).toMatchObject({
      level: "error",
      code: "PARSE_FAILED",
      context: { sizeBytes: 10 },
      error: { name: "TypeError", message: "bad" },
    });
    expect(entry.error?.stack).toBeTypeOf("string");
    expect(new Date(entry.timestamp).toString()).not.toBe("Invalid Date");
  });

  it("serializes non-Error values and omits a missing error", () => {
    const sink = vi.fn<(e: LogEntry) => void>();
    setLogSink(sink);
    logger.warn("ODD", {}, { some: "object" });
    logger.info("HELLO");
    expect(sink.mock.calls[0]![0].error).toEqual({ name: "NonError", message: "[object Object]" });
    expect(sink.mock.calls[1]![0]).toMatchObject({ level: "info", code: "HELLO", context: {}, error: undefined });
  });

  it("keeps only the 50 most recent entries", () => {
    setLogSink(() => {});
    for (let i = 0; i < 60; i++) logger.info(`E${i}`);
    const recent = recentLogs();
    expect(recent).toHaveLength(50);
    expect(recent[0]?.code).toBe("E10");
    expect(recent.at(-1)?.code).toBe("E59");
  });

  it("never throws, even if the sink does", () => {
    setLogSink(() => {
      throw new Error("sink is down");
    });
    expect(() => logger.error("X")).not.toThrow();
  });
});
