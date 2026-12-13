import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { logger } from "@/lib/logger";
import GlobalError from "./global-error";

vi.mock("@/lib/logger", () => ({ logger: { error: vi.fn(), warn: vi.fn(), info: vi.fn() } }));

describe("GlobalError (root error boundary)", () => {
  it("logs the crash and lets the user try again", async () => {
    // It renders its own <html>/<body>; render it into the document so React accepts that.
    const retry = vi.fn();
    const error = new Error("layout crashed");
    render(<GlobalError error={error} retry={retry} />, { container: document });

    expect(logger.error).toHaveBeenCalledWith("APP_CRASH", {}, error);
    expect(screen.getByRole("heading", { name: "Something went wrong" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(retry).toHaveBeenCalledOnce();
  });
});
