import { describe, expect, it, vi } from "vitest";
import { logger } from "@/lib/logger";
import { errorCode, isCoreError, logCoreError } from "./errors";

vi.mock("@/lib/logger", () => ({ logger: { error: vi.fn(), warn: vi.fn(), info: vi.fn() } }));

describe("core errors", () => {
  it("recognizes { code, message } thrown by the core", () => {
    expect(isCoreError({ code: "PARSE_FAILED", message: "x" })).toBe(true);
    expect(isCoreError(new Error("x"))).toBe(false);
    expect(isCoreError({ code: 1, message: "x" })).toBe(false);
    expect(isCoreError(null)).toBe(false);
    expect(isCoreError("PARSE_FAILED")).toBe(false);
  });

  it("gives every thrown value a stable code", () => {
    expect(errorCode({ code: "INVALID_EDIT", message: "x" })).toBe("INVALID_EDIT");
    expect(errorCode(new Error("boom"))).toBe("UNEXPECTED");
    expect(errorCode(undefined)).toBe("UNEXPECTED");
  });

  it("logs core errors by code only, other errors with the error itself", () => {
    const unexpected = new Error("boom");
    expect(logCoreError({ code: "INVALID_EDIT", message: "x" }, { edits: 2 })).toBe("INVALID_EDIT");
    expect(logCoreError(unexpected)).toBe("UNEXPECTED");
    expect(logger.error).toHaveBeenNthCalledWith(1, "INVALID_EDIT", { edits: 2 }, undefined);
    expect(logger.error).toHaveBeenNthCalledWith(2, "UNEXPECTED", {}, unexpected);
  });
});
