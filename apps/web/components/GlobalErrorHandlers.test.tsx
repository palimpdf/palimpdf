import { render } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { logger } from "@/lib/logger";
import { GlobalErrorHandlers } from "./GlobalErrorHandlers";

vi.mock("@/lib/logger", () => ({ logger: { error: vi.fn(), warn: vi.fn(), info: vi.fn() } }));

describe("GlobalErrorHandlers", () => {
  beforeEach(() => vi.mocked(logger.error).mockClear());

  it("renders nothing", () => {
    const { container } = render(<GlobalErrorHandlers />);
    expect(container).toBeEmptyDOMElement();
  });

  it("logs uncaught errors", () => {
    render(<GlobalErrorHandlers />);
    const error = new Error("boom");
    window.dispatchEvent(new ErrorEvent("error", { error, message: "boom" }));
    expect(logger.error).toHaveBeenCalledWith("UNCAUGHT_ERROR", {}, error);
  });

  it("logs unhandled promise rejections", () => {
    render(<GlobalErrorHandlers />);
    const reason = new Error("rejected");
    window.dispatchEvent(Object.assign(new Event("unhandledrejection"), { reason }));
    expect(logger.error).toHaveBeenCalledWith("UNHANDLED_REJECTION", {}, reason);
  });

  it("stops listening when unmounted", () => {
    const { unmount } = render(<GlobalErrorHandlers />);
    unmount();
    // A plain event (not a real ErrorEvent), so the test runner doesn't treat it as a crash.
    window.dispatchEvent(new Event("error"));
    window.dispatchEvent(new Event("unhandledrejection"));
    expect(logger.error).not.toHaveBeenCalled();
  });
});
